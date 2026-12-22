// The ground and the water, shaded from the analytic terrain alone. The terrain mesh (near) and the far march both call this with the
// surface point they found, so the two agree wherever they meet. Returns linear HDR colour before aerial perspective.
//   sv = sun visibility from the shadow cascades (1 where there are none), hs = sun visibility against the hills
//
// Land is built from CC0 scans of real ground (tools/fetch_materials.py, sizes in materials.wgsl). climate() gives temperature and
// moisture; those, with height, slope, shore distance and tree cover, give every material a weight; the three strongest are mixed by
// their height maps, so stones stay on top of mud and grass sits in the dips of the soil. Close to the camera the mixed height map is
// real relief: the view ray is marched into it (SPOM, see relief_march). Far away the same code runs on the small mips.
@group(0) @binding(33) var mat_alb: texture_2d_array<f32>;   // rgb albedo, a height
@group(0) @binding(34) var mat_nrm: texture_2d_array<f32>;   // xy normal (OpenGL)
@group(0) @binding(39) var mat_sur: texture_2d_array<f32>;   // x roughness, y ambient occlusion
@group(0) @binding(35) var mat_smp: sampler;
// per material: mean albedo, metres one tile covers; then, MATS further on, x = relief in metres from its lowest to its highest point, yz = mean of its normal map.
// A uniform buffer on purpose: arrays indexed at run time inside the shader spill to slow memory
@group(0) @binding(47) var<uniform> mat_tab: array<vec4<f32>, 90>;
const MATS: i32 = 45;
const M_LOAM: i32 = 0;      // forest_ground_04
const M_SOIL: i32 = 1;      // forrest_ground_03
const M_HUMUS: i32 = 2;     // forest_leaves_03
const M_NEEDLE: i32 = 3;    // forest_leaves_04
const M_GRASS: i32 = 4;     // leafy_grass
const M_YELLOW: i32 = 5;    // dry_ground_rocks
const M_ERODED: i32 = 6;    // rocks_ground_08
const M_TRAIL: i32 = 7;     // rocky_trail
const M_GRAVEL: i32 = 8;    // rocks_ground_09
const M_SCREE: i32 = 9;     // gray_rocks
const M_RUBBLE: i32 = 10;    // red_mud_stones
const M_DUNE: i32 = 11;      // dense_sand
const M_BEACH: i32 = 12;     // sand_01
const M_PEBBLE: i32 = 13;    // ganges_river_pebbles
const M_MUD: i32 = 14;       // brown_mud_02
const M_CLAY: i32 = 15;      // red_dirt_mud_01
const M_BOG: i32 = 16;       // brown_mud_03
const M_ASH: i32 = 17;       // gravel_stones
const M_CRACK: i32 = 18;     // mud_cracked_dry_riverbed_002
const M_SAND: i32 = 19;      // sandy_gravel_02
const M_CLAY2: i32 = 20;     // terrain_red_01
const M_DUNE2: i32 = 21;     // damp_sand
const M_DRIED: i32 = 22;     // dry_ground_01
const M_HARD: i32 = 23;      // dirt_floor
const M_STRAW: i32 = 24;     // withered_grass
const M_WASH: i32 = 25;      // dry_river_pebbles
const M_FROCK: i32 = 26;     // rocks_ground_03
const M_DSAND: i32 = 27;     // gravelly_sand
const M_PATH: i32 = 28;      // leaves_forest_ground
const M_DUSTY: i32 = 29;     // pebble_ground_01
const M_RIPPLE: i32 = 30;    // sandy_gravel
const M_FOOT: i32 = 31;      // park_sand
const M_LOOSE: i32 = 32;     // rocks_ground_01
const M_PUDDLE: i32 = 33;    // river_small_rocks
const M_PACKED: i32 = 34;    // forrest_sand_01
const M_PITTED: i32 = 35;    // coast_sand_03
const M_FDIRT: i32 = 36;     // brown_mud_leaves_01
const M_RUT: i32 = 37;       // dry_mud_field_001
const M_WAVY: i32 = 38;      // coast_sand_04
const M_YSAND: i32 = 39;     // floor_pebbles_01
const MN: i32 = 40;         // the ones above are chosen by weight; these are not:
const M_CLIFF: i32 = 40;    // rock_face_03
const M_CLIFF_RED: i32 = 41; // rock_face
const M_SNOW: i32 = 42;     // snow_02
const M_AIR_ROCK: i32 = 43; // aerial_rocks_02, 50 m wide: variation between 10 and 200 m
const M_AIR_GRASS: i32 = 44; // aerial_grass_rock, 15 m wide

// nxy: the surface normal's lean, along the two axes of the projection the material was read with
struct Surf { alb: vec3<f32>, h: f32, nxy: vec2<f32>, rough: f32, ao: f32 }

// Tiling without a visible repeat (hex tiling, after Mikkelsen 2022): the plane is cut into hexagonal cells about half a tile wide, every
// cell shows its own randomly shifted and turned piece of the scan, and neighbours melt into each other with the higher surface on top,
// so a stone is never cut through. Taps that would add nothing are skipped: 1.6 reads on average.
// Places come counted from g.org (lp in shade_ground), and a cell reads its piece of the scan counted from its own corner: 100 km from the
// middle of the world a stone is drawn as finely as there. mat_axis: which side the scan is laid on from (0 and 1 from the side, 2 from above)
struct Hex { a: vec2<i32>, b: vec2<i32>, c: vec2<i32>, w: vec3<f32>, qa: vec2<f32>, qb: vec2<f32>, qc: vec2<f32> }
var<private> mat_axis: i32 = 2;
fn hex_un(f: vec2<f32>) -> vec2<f32> { return vec2<f32>(f.x + 0.5 * f.y, 0.8660254 * f.y) * (1.0 / 1.7); }
fn hex_at(uv: vec2<f32>, i: f32) -> Hex {
    let st = uv * 1.7;
    let far = select(vec2<f32>(select(g.org.x, g.org.y, mat_axis == 1), 0.0), g.org.xy, mat_axis == 2) * (i * 1.7);
    let sko = vec2<f32>(far.x - 0.57735027 * far.y, 1.15470054 * far.y);
    let sko_i = floor(sko);
    let sk = vec2<f32>(st.x - 0.57735027 * st.y, 1.15470054 * st.y) + (sko - sko_i);
    let b = floor(sk);
    let f = sk - b;
    let z = 1.0 - f.x - f.y;
    let up = step(0.0, -z);
    let s2 = 2.0 * up - 1.0;
    let bi = vec2<i32>(b) + vec2<i32>(sko_i);
    let ui = i32(up);
    let w = max(vec3<f32>(-z * s2, up - f.y * s2, up - f.x * s2) - 0.17, vec3<f32>(0.0));
    return Hex(bi + vec2<i32>(ui, ui), bi + vec2<i32>(ui, 1 - ui), bi + vec2<i32>(1 - ui, ui), w * w * w,
               hex_un(f - vec2<f32>(up, up)), hex_un(f - vec2<f32>(up, 1.0 - up)), hex_un(f - vec2<f32>(1.0 - up, up)));
}
// the turn (cos, sin) and shift of one cell. Scans with a grain (ripples, strata) are turned only a little
fn hex_xf(c: vec2<i32>, layer: i32) -> vec4<f32> {
    let h = hash_u(bitcast<u32>(c.x) * 73856093u ^ bitcast<u32>(c.y) * 19349663u ^ u32(layer) * 83492791u);
    var turn = 3.14159;
    if (layer == M_CLIFF || layer == M_CLIFF_RED || layer == M_RIPPLE || layer == M_DUNE2) { turn = 0.25; }
    let a = (f32(h & 1023u) * (1.0 / 511.5) - 1.0) * turn;
    return vec4<f32>(cos(a), sin(a), f32((h >> 10u) & 2047u) * (1.0 / 2048.0), f32((h >> 21u) & 2047u) * (1.0 / 2048.0));
}
fn rot(v: vec2<f32>, x: vec4<f32>) -> vec2<f32> { return vec2<f32>(x.x * v.x - x.y * v.y, x.y * v.x + x.x * v.y); }
fn unrot(v: vec2<f32>, x: vec4<f32>) -> vec2<f32> { return vec2<f32>(x.x * v.x + x.y * v.y, -x.y * v.x + x.x * v.y); }
fn mat_tile(layer: i32) -> f32 { return mat_tab[layer].w * pv(P_TEX_SCALE); }
// metres from the lowest to the highest point. The height maps of the two grass scans are single stems: raised as relief they become black
// shards, and real blades stand there now, so only the lie of the turf is kept
fn mat_rel(layer: i32) -> f32 { return mat_tab[MATS + layer].x * select(1.0, 0.25, layer == M_GRASS || layer == M_STRAW); }
fn mat_mean(layer: i32) -> vec3<f32> { return mat_tab[layer].rgb; }
// one read of all maps in one hex cell. a = albedo + height, n = normal lean, w = weight
struct Tap { a: vec4<f32>, n: vec2<f32>, r: vec2<f32>, w: f32 }
fn hex_tap(layer: i32, uv: vec2<f32>, c: vec2<i32>, w0: f32, gx: vec2<f32>, gy: vec2<f32>) -> Tap {
    let x = hex_xf(c, layer);
    let q = rot(uv, x) + x.zw;
    let dx = rot(gx, x);
    let dy = rot(gy, x);
    let t = textureSampleGrad(mat_alb, mat_smp, q, layer, dx, dy);
    // some scans lean as a whole (one gravel by almost 40 degrees): taken off, or every turned cell would catch the light differently
    let m = textureSampleGrad(mat_nrm, mat_smp, q, layer, dx, dy).xy * 2.0 - 1.0 - mat_tab[MATS + layer].yz;
    let w = w0 * exp2(t.a * 5.0);
    // the scan's v axis runs down the image, its normal's y up it
    let n = unrot(vec2<f32>(m.x, -m.y) * inverseSqrt(max(1.0 - dot(m, m), 0.0625)), x);
    return Tap(t * w, n * w, textureSampleGrad(mat_sur, mat_smp, q, layer, dx, dy).xy * w, w);
}
struct SurfAN { alb: vec3<f32>, nxy: vec2<f32> }
fn hex_tap_alb(layer: i32, uv: vec2<f32>, c: vec2<i32>, w0: f32, gx: vec2<f32>, gy: vec2<f32>) -> vec4<f32> {
    let x = hex_xf(c, layer);
    let t = textureSampleGrad(mat_alb, mat_smp, rot(uv, x) + x.zw, layer, rot(gx, x), rot(gy, x));
    let w = w0 * exp2(t.a * 5.0);
    return vec4<f32>(t.rgb * w, w);
}
fn mat_fetch_alb(layer: i32, xz: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, size: f32) -> vec3<f32> {
    let i = 1.0 / size;
    let uv = xz * i;
    let dx = gx * i;
    let dy = gy * i;
    if (min(dot(dx, dx), dot(dy, dy)) >= 0.25) {
        return textureSampleGrad(mat_alb, mat_smp, uv, layer, dx, dy).rgb;
    }
    let hx = hex_at(uv, i);
    var a = vec4<f32>(0.0);
    if (hx.w.x > 0.0) { a += hex_tap_alb(layer, hx.qa, hx.a, hx.w.x, dx, dy); }
    if (hx.w.y > 0.0) { a += hex_tap_alb(layer, hx.qb, hx.b, hx.w.y, dx, dy); }
    if (hx.w.z > 0.0) { a += hex_tap_alb(layer, hx.qc, hx.c, hx.w.z, dx, dy); }
    return a.rgb * (1.0 / a.w);
}
fn hex_tap_an(layer: i32, uv: vec2<f32>, c: vec2<i32>, w0: f32, gx: vec2<f32>, gy: vec2<f32>) -> Tap {
    let x = hex_xf(c, layer);
    let q = rot(uv, x) + x.zw;
    let dx = rot(gx, x);
    let dy = rot(gy, x);
    let t = textureSampleGrad(mat_alb, mat_smp, q, layer, dx, dy);
    let m = textureSampleGrad(mat_nrm, mat_smp, q, layer, dx, dy).xy * 2.0 - 1.0 - mat_tab[MATS + layer].yz;
    let w = w0 * exp2(t.a * 5.0);
    let n = unrot(vec2<f32>(m.x, -m.y) * inverseSqrt(max(1.0 - dot(m, m), 0.0625)), x);
    return Tap(t * w, n * w, vec2<f32>(0.0), w);
}
fn mat_fetch_an(layer: i32, xz: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, size: f32) -> SurfAN {
    let i = 1.0 / size;
    let uv = xz * i;
    let dx = gx * i;
    let dy = gy * i;
    if (min(dot(dx, dx), dot(dy, dy)) >= 0.25) {
        let t = textureSampleGrad(mat_alb, mat_smp, uv, layer, dx, dy).rgb;
        let m = textureSampleGrad(mat_nrm, mat_smp, uv, layer, dx, dy).xy * 2.0 - 1.0 - mat_tab[MATS + layer].yz;
        return SurfAN(t, vec2<f32>(m.x, -m.y) * inverseSqrt(max(1.0 - dot(m, m), 0.0625)));
    }
    let hx = hex_at(uv, i);
    var a = vec3<f32>(0.0);
    var n = vec2<f32>(0.0);
    var ws = 0.0;
    if (hx.w.x > 0.0) { let t = hex_tap_an(layer, hx.qa, hx.a, hx.w.x, dx, dy); a += t.a.rgb; n += t.n; ws += t.w; }
    if (hx.w.y > 0.0) { let t = hex_tap_an(layer, hx.qb, hx.b, hx.w.y, dx, dy); a += t.a.rgb; n += t.n; ws += t.w; }
    if (hx.w.z > 0.0) { let t = hex_tap_an(layer, hx.qc, hx.c, hx.w.z, dx, dy); a += t.a.rgb; n += t.n; ws += t.w; }
    ws = 1.0 / ws;
    return SurfAN(a * ws, n * ws);
}
// One material at a point of a plane (metres). gx, gy: how far one pixel reaches over that plane along and across the view.
// size: metres per tile, normally mat_tile(layer).
fn mat_fetch(layer: i32, xz: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, size: f32) -> Surf {
    let i = 1.0 / size;
    let uv = xz * i;
    let dx = gx * i;
    let dy = gy * i;
    if (min(dot(dx, dx), dot(dy, dy)) >= 0.25) {
        let t = textureSampleGrad(mat_alb, mat_smp, uv, layer, dx, dy);
        let m = textureSampleGrad(mat_nrm, mat_smp, uv, layer, dx, dy).xy * 2.0 - 1.0 - mat_tab[MATS + layer].yz;
        let n = vec2<f32>(m.x, -m.y) * inverseSqrt(max(1.0 - dot(m, m), 0.0625));
        let r = textureSampleGrad(mat_sur, mat_smp, uv, layer, dx, dy).xy;
        return Surf(t.rgb, t.a, n, r.x, r.y);
    }
    let hx = hex_at(uv, i);
    var a = vec4<f32>(0.0);
    var n = vec2<f32>(0.0);
    var r = vec2<f32>(0.0);
    var ws = 0.0;
    if (hx.w.x > 0.0) { let t = hex_tap(layer, hx.qa, hx.a, hx.w.x, dx, dy); a += t.a; n += t.n; r += t.r; ws += t.w; }
    if (hx.w.y > 0.0) { let t = hex_tap(layer, hx.qb, hx.b, hx.w.y, dx, dy); a += t.a; n += t.n; r += t.r; ws += t.w; }
    if (hx.w.z > 0.0) { let t = hex_tap(layer, hx.qc, hx.c, hx.w.z, dx, dy); a += t.a; n += t.n; r += t.r; ws += t.w; }
    ws = 1.0 / ws;
    return Surf(a.rgb * ws, a.a * ws, n * ws, r.x * ws, r.y * ws);
}
// the height map alone
fn hex_h(layer: i32, uv: vec2<f32>, c: vec2<i32>, w0: f32, lod: f32) -> vec2<f32> {
    let x = hex_xf(c, layer);
    let t = textureSampleLevel(mat_alb, mat_smp, rot(uv, x) + x.zw, layer, lod).a;
    let w = w0 * exp2(t * 5.0);
    return vec2<f32>(t * w, w);
}
fn mat_height(layer: i32, xz: vec2<f32>, i: f32, fp: f32) -> f32 {
    let uv = xz * i;
    let lod = log2(max(fp * i * SHEET, 1.0));
    if (fp * i >= 0.5) { return textureSampleLevel(mat_alb, mat_smp, uv, layer, lod).a; }
    let hx = hex_at(uv, i);
    var s = vec2<f32>(0.0);
    if (hx.w.x > 0.0) { s += hex_h(layer, hx.qa, hx.a, hx.w.x, lod); }
    if (hx.w.y > 0.0) { s += hex_h(layer, hx.qb, hx.b, hx.w.y, lod); }
    if (hx.w.z > 0.0) { s += hex_h(layer, hx.qc, hx.c, hx.w.z, lod); }
    return s.x * (1.0 / s.y);
}
// The materials chosen for a spot: which, their shares, one over their tile sizes, and their relief
struct Mix { id: vec3<i32>, w: vec3<f32>, i: vec3<f32>, rel: vec3<f32> }
// how high the mixed surface stands above (or below) the smooth terrain here, in metres
fn relief_at(m: Mix, xz: vec2<f32>, fp: f32) -> f32 {
    var h = vec3<f32>(0.5);
    var sc = vec3<f32>(-1.0);
    if (m.w.x >= 0.06) { h.x = mat_height(m.id.x, xz, m.i.x, fp); sc.x = m.w.x + h.x * 0.55 * min(m.w.x * 5.0, 1.0); }
    if (m.w.y >= 0.06) { h.y = mat_height(m.id.y, xz, m.i.y, fp); sc.y = m.w.y + h.y * 0.55 * min(m.w.y * 5.0, 1.0); }
    if (m.w.z >= 0.06) { h.z = mat_height(m.id.z, xz, m.i.z, fp); sc.z = m.w.z + h.z * 0.55 * min(m.w.z * 5.0, 1.0); }
    let b = max(sc - (max(sc.x, max(sc.y, sc.z)) - 0.14), vec3<f32>(0.0));
    return dot(b, (h - 0.5) * m.rel) / (b.x + b.y + b.z) * 1.5 + foot_mound(xz);       // half as much again as the scans say: seen from eye height real stones stand out more than that
}
// The four strongest materials of this pixel, kept in order while the biomes hand in their weights
var<private> top_w: vec4<f32>;
var<private> top_id: vec4<i32>;
fn put(id: i32, w: f32) {
    if (w <= top_w.w) { return; }
    if (w > top_w.x) { top_w = vec4<f32>(w, top_w.xyz); top_id = vec4<i32>(id, top_id.xyz); }
    else if (w > top_w.y) { top_w = vec4<f32>(top_w.x, w, top_w.yz); top_id = vec4<i32>(top_id.x, id, top_id.yz); }
    else if (w > top_w.z) { top_w = vec4<f32>(top_w.xy, w, top_w.z); top_id = vec4<i32>(top_id.xy, id, top_id.z); }
    else { top_w.w = w; top_id.w = id; }
}
// material a, giving way to its relative b by k; returns what is left of a
fn part(b: i32, k: f32, w: f32) -> f32 {
    let t = w * clamp(k, 0.0, 1.0);
    put(b, t);
    return w - t;
}

// ---- The relief of the ground.
// Around the camera the terrain mesh stands as high as the highest stone near each corner (rel_top in tess.wgsl): a lid that fits closely. Each pixel then
// follows its view ray from the lid down to the surface in the relief cache (relief.wgsl) and takes its true position from there:
// texture, light, shadow and depth all use it, so stones and roots hide what is behind them and trunks stand in the ground. A ray that
// leaves the shell without a hit is thrown away: that cuts the outline of a crest out of the sky. The cache already holds the mixed
// surface, so a step costs one read however many materials meet there, and the pyramid of highest points lets the ray jump over
// everything lower than itself. The terrain under the shell is followed to second order (slope and curvature along the ray).
// It is followed until its highest stone is smaller than a pixel (about 250 m), in four squares of the cache, each four times as coarse
// as the one inside it. Towards its rim a square goes over to its own second mip, which is as coarse as the next square: no line where they meet.
const SPOM_FAR: f32 = 260.0;
const REL_N: i32 = 4;
const SPOM_TOP: f32 = 0.28;         // nothing in the relief stands higher, or lies deeper, than this
@group(0) @binding(74) var rel_t: texture_2d_array<f32>;
@group(0) @binding(75) var<uniform> rel: array<vec4<f32>, 8>;       // per level: xy = centre from g.org, z = half the width that is filled, w = texel; then per level: from g.org to a corner of the torus
fn spom_fade(dist: f32) -> f32 { return (1.0 - smoothstep(SPOM_FAR * 0.45, SPOM_FAR * 0.95, dist)) * clamp(pv(P_GROUND_DETAIL), 0.0, 1.5) * step(0.5, pv(P_SPOM)); }
struct Hit { p: vec3<f32>, sun: f32, miss: bool, ao: f32, root: f32, tex: vec2<f32> }
// the height of the land at a place that counts from g.org, and such a place from the middle of the world
fn th_l(p: vec2<f32>) -> f32 { return th(p + g.org.xy); }
fn abs_l(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(p.x + g.org.x, p.y, p.z + g.org.y); }
// (wp here, and the places in what comes back, count from g.org)
fn relief_march(wp: vec3<f32>, d: vec3<f32>, h0: f32, grad: vec2<f32>, dist: f32, fpx: f32, amp: f32, seed: f32) -> Hit {
    let top = SPOM_TOP * pv(P_TEX_SCALE) * amp;
    let r0 = wp.y - h0;
    let sink = -(d.y - dot(grad, d.xz));                        // how fast the ray sinks towards the ground
    let inv_sink = 1.0 / max(sink, 0.015);
    let tmax = min((r0 + top) * inv_sink, max(3.5, dist * 0.35));
    var o = Hit(wp + d * clamp(r0 * inv_sink, 0.0, tmax), 1.0, false, 1.0, 0.0, wp.xz);
    o.tex = o.p.xz;
    // the finest level that covers the ray and is not finer than the pixel; the change of level is dithered
    var l = -1;
    let reach = length(d.xz) * tmax + 0.1;
    var rim = 0.0;
    for (var i = 0; i < REL_N; i++) {
        let away = abs(wp.xz - rel[i].xy);
        let a = max(away.x, away.y) + reach;
        if (a < rel[i].z && (i == REL_N - 1 || rel[i].w > fpx * (0.25 + 0.15 * seed))) {
            l = i;
            if (i < REL_N - 1) { rim = 2.0 * smoothstep(0.35, 0.95, a / rel[i].z); }
            break;
        }
    }
    if (l < 0) { return o; }
    let tx = rel[l].w;
    let inv_tx = 1.0 / tx;
    let inv_span = inv_tx * (1.0 / 2048.0);
    let org_xz = wp.xz + rel[4 + l].xy;
    let far = wp.xz + d.xz * tmax;
    let bend = (th_l(far) - h0 - dot(grad, d.xz) * tmax) * (1.0 / max(tmax * tmax, 1.0e-4));
    let lod0 = clamp(max(log2(max(fpx * inv_tx, 1.0)), rim), 0.0, 4.0);       // detail smaller than the pixel is not looked for
    let m0 = i32(lod0);
    // Preserve sign when clamping near-zero d.xz to avoid stalling grazing marches
    let s_dxz = select(d.xz, select(vec2<f32>(-1.0e-6), vec2<f32>(1.0e-6), d.xz >= vec2<f32>(0.0)), abs(d.xz) < vec2<f32>(1.0e-6));
    let inv = 1.0 / s_dxz;
    var t = clamp((r0 - top) * inv_sink, 0.0, tmax);            // the air above the highest stone is skipped
    var m = max(m0, 2);                                         // the mesh lies close over the surface: there is not far to go
    let s_eps = sign(d.xz) * 1.0e-3;
    let step_dir = step(vec2<f32>(0.0), d.xz);
    var size = tx * f32(1 << u32(m));
    var inv_size = inv_tx * exp2(-f32(m));
    var mask = (2048 >> u32(m)) - 1;
    var ra = r0 - sink * t - bend * t * t;
    var has_prev_h = false;
    var prev_h = 0.0;
    var hit = false;
    for (var i = 0; i < 72; i++) {
        let p = org_xz + d.xz * t;
        let c = floor(p * inv_size + s_eps);
        let ex = ((c + step_dir) * size - p) * inv;
        let te = min(t + max(min(ex.x, ex.y), size * 0.02), tmax);
        let rb = r0 - sink * te - bend * te * te;
        let hm = textureLoad(rel_t, vec2<i32>(c) & vec2<i32>(mask), l, m).g * amp;
        if (min(ra, rb) > hm) {                                  // over the highest point of this cell: on to the next, looking wider
            t = te;
            ra = rb;
            has_prev_h = false;
            if (t >= tmax) { break; }
            if (m < 6) {
                m += 1;
                size *= 2.0;
                inv_size *= 0.5;
                mask = mask >> 1u;
            }
            continue;
        }
        if (m > m0) {
            m -= 1;
            size *= 0.5;
            inv_size *= 2.0;
            mask = (mask << 1u) | 1;
            continue;
        }
        var ha = prev_h;
        if (!has_prev_h) { ha = textureSampleLevel(rel_t, mat_smp, p * inv_span, l, lod0).r * amp; }
        let ga = ra - ha;
        if (ga <= 0.0) { hit = true; break; }
        let hb = textureSampleLevel(rel_t, mat_smp, (org_xz + d.xz * te) * inv_span, l, lod0).r * amp;
        let gb = rb - hb;
        if (gb <= 0.0) {
            var lo = t;
            var hi = te;
            var g_lo = ga;
            var g_hi = gb;
            // Close-range bisection refinement sharpens stone, pebble and root silhouettes (<6m: 4 steps, <14m: 3 steps)
            if (dist < 35.0 && (hi - lo) > tx * 0.25) {
                let r_max = select(select(2, 3, dist < 14.0), 4, dist < 6.0);
                for (var r = 0; r < r_max; r++) {
                    let mid = 0.5 * (lo + hi);
                    let r_mid = r0 - sink * mid - bend * mid * mid;
                    let g_mid = r_mid - textureSampleLevel(rel_t, mat_smp, (org_xz + d.xz * mid) * inv_span, l, lod0).r * amp;
                    if (g_mid > 0.0) { lo = mid; g_lo = g_mid; } else { hi = mid; g_hi = g_mid; }
                }
            }
            t = mix(lo, hi, g_lo / max(g_lo - g_hi, 1.0e-6));
            hit = true;
            break;
        }
        t = te;
        ra = rb;
        prev_h = hb;
        has_prev_h = true;
        if (t >= tmax) { break; }
    }
    o.miss = !hit && t >= tmax && ra > top;     // out through the lid again: only sky or farther land behind it
    o.p = wp + d * t;
    let h_uv = (org_xz + d.xz * t) * inv_span;
    let here = textureSampleLevel(rel_t, mat_smp, h_uv, l, lod0);
    o.root = here.b;
    // a height map has no texture for upright faces: on the side of a stone one texel would be drawn out into a streak. There the way
    // down the side counts as distance too, so the texture runs on over the edge at its own scale
    if (lod0 < 2.5) {
        let ld = lod0 + 1.0;
        let s1 = tx * exp2(ld);
        let du = s1 * inv_span;
        let up = vec2<f32>(
            textureSampleLevel(rel_t, mat_smp, h_uv + vec2<f32>(du, 0.0), l, ld).r - textureSampleLevel(rel_t, mat_smp, h_uv - vec2<f32>(du, 0.0), l, ld).r,
            textureSampleLevel(rel_t, mat_smp, h_uv + vec2<f32>(0.0, du), l, ld).r - textureSampleLevel(rel_t, mat_smp, h_uv - vec2<f32>(0.0, du), l, ld).r
        ) * (amp * (0.5 / s1));
        let steep = length(up);
        o.tex = o.p.xz + up * ((1.0 / max(steep, 1.0e-3)) * smoothstep(0.35, 1.1, steep) * here.r * amp * 1.2);
    } else {
        o.tex = o.p.xz;
    }
    let hs0 = here.r * amp;
    // towards the sun: the relief shades itself, softer the farther the blocker is. Wider mips stand in for the wider part of the penumbra
    let sun = g.sun.xyz;
    let rise = sun.y - dot(grad, sun.xz);
    if (ground_in_sun && rise > 0.02 && sun.y > -0.01 && top > hs0 + 0.0015) {
        let ls = min((top - hs0) / rise, 1.6);
        var sh = 0.0;
        let ns = select(10, 5, g.jit.z > 0.5);
        let inv_ns = 1.0 / f32(ns);
        let f_off = select(0.35 + seed * 0.5, seed, g.jit.z > 0.5);
        let amp_c = min(amp, 1.0);
        let sun_uv_step = sun.xz * inv_span;
        let sh_k = 0.06 * inv_tx;
        for (var i = 0; i < ns; i++) {
            let f = (f32(i) + f_off) * inv_ns;
            let ts = ls * f * f;
            let sh_lod = max(log2(max(ts * sh_k, 1.0)), lod0);
            let over = textureSampleLevel(rel_t, mat_smp, h_uv + sun_uv_step * ts, l, sh_lod).r * amp - (hs0 + rise * ts) - 0.0015;
            sh = max(sh, over / (0.004 + ts * 0.12));
            if (sh >= 1.0) { break; }
        }
        o.sun = 1.0 - clamp(sh, 0.0, 1.0) * amp_c;
    }
    // and the sky: how far the surroundings, at three sizes, stand above this point
    var k_ao = lod0 + 1.5;
    var inv_r_ao = 1.0 / (tx * exp2(k_ao) * 1.4);
    let inv_r_step = exp2(-1.7);
    var h_ao = 0.0;
    var clamped_6 = false;
    for (var i = 0; i < 3; i++) {
        if (!clamped_6) {
            h_ao = textureSampleLevel(rel_t, mat_smp, h_uv, l, min(k_ao, 6.0)).r;
            if (k_ao >= 6.0) { clamped_6 = true; }
        }
        o.ao *= 1.0 - clamp((h_ao * amp - hs0) * inv_r_ao, 0.0, 0.45);
        k_ao += 1.7;
        inv_r_ao *= inv_r_step;
    }
    return o;
}
// set by the relief cache: shade_ground then stops once it knows the materials
var<private> baking: bool = false;
var<private> bake_h0: f32 = -1.0e9;
var<private> baked_mix: Mix;
var<private> baked_rock: f32;
// set by fs_terrain before it calls shade_ground (the far marches leave them alone), and read back after
var<private> spom_amp: f32 = 0.0;
var<private> spom_seed: f32 = 0.5;
var<private> spom_hit: vec3<f32>;       // from g.org
var<private> spom_over: f32 = 0.0;      // how high the lid hangs over the land where no relief was marched
var<private> spom_miss: bool = false;
var<private> cached_cl: f32 = -1.0;
var<private> ground_in_sun: bool = true;
// tone wandering over soil and grass at 2 to 25 m: damp, trodden, thin or lush. Noise, not a scan: a photograph of land shows its stones
fn soft_drift(p: vec2<f32>, fp: f32) -> f32 {
    let q = p + (vec2<f32>(vn(p, 0.06, fp), vn(p + vec2<f32>(190.0, 37.0), 0.06, fp)) - 0.5) * 9.0;
    return 0.62 + 0.76 * (vn(rot_soft(q), 0.0113, fp) * 0.30 + vn(q, 0.041, fp) * 0.30 + vn(rot_soft(q), 0.13, fp) * 0.22 + vn(q + vec2<f32>(51.0, 88.0), 0.43, fp) * 0.18);
}
fn rot_soft(p: vec2<f32>) -> vec2<f32> { return vec2<f32>(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8); }
// the trees around this point (set by fs_terrain from the instance grid): how much litter their crowns have dropped here, how much of
// it is needles, and the foot of the nearest trunk (xz, radius)
var<private> tree_litter: f32 = 0.0;
var<private> tree_needles: f32 = 0.0;
var<private> tree_foot: vec3<f32> = vec3<f32>(1.0e9, 1.0e9, 0.0);
// soil and litter pile up against a trunk, and big trees send roots out over the ground, winding, forking apart and sinking away after
// two or three metres. Metres above the surrounding ground; root_k = how much of this spot is bare root
var<private> root_k: f32 = 0.0;
fn foot_mound(xz: vec2<f32>) -> f32 {
    root_k = 0.0;
    let v = xz - (tree_foot.xy - g.org.xy);
    let max_r = tree_foot.z + 3.2;
    let r2 = dot(v, v);
    if (r2 > max_r * max_r) { return 0.0; }
    let r = sqrt(r2);
    let e = max(r - tree_foot.z, 0.0);
    let soil = 0.085 * exp2(-e * (3.2 * 1.44269504));
    if (tree_foot.z < 0.15) { return soil; }
    let key = hash2(vec2<i32>(floor(tree_foot.xy * 8.0)));
    let n = floor(5.0 + key * 3.0);
    let inv_n = 1.0 / n;
    let bend = (vnoise(v * 0.9 + vec2<f32>(key * 70.0, 5.0)) - 0.5) * 1.5 * min(e, 1.5) + (vnoise(v * 3.1 + vec2<f32>(3.0, key * 50.0)) - 0.5) * 0.35 * min(e, 1.0);
    let s = (atan2(v.y, v.x) + bend) * (1.0 / 6.2831853) * n + key * 9.0;
    let own = hash2(vec2<i32>(i32((floor(s) % n + n) % n), i32(key * 4096.0)));       // every root has its own length and thickness
    let side = abs(fract(s) - 0.5) * (6.2831853 * inv_n) * r;                         // metres from the middle of the root
    let long = 1.2 + 1.8 * own;
    let e_frac = min(e / long, 1.0);
    let wide = (0.045 + 0.20 * tree_foot.z * (0.6 + 0.6 * own)) * (1.0 - 0.75 * e_frac);
    let sw = side / wide;
    let prof = max(1.0 - sw * sw, 0.0);
    let rise = sqrt(prof) * wide * 1.15 * (1.0 - smoothstep(0.55, 1.0, e_frac)) * (0.75 + 0.5 * vnoise(v * 4.0 + vec2<f32>(key * 31.0, 9.0)));
    root_k = smoothstep(0.006, 0.030, rise);
    return min(max(soil, rise) + 0.3 * min(soil, rise), 0.19);
}

// value noise that fades to its mean once its features are smaller than a pixel (fp = metres per pixel), so far ground never sparkles
fn vn(p: vec2<f32>, f: f32, fp: f32) -> f32 {
    let k = 1.0 - smoothstep(0.22, 0.55, fp * f);
    if (k <= 0.0) { return 0.5; }
    return mix(0.5, vnoise(p * f), k);
}
// the same for a place that counts from g.org: the pattern is that of the world, and fine however far out
fn vl(p: vec2<f32>, f: f32, fp: f32) -> f32 {
    let k = 1.0 - smoothstep(0.22, 0.55, fp * f);
    if (k <= 0.0) { return 0.5; }
    return mix(0.5, vnoise_c(p * f, g.org.xy * f), k);
}
fn vn_d(p: vec2<f32>, f: f32, fp: f32) -> vec3<f32> {
    let k = 1.0 - smoothstep(0.22, 0.55, fp * f);
    if (k <= 0.0) { return vec3<f32>(0.5, 0.0, 0.0); }
    let v = vnoise_d(p * f);
    return vec3<f32>(mix(0.5, v.x, k), v.yz * (k * f));
}
// relief too small for the terrain itself, as a height in metres: crags on rock (kind 0), dune crests on sand (kind 1)
fn relief_h(p: vec2<f32>, kind: f32, fp: f32) -> f32 {
    if (kind < 0.5) {
        let q = p + (vec2<f32>(vn(p, 0.006, fp), vn(p + vec2<f32>(300.0, 80.0), 0.006, fp)) - 0.5) * 120.0;
        return vn(q, 0.013, fp) * 13.0 + vn(q + vec2<f32>(9.0, 4.0), 0.037, fp) * 6.0 + vn(p + vec2<f32>(2.0, 31.0), 0.13, fp) * 1.6 + vn(p, 0.47, fp) * 0.35;
    }
    let q = p + vec2<f32>(vn(p, 0.004, fp), vn(p + vec2<f32>(50.0, 0.0), 0.004, fp)) * 160.0;
    let c = 1.0 - abs(2.0 * vn(vec2<f32>(q.x * 0.35 + q.y * 0.94, q.y * 0.15), 0.016, fp) - 1.0);
    return c * c * 7.0 + vn(p, 0.05, fp) * 0.8;
}
// xy = analytic gradient, z = height (3x fewer noise evals than finite differences)
fn relief_grad(p: vec2<f32>, kind: f32, fp: f32) -> vec3<f32> {
    if (kind < 0.5) {
        if (fp >= 91.67) { return vec3<f32>(0.0, 0.0, 10.475); }
        let wx = vn_d(p, 0.006, fp);
        let wy = vn_d(p + vec2<f32>(300.0, 80.0), 0.006, fp);
        let q = p + (vec2<f32>(wx.x, wy.x) - 0.5) * 120.0;
        let r1 = vn_d(q, 0.013, fp) * 13.0;
        let r2 = vn_d(q + vec2<f32>(9.0, 4.0), 0.037, fp) * 6.0;
        let r3 = vn_d(p + vec2<f32>(2.0, 31.0), 0.13, fp) * 1.6;
        let r4 = vn_d(p, 0.47, fp) * 0.35;
        let gq = r1.yz + r2.yz;
        let gp = vec2<f32>(
            gq.x * (1.0 + 120.0 * wx.y) + gq.y * (120.0 * wy.y),
            gq.x * (120.0 * wx.z) + gq.y * (1.0 + 120.0 * wy.z),
        ) + r3.yz + r4.yz;
        return vec3<f32>(gp, r1.x + r2.x + r3.x + r4.x);
    }
    if (fp >= 137.5) { return vec3<f32>(0.0, 0.0, 0.4); }
    let wx = vn_d(p, 0.004, fp);
    let wy = vn_d(p + vec2<f32>(50.0, 0.0), 0.004, fp);
    let q = p + vec2<f32>(wx.x, wy.x) * 160.0;
    let nv = vn_d(vec2<f32>(q.x * 0.35 + q.y * 0.94, q.y * 0.15), 0.016, fp);
    let s = 2.0 * nv.x - 1.0;
    let c = 1.0 - abs(s);
    let d_nv = -28.0 * c * sign(s);
    let gq = vec2<f32>(nv.y * 0.35, nv.y * 0.94 + nv.z * 0.15) * d_nv;
    let gp = vec2<f32>(
        gq.x * (1.0 + 160.0 * wx.y) + gq.y * (160.0 * wy.y),
        gq.x * (160.0 * wx.z) + gq.y * (1.0 + 160.0 * wy.z),
    );
    let r2 = vn_d(p, 0.05, fp) * 0.8;
    return vec3<f32>(gp + r2.yz, c * c * 7.0 + r2.x);
}
// the colour of grass at a place: lush where it is wet, straw where it is dry (dry: 0..1); fp = pixel footprint for the noise
fn grass_colour(xz: vec2<f32>, cm: vec2<f32>, dry: f32, fp: f32) -> vec3<f32> {
    let v = vn(xz, 0.045, fp) * 0.5 + vn(xz + vec2<f32>(6130.0, 970.0), 0.0031, fp) * 0.5;
    let lush = mix(vec3<f32>(0.052, 0.090, 0.024), vec3<f32>(0.092, 0.130, 0.036), v);
    let c = mix(mix(vec3<f32>(0.12), lush, pv(P_GRASS_GREEN)), vec3<f32>(0.300, 0.245, 0.095), dry);
    // the year of the grass: fresh in May, duller from August, pale and half dead in the cold months
    let wi = 0.5 + 0.5 * cos((g.year.x - 25.0) * 0.0172142);
    let cold = smoothstep(0.45, 0.95, wi) * (0.45 + 0.25 * v);
    let may = exp(-pow((g.year.x - 135.0) / 28.0, 2.0));
    return mix(c * (vec3<f32>(1.0) + vec3<f32>(0.02, 0.12, -0.05) * may), vec3<f32>(0.185, 0.160, 0.085), cold);
}
fn forest_mean(xz: vec2<f32>, n: vec3<f32>, vis: f32, cm: vec2<f32>) -> vec3<f32> {
    lg_far = true;
    let ml = mean_leaf(cm);                              // it also says whose leaf that is
    let a = leaf_grade(ml, 0.55, xz);
    return canopy_shade(a, normalize(mix(n, vec3<f32>(0.0, 1.0, 0.0), 0.55)), 0.60, vis) * 0.92;
}

// slope of a moving field of ripples, f per metre
fn ripple(p: vec2<f32>, f: f32, drift: vec2<f32>) -> vec2<f32> {
    let q = (p + drift) * f;
    return vnoise_d(vec2<f32>(0.8 * q.x - 0.6 * q.y, 0.6 * q.x + 0.8 * q.y)).yz;
}
// What a ray leaving the water meets: the crowns and the land of the generated window, as a surface in mean colours. a = 1 if it met something
@group(0) @binding(23) var<storage, read> crowns: array<f32>;      // highest of ground and crown per 4.5 m
fn crown_h(p: vec2<f32>) -> f32 {
    let u = p * (1.0 / TS);
    let i = vec2<i32>(floor(u));
    let f = u - floor(u);
    let a = vec2<u32>(i & vec2<i32>(4095));
    let b = vec2<u32>((i + 1) & vec2<i32>(4095));
    return mix(mix(crowns[a.y * HM + a.x], crowns[a.y * HM + b.x], f.x), mix(crowns[b.y * HM + a.x], crowns[b.y * HM + b.x], f.x), f.y);
}
fn land_mirror(wp: vec3<f32>, r: vec3<f32>, dist: f32) -> vec4<f32> {
    let k = 1.0 - smoothstep(2500.0, 4000.0, dist);
    if (k <= 0.0) { return vec4<f32>(0.0); }
    var t = 4.0;
    var tp = 0.0;
    var hit = false;
    for (var i = 0; i < 34; i++) {
        let p = wp + r * t;
        if (crown_h(p.xz) > p.y + 0.3) { hit = true; break; }
        tp = t;
        t = t * 1.17 + 1.5;
    }
    if (!hit) { return vec4<f32>(0.0); }
    for (var i = 0; i < 5; i++) {
        let m = 0.5 * (tp + t);
        let p = wp + r * m;
        if (crown_h(p.xz) > p.y + 0.3) { t = m; } else { tp = m; }
    }
    let p = wp + r * t;
    let gy = hmap_h(p.xz);
    let n = normalize(vec3<f32>(-r.x, 0.8, -r.z));
    let vis = land_light(p).y;
    let deepk = clamp((p.y - gy) * (1.0 / 9.0), 0.15, 1.0);        // dark between the trunks, lighter up in the crowns
    lg_far = true;
    let ml = mean_leaf(climate(p.xz, gy));
    lg_y = gy;
    var col = canopy_shade(leaf_grade(ml, 0.55, floor(p.xz * (1.0 / 9.0)) * 9.0), n, deepk, vis * deepk);
    let e = 9.0;
    let hx_p = hmap_h(p.xz + vec2<f32>(e, 0.0));
    let hz_p = hmap_h(p.xz + vec2<f32>(0.0, e));
    let steep = abs(hx_p - gy) + abs(hz_p - gy);
    // the map of crowns keeps the highest point of each texel, so on a slope bare ground stands a little above itself too
    let wood = smoothstep(1.0, 3.5, crown_h(p.xz) - gy - steep * 0.6);
    if (wood < 1.0) {
        let ln = normalize(vec3<f32>(hmap_h(p.xz - vec2<f32>(e, 0.0)) - hx_p, 2.0 * e, hmap_h(p.xz - vec2<f32>(0.0, e)) - hz_p));
        let bare = mix(vec3<f32>(0.085, 0.095, 0.040), vec3<f32>(0.20, 0.175, 0.15), smoothstep(0.12, 0.30, 1.0 - ln.y));
        col = mix(bare * (sun_col() * max(dot(ln, g.sun.xyz), 0.0) * vis + g.amb_sky.rgb), col, wood);
    }
    return vec4<f32>(fogged(col, t, r), k);
}
var<private> frag_z: f32 = 0.0;                         // depth of the land's mesh in the pixel being shaded
var<private> geo_n: vec3<f32>;                         // normal of the triangle being shaded, 0 where there is none
// ---- Rock faces stand out from the smooth terrain by the height map of their scan, read at two sizes: stones and cracks, and bulges of
// metres. Like the ground, the mesh is lifted (here along its normal, see lid() in terrain.wgsl) to be the lid of a shell, and the view ray
// is followed from the lid to the stone. At the rim of a cliff the terrain bends away under the ray: where no stone stands in its way it
// leaves the shell again and what lies behind is seen. That is what breaks the outline up.
const ROCK_A1: f32 = 0.22;
const ROCK_A2: f32 = 0.46;
const ROCK_A3: f32 = 0.52;          // the blocks
const ROCK_TOP: f32 = 0.60;         // no stone stands higher or lies deeper
const ROCK_FAR: f32 = 170.0;
fn rock_fade(dist: f32) -> f32 { return (1.0 - smoothstep(ROCK_FAR * 0.5, ROCK_FAR, dist)) * step(0.5, pv(P_SPOM)) * min(pv(P_GROUND_DETAIL), 1.0); }
fn rock_uv(p: vec3<f32>, a: i32) -> vec2<f32> {
    if (a == 2) { return p.xz; }
    return vec2<f32>(select(p.x, p.z, a == 1), -p.y);
}
// Rock breaks along joints into blocks, and every block weathers back by its own amount: cells in beds 0.8 m high, shifted from bed to bed.
// In space, not on a projection, so a corner shows the same block on both sides. 0 = the bottom of a joint, 1 = the proudest block
fn rock_blocks(p: vec3<f32>) -> f32 {          // p from g.org
    let nv = vnoise_d_c(vec2<f32>(p.x + 0.6 * p.z, p.z - 0.6 * p.x + 0.5 * p.y) * 0.16, vec2<f32>(g.org.x + 0.6 * g.org.y, g.org.y - 0.6 * g.org.x) * 0.16);
    let far = g.org.xy * (1.0 / 1.35);
    let far_i = floor(far);
    let sway = vec3<f32>(nv.y * 0.3, nv.x - 0.5, nv.z * 0.3);
    let q = (p + sway * vec3<f32>(1.8, 2.6, 1.8)) * vec3<f32>(1.0 / 1.35, 1.0 / 0.80, 1.0 / 1.35);
    let y0 = floor(q.y - 0.5);
    var f1 = 1.0e3;
    var f2 = 1.0e3;
    var own = 0.0;
    for (var j = 0; j < 2; j++) {
        let y = y0 + f32(j);
        let bed = hash2(vec2<i32>(i32(y), 911));
        let v = q.xz + (far - far_i) + vec2<f32>(bed, fract(bed * 37.0)) * 5.0;
        let b = floor(v - 0.5);
        for (var i = 0; i < 4; i++) {
            let c = b + vec2<f32>(f32(i & 1), f32(i >> 1u));
            let ci = vec2<i32>(c) + vec2<i32>(far_i) + vec2<i32>(i32(y) * 57, i32(y) * 131);
            let r = hash2(ci);
            let e = vec3<f32>(c.x + 0.2 + 0.6 * r, y + 0.3 + 0.4 * fract(r * 57.0), c.y + 0.2 + 0.6 * fract(r * 113.0)) - vec3<f32>(v.x, q.y, v.y);
            let m = dot(e, e);
            if (m < f1) { f2 = f1; f1 = m; own = fract(r * 271.0); } else if (m < f2) { f2 = m; }
        }
    }
    let gap = sqrt(f2) - sqrt(f1);
    return smoothstep(0.0, 0.26, gap) * (0.35 + 0.65 * own) * (1.0 - 0.35 * f1);
}
// where a cliff is broken into blocks, and where it stands in one piece
fn rock_broken(p: vec3<f32>) -> f32 { return 0.10 + 0.90 * smoothstep(0.34, 0.60, vnoise(vec2<f32>(p.x + p.z * 0.7, p.y * 1.6 + p.z * 0.4) * 0.045)); }
// height of the stones over the smooth terrain. br = rock_broken, w = share of the three projections
fn rock_d(p: vec3<f32>, br: f32, w: vec3<f32>, ml: i32, inv_s: f32, inv_s5: f32, fp: f32, fine: bool) -> f32 {
    let bw_k = ROCK_A3 * br * (1.0 - smoothstep(0.15, 0.5, fp));
    var h = 0.0;
    if (bw_k > 0.0) { h = (rock_blocks(p) - 0.55) * bw_k; }
    var hm = 0.0;
    var ws = 0.0;
    for (var a = 0; a < 3; a++) {
        let wa = select(select(w.x, w.y, a == 1), w.z, a == 2);
        if (wa < 0.02) { continue; }
        let uv = rock_uv(p, a);
        mat_axis = a;
        var ha = (mat_height(ml, uv + vec2<f32>(31.0, 7.0), inv_s5, fp) - 0.5) * ROCK_A2;
        if (fine && fp < 0.12) { ha += (mat_height(ml, uv, inv_s, fp) - 0.5) * ROCK_A1; }
        hm += wa * ha;
        ws += wa;
    }
    mat_axis = 2;
    if (ws > 0.0) { h += hm / ws; }
    return clamp(h, -ROCK_TOP, ROCK_TOP);
}
struct Rock { p: vec3<f32>, n: vec3<f32>, sun: f32, ao: f32, miss: bool }
// (wp, and the place that comes back, count from g.org)
fn rock_march(wp: vec3<f32>, d: vec3<f32>, h0: f32, ng: vec3<f32>, w: vec3<f32>, ml: i32, size: f32, fp: f32, dist: f32, k: f32) -> Rock {
    let top = ROCK_TOP * k;
    let br = rock_broken(abs_l(wp));
    let inv_s = 1.0 / size;
    let inv_s5 = inv_s * (1.0 / 5.3);
    let fq = max(fp * 1.5, 0.008);       // finer than this the heights are steps of the 8 bits they are stored in
    let r0 = (wp.y - h0) * ng.y;         // height over the terrain, square to it
    let into = -dot(d, ng);
    // how far the ray can stay among the stones. The terrain bends away under it as a parabola: it either comes down to the deepest joint
    // or turns and leaves the shell again, on a mountainside only after tens of metres
    let pb = wp + d * 10.0;
    let bend0 = ((pb.y - th_l(pb.xz)) * ng.y - r0 + into * 10.0) * 0.01;
    let disc = into * into - 4.0 * bend0 * (r0 + top);
    var tmax = into / max(bend0, 1.0e-5);
    if (disc >= 0.0) {
        let sdisc = sqrt(disc);
        if (into + sdisc > 1.0e-4) { tmax = 2.0 * (r0 + top) / (into + sdisc); }
    }
    tmax = clamp(tmax * 1.1, 0.3, 90.0);
    let steps = i32(clamp(tmax * 3.5, 9.0, 60.0));
    let min_dt = tmax / f32(steps - 1);
    // the terrain under the ray, through three points of it
    let pm = wp + d * (0.5 * tmax);
    let pe = wp + d * tmax;
    let rm = (pm.y - th_l(pm.xz)) * ng.y;
    let re = (pe.y - th_l(pe.xz)) * ng.y;
    let inv_t = 1.0 / tmax;
    let b = (4.0 * rm - 3.0 * r0 - re) * inv_t;
    let a = (2.0 * r0 + 2.0 * re - 4.0 * rm) * (inv_t * inv_t);
    var t = 0.0;
    var tp = 0.0;
    var hit = false;
    for (var i = 0; i < steps; i++) {
        let r = r0 + t * (b + a * t);
        let fall = max(-(b + 2.0 * a * t), 0.0);       // how fast the ray comes down
        var gap = r - top;
        if (gap <= 0.0) {
            gap = r - rock_d(wp + d * t, br, w, ml, inv_s, inv_s5, fq, false) * k;
            if (gap <= 0.0) { hit = true; break; }
            tp = t;
            t += max(gap / (fall + 0.9), min_dt);
        } else {
            tp = t;
            t += max((gap + 0.05 * top) / max(fall, 1.0e-3), min_dt);
        }
        if (t >= tmax) { t = tmax; break; }
    }
    if (hit) {
        tp = max(tp - max(0.12, 0.25 / max(into, 0.15)), 0.0);
        let j_base = select(select(5, 7, dist < 24.0), 4, dist > 55.0);
        let j_max = select(j_base, min(j_base, 2), k < 0.25);
        for (var j = 0; j < j_max; j++) {
            let m = 0.5 * (tp + t);
            if (r0 + m * (b + a * m) > rock_d(wp + d * m, br, w, ml, inv_s, inv_s5, fq, true) * k) { tp = m; } else { t = m; }
        }
    }
    var rh = r0 + t * (b + a * t);
    if (!hit && tmax > 2.0) {
        // the land need not bend evenly: before a ray is let past, it is held against the land itself
        let s_step = tmax * (1.0 / 12.0);
        for (var i = 1; i <= 12; i++) {
            let s = s_step * f32(i);
            let q = wp + d * s;
            if (q.y < th_l(q.xz)) {
                var lo = s - s_step;
                t = s;
                for (var j = 0; j < 5; j++) {
                    let m = 0.5 * (lo + t);
                    let qm = wp + d * m;
                    if (qm.y < th_l(qm.xz)) { t = m; } else { lo = m; }
                }
                rh = 0.0;
                hit = true;
                break;
            }
        }
    }
    let p = wp + d * t;
    var o = Rock(p, vec3<f32>(0.0), 1.0, 1.0, false);
    o.miss = !hit && rh > -0.4 * top;
    if (o.miss) { return o; }
    // how the blocks lean, for the light: the scans bring their own normals
    let e = clamp(fp * 0.5, 0.015, 0.16);
    let bk = k * br * ROCK_A3 * (1.0 - smoothstep(0.15, 0.5, fp)) * (1.0 / e);
    if (bk > 0.0) {
        let ref_a = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(ng.y) > 0.9);
        let t1 = normalize(cross(ref_a, ng));
        let t2 = cross(ng, t1);
        let b0 = rock_blocks(p);
        let gt1 = rock_blocks(p + t1 * e) - b0;
        let gt2 = rock_blocks(p + t2 * e) - b0;
        o.n = -(t1 * gt1 + t2 * gt2) * bk;
        let nl2 = dot(o.n, o.n);
        if (nl2 > 2.56) { o.n *= 1.6 * inverseSqrt(nl2); }
    }
    o.ao = mix(1.0, 0.45 + 0.55 * smoothstep(-0.7 * top, 0.35 * top, rh), k);
    // the stones shade each other
    let sun = g.sun.xyz;
    let up = dot(sun, ng);
    if (ground_in_sun && up > 0.02 && sun.y > -0.01 && top > rh + 0.004) {
        let ls = min((top - rh) / up, 1.8);
        let fq_s = fq * 1.5;
        let jit_on = g.jit.z > 0.5;
        var sh = 0.0;
        for (var i = 1; i <= 3; i++) {
            let f = select(f32(i) * (1.0 / 3.0), (f32(i) - 0.7 + spom_seed * 0.6) * (1.0 / 3.0), jit_on);
            let s = ls * f * f;
            sh = max(sh, (rock_d(p + sun * s, br, w, ml, inv_s, inv_s5, fq_s, false) * k - rh - up * s - 0.004) / (0.012 + 0.16 * s));
            if (sh >= 1.0) { break; }
        }
        o.sun = 1.0 - clamp(sh, 0.0, 1.0);
    }
    return o;
}

// ---- What a place is, before any light: the things that are dear to work out (climate, the noises, how much wood and grass, which
// materials) and change slowly from place to place. The land cache (site.rs) keeps them around the camera; site_at reads them from there,
// and where the cache does not reach site_fields and site_mix work them out as before.
struct Site {
    ok: bool, mixed: bool, h: f32,
    cmx: f32, cmy: f32, big: f32, ptch: f32, pat2: f32, reg: f32,
    dens0: f32, drift: f32, cover: f32, tall: f32, sward: vec3<f32>,
    id: vec3<i32>, w: vec3<f32>,
}
struct Bio { arid: f32, semi: f32, humid: f32, cold: f32, red: f32, alp: f32, shore: f32, dry: f32, frigid: f32 }
// how much of each biome is here (soft, so they run into each other over hundreds of metres)
fn bio_of(st: Site, h0: f32, slope_t: f32) -> Bio {
    let tl = lw_ln.x;
    let mo = st.cmy + (st.big - 0.5) * 0.05;
    let arid = 1.0 - smoothstep(0.19, 0.33, mo);
    let semi = (1.0 - arid) * (1.0 - smoothstep(0.36, 0.52, mo));
    let alp = smoothstep(tl - 90.0, tl + 70.0, h0 + (st.big - 0.5) * 90.0);
    return Bio(arid, semi, max(1.0 - arid - semi, 0.0), 1.0 - smoothstep(0.24, 0.42, st.cmx + (st.big - 0.5) * 0.06),
               smoothstep(0.46, 0.60, st.reg + slope_t * 0.5),          // badlands instead of dunes: by region, and where it is hilly
               alp, shore_w(above_w, st.ptch),
               clamp(pv(P_DRYNESS) + semi * 0.85 + alp * 0.35 + (st.big - 0.5) * 0.30 + (0.50 - st.cmy) * 0.5, 0.0, 1.0),
               (1.0 - smoothstep(0.08, 0.22, st.cmx)) * (1.0 - arid));
}
// call terrain_h for the place first: above_w is read here
fn site_fields(xz: vec2<f32>, h0: f32, fpx: f32) -> Site {
    var st: Site;
    st.ok = false;
    st.mixed = false;
    st.h = h0;
    lw_ln = lw_lines(xz);
    let cm = climate(xz, h0);
    st.cmx = cm.x;
    st.cmy = cm.y;
    st.dens0 = tree_dens_c(xz, h0, 0.0, cm);
    // noise the biomes share: 22 m patches, 3 m mottling, 320 m drifts, 4 km regions
    st.ptch = vn(xz, 0.045, fpx) * 0.65 + vn(xz, 0.33, fpx) * 0.35;
    st.pat2 = vn(xz + vec2<f32>(2100.0, 470.0), 0.019, fpx);
    st.big = vn(xz + vec2<f32>(6130.0, 970.0), 0.0031, fpx);
    st.reg = vn(xz + vec2<f32>(335000.0, 21700.0), 0.00023, fpx);
    if (!baking) {
        st.drift = soft_drift(xz, fpx);
        // the grass, before the slope thins it
        let gc = grass_cover_pre(xz, h0, 0.0, cm, fpx, st.big, st.pat2, st.ptch, st.dens0);
        st.cover = gc.x;
        st.tall = sward_tall(xz, gc.y, fpx);
        st.sward = mix(sward_colour_pre(xz, cm, gc.y, fpx, st.big, st.pat2, st.drift), STRAW, 0.65 * sward_straw(gc.y) + 0.03) + vec3<f32>(0.016, 0.013, 0.006) * sward_flowers(xz, gc.y);
    } else {
        st.drift = 1.0;
        st.cover = 0.0;
        st.tall = 0.0;
        st.sward = vec3<f32>(0.0);
    }
    return st;
}
// the three strongest materials of the place and their shares (set tree_litter and tree_needles first)
fn site_mix(st: Site, xz: vec2<f32>, h0: f32, slope: f32, slope_t: f32, fpx: f32, dist: f32) -> Mix {
    let wp = vec3<f32>(xz.x, h0, xz.y);
    let cm = vec2<f32>(st.cmx, st.cmy);
    let big = st.big;
    let ptch = st.ptch;
    let pat2 = st.pat2;
    let b = bio_of(st, h0, slope_t);
    let arid = b.arid;
    let semi = b.semi;
    let humid = b.humid;
    let cold = b.cold;
    let red = b.red;
    let alp = b.alp;
    let shore = b.shore;
    let dry = b.dry;
    let frigid = b.frigid;
    let mo = cm.y + (big - 0.5) * 0.05;
    let tl = lw_ln.x;
    let forest = smoothstep(0.28, 0.72, st.dens0);
    let flat = 1.0 - smoothstep(0.03, 0.12, slope_t);
    let marsh = humid * smoothstep(0.62, 0.78, mo) * (1.0 - smoothstep(4.0, 16.0, h0 + (pat2 - 0.5) * 6.0)) * flat;
    let talus = smoothstep(0.07, 0.19, slope + (ptch - 0.5) * 0.05);
    let open = 1.0 - forest;

    var ash = 0.0;
    if (shore > 0.0) { ash = smoothstep(0.74, 0.80, vnoise(wp.xz * 0.00017 + vec2<f32>(5.0, 44.0))); }   // rare volcanic coasts
    let turf = smoothstep(0.35, 0.65, pat2);
    // who takes over from whom: cold thins the climate's choice, then marsh, high ground, steep ground and the shore each replace it
    let k4 = 1.0 - shore;
    let k3 = k4 * (1.0 - talus * 0.85);
    let k2 = k3 * (1.0 - alp);
    let k1 = k2 * (1.0 - marsh);
    // under a crown its litter covers most of what the climate put there
    var lit = 0.0;
    if (tree_litter > 0.0 && marsh < 1.0) {
        lit = tree_litter * (1.0 - marsh) * mix(0.45, 1.0, forest) * smoothstep(0.10, 0.75, tree_litter + (ptch - 0.5) * 1.1 + (vn(wp.xz, 1.3, fpx) - 0.5) * 0.5);
    }
    let k0 = k1 * (1.0 - frigid * 0.8) * (1.0 - 0.85 * lit);
    let trail_f = 1.0 - smoothstep(600.0, 2500.0, dist);
    var trail = 0.0;
    if (trail_f > 0.0 && k0 * (humid + semi) > 0.0) { trail = trail_w(wp.xz) * trail_f; }
    var pan = 0.0;
    if (flat > 0.0 && k0 * (arid + semi) > 0.0) {
        pan = smoothstep(0.62, 0.90, vn(wp.xz + vec2<f32>(1860.0, 13950.0), 0.0043, fpx) * 0.6 + pat2 * 0.25 + ptch * 0.15) * flat;
    }
    // every biome has more than one face: over a few kilometres a material gives way to a relative of it, so two savannas or two
    // stretches of dune do not look the same
    let s1 = smoothstep(0.40, 0.60, vn(wp.xz + vec2<f32>(41000.0, 7300.0), 0.00070, fpx));
    let s2 = smoothstep(0.40, 0.60, vn(wp.xz + vec2<f32>(9100.0, 52000.0), 0.00053, fpx));
    let s3 = smoothstep(0.42, 0.62, vn(wp.xz + vec2<f32>(77000.0, 31000.0), 0.00091, fpx));
    let pt = smoothstep(0.45, 0.65, pat2);
    top_w = vec4<f32>(0.0);
    top_id = vec4<i32>(M_SOIL);
    var v = 0.0;
    // temperate and conifer forest floor
    v = k0 * humid * forest * (1.0 - cold) * 0.75;
    put(M_LOAM, part(M_FDIRT, s1 * 0.8, v));
    put(M_HUMUS, k0 * humid * forest * (0.25 + 0.75 * smoothstep(0.35, 0.75, ptch)) * (1.0 - 0.6 * cold));
    v = k0 * humid * forest * cold * 1.1 + k1 * frigid * 0.45 * smoothstep(0.35, 0.7, ptch);
    put(M_NEEDLE, part(M_FROCK, s2 * 0.35 + talus * 0.4, v));
    // meadow, savanna grass in drifts, tundra and alpine turf; with bare soil patches and trodden trails
    v = k0 * (humid * open + semi * 0.55 * smoothstep(0.30, 0.60, pat2)) + k1 * frigid * 0.5 * smoothstep(0.3, 0.6, pat2)
        + k3 * alp * 0.7 * turf * (1.0 - smoothstep(tl + 60.0, tl + 260.0, h0));
    put(M_GRASS, part(M_STRAW, smoothstep(0.35, 0.75, dry + (ptch - 0.5) * 0.5), v));
    v = k0 * (humid * open * smoothstep(0.62, 0.86, pat2) * 0.5 + 0.002);
    put(M_SOIL, part(M_HARD, s3 * 0.3, v));
    v = k0 * ((humid + semi) * trail * 0.9 * smoothstep(0.35, 0.6, big) + semi * forest * 0.4);
    v = part(M_PATH, forest * 0.8, v);
    put(M_TRAIL, part(M_HARD, s2, v));
    // dry woodland and savanna
    v = k0 * semi * (0.45 + 0.55 * (1.0 - ptch));
    v = part(M_FDIRT, forest * 0.85, v);       // under trees the stones are buried in soil
    v = part(M_YSAND, s1, v);
    v = part(M_DSAND, pt * 0.5, v);
    put(M_YELLOW, part(M_PACKED, s3 * 0.4, v));
    put(M_ERODED, k0 * (semi * smoothstep(0.45, 0.80, ptch) * 0.9 + arid * red * 0.35));
    // sand desert, and cracked pans in its hollows
    v = k0 * arid * (1.0 - red) * (1.0 - pan) * 0.9;
    let sandy = v * smoothstep(0.40, 0.75, pat2);
    v = part(M_DUNE2, s1, v);
    v = part(M_WAVY, s3 * 0.5, v);
    put(M_DUNE, part(M_FOOT, pt * 0.06, v));
    v = part(M_RIPPLE, s2, sandy);
    put(M_SAND, part(M_PITTED, pt * 0.3, v));
    put(M_CRACK, part(M_DRIED, s3, k0 * (arid + semi * 0.12) * pan));
    // red badlands
    put(M_RUBBLE, part(M_DUSTY, s2 * 0.5, k0 * arid * red * 0.9 + k4 * talus * arid * red));
    put(M_CLAY, part(M_CLAY2, s1, k0 * arid * red * smoothstep(0.62, 0.92, pat2) * 0.45));
    // what the trees drop
    put(M_NEEDLE, k2 * lit * tree_needles * 1.1);
    v = k2 * lit * (1.0 - tree_needles);
    if (v > 0.0) {
        put(M_PATH, v * smoothstep(0.45, 0.70, vn(wp.xz + vec2<f32>(77.0, 31.0), 0.21, fpx)) * 0.45);
        put(M_FDIRT, v * 0.45);
        put(M_HUMUS, v * (0.35 + 0.6 * ptch));
    }
    // marsh
    put(M_MUD, part(M_RUT, s1 * 0.3, k2 * marsh * 0.8));
    put(M_BOG, part(M_PUDDLE, pt * 0.6, k2 * marsh * smoothstep(0.35, 0.70, ptch)));
    // stony ground: tundra, high ground, and below the cliffs
    let stony = k4 * talus * 0.5 * (1.0 - arid * red);
    // (in patches of unlike size: where four materials weigh the same over a whole slope, what is left after taking off the fourth is
    // rounding noise, which showed as stripes along the contours)
    var mixs = 0.0;
    if (stony > 0.0) { mixs = smoothstep(0.25, 0.75, vn(wp.xz + vec2<f32>(530.0, 88.0), 0.07, fpx) * 0.6 + ptch * 0.4); }
    put(M_GRAVEL, part(M_DUSTY, s1 * (0.15 + 0.2 * pt), k1 * frigid * 0.5 + k3 * alp * 0.7 + stony * (1.25 - 0.85 * mixs)));
    put(M_SCREE, part(M_LOOSE, s3 * (0.75 + 0.25 * pat2), k3 * alp * (0.25 + 0.6 * ptch) + stony * (0.45 + 0.85 * mixs)));
    // the shore
    let sweet = fresh * shore;            // lakes and rivers lie in washed stones, the sea in sand
    put(M_BEACH, (shore - sweet) * (1.0 - ash));
    put(M_ASH, shore * ash);
    var sw_w = sweet;
    if (shore > sweet) { sw_w += (shore - sweet) * smoothstep(0.55, 0.80, vn(wp.xz + vec2<f32>(6360.0, 180.0), 0.011, fpx)) * 1.2; }
    put(M_PEBBLE, part(M_WASH, s2 * (1.0 - fresh) + 0.35 * fresh, sw_w));
    // the three strongest are used; the fourth's weight is taken off so nothing pops as the order changes
    let wn = (top_w.xyz - top_w.w) * (1.0 / max(top_w.x + top_w.y + top_w.z - 3.0 * top_w.w, 1.0e-5));
    return Mix(top_id.xyz, wn, vec3<f32>(0.0), vec3<f32>(0.0));
}
var<private> frag_px: vec2<f32> = vec2<f32>(-1.0);      // the pixel being shaded, where there is one
@group(0) @binding(195) var rt_refl_t: texture_2d<f32>;
@group(0) @binding(196) var rt_refl_s: sampler;
fn rt_refl_fetch(px: vec2<f32>) -> vec4<f32> {
    if (g.rt.w < 0.5 || px.x < 0.0) { return vec4<f32>(0.0); }
    let uv = px / vec2<f32>(textureDimensions(rt_refl_t));
    let v = textureSampleLevel(rt_refl_t, rt_refl_s, uv, 0.0);
    if (v.a <= 0.1) { return vec4<f32>(0.0); }
    return vec4<f32>(v.rgb * (1.0 / v.a), v.a);
}
// ---------------------------------------------------------------- streets and ground in towns
// Drawn over the materials of the land wherever people walk (way_at in common.wgsl): earth with ruts, gravel, cobbles, setts with kerbs and
// flags, a crown and ditches, tufts and stones at the edges, puddles, worn ways to the doors, straw before barns, coal dust by the mines.
struct Town {
    k: f32,                // how much of the ground this replaces
    alb: vec3<f32>,
    nxy: vec2<f32>,        // the lean of its surface
    rough: f32,
    water: f32,            // a puddle
    tread: f32,            // where feet and wheels go: snow does not lie whole there
}
const TOWN_FAR: f32 = 320.0;
// how much of a pattern of this size a pixel can still show
fn town_fine(size: f32, fp: f32) -> f32 { return 1.0 - smoothstep(size * 0.3, size * 0.9, fp); }
fn town_dice(c: vec2<i32>, seed: u32) -> vec4<f32> {
    let h = hash_u(bitcast<u32>(c.x) * 73856093u ^ bitcast<u32>(c.y) * 19349663u ^ seed);
    return vec4<f32>(f32(h & 255u), f32((h >> 8u) & 255u), f32((h >> 16u) & 255u), f32(h >> 24u)) * (1.0 / 255.0);
}
// Stones laid in rows: p in metres (x along a row, y across the rows). -> x: stone (1) or the gap between (0), yz: the lean of its top, w: its tone
fn town_stones(p: vec2<f32>, size: vec2<f32>, round_: f32, fp: f32) -> vec4<f32> {
    let row = floor(p.y / size.y);
    let shift = town_dice(vec2<i32>(i32(row), 7), 11u).x;
    let x = p.x / size.x + shift;
    let col = floor(x);
    let h = town_dice(vec2<i32>(i32(col), i32(row)), 29u);
    let f = vec2<f32>(x - col, p.y / size.y - row) - 0.5;
    // metres to the edge of the stone, its corners rounded
    let half = size * (0.5 - vec2<f32>(0.05 + 0.04 * h.y, 0.05 + 0.04 * h.z));
    let r = round_ * min(half.x, half.y);
    let q = abs(f * size) - half + r;
    let d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
    let fine = town_fine(min(size.x, size.y), fp);
    let on = mix(0.82, 1.0 - smoothstep(-fp - 0.004, fp + 0.004, d), fine);
    // the top falls off towards the edge, and each stone sits a little askew
    let fall = smoothstep(-0.55 * min(half.x, half.y), 0.0, d);
    let lean = (sign(f) * fall * select(vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), q.x > q.y) * (0.35 + 0.5 * round_) + (h.yz - 0.5) * 0.22) * fine;
    return vec4<f32>(on, lean, mix(1.0, 0.68 + 0.64 * h.x, fine));
}
// grain: the brightness of the scan that lies there, about its own mean
// dip: how low this spot lies among what is round it, -1 a rise .. 1 a hollow. steep: the slope of the land
fn town_ground(w: Way, xz: vec2<f32>, dist: f32, fp: f32, grain: f32, dip: f32, steep: f32) -> Town {
    var o = Town(0.0, vec3<f32>(0.0), vec2<f32>(0.0), 0.9, 0.0, 0.0);
    let kept = f32((w.what >> 8u) & 255u) * (1.0 / 255.0);
    let want = 1.0 - smoothstep(0.52, 0.68, kept);       // holes nobody fills
    // water runs off a slope and off a rise, and stands in a hollow
    let lie = 0.16 * dip + 0.05 * want;
    let holds = 1.0 - smoothstep(0.035, 0.09, steep);
    let cls = w.what & 3u;
    let stone = cls >= 2u;
    let turned = vec2<f32>(xz.x * 0.8 - xz.y * 0.6, xz.x * 0.6 + xz.y * 0.8);      // the noise's squares must not lie along the streets
    let n1 = vnoise(turned * 0.63) * 0.65 + vnoise(xz * 1.45 + vec2<f32>(3.0, 61.0)) * 0.35;
    let n2 = vnoise(xz * 3.9 + vec2<f32>(17.0, 5.0));
    let far = 1.0 - smoothstep(TOWN_FAR * 0.55, TOWN_FAR, dist);
    let across = vec2<f32>(-w.dir.y, w.dir.x);
    let side = select(-1.0, 1.0, w.lat >= 0.0);
    let u = abs(w.lat);
    let e = w.e + ((n2 - 0.5) * 0.20 + (n1 - 0.5) * 0.45) * select(1.0, 0.08, stone);
    let cross_ = 1.0 - smoothstep(-0.6, 0.4, w.e2);       // two ways meet: trodden all over, no ruts, no kerb
    let grit = 0.55 + 0.45 * grain;
    var k = select(1.0 - smoothstep(-0.20, 0.20, e), 1.0 - smoothstep(-0.02 - fp, 0.02 + fp, e), stone);
    var alb = vec3<f32>(0.0);
    var nxy = vec2<f32>(0.0);
    var rough = 0.92;
    var water = 0.0;
    var slope = 0.0;        // how the surface falls towards the edge (the crown, the ruts, the ditch), as d height / d u
    if (w.e < 1.2) {
        // the crown: water runs off to both sides
        slope = -0.11 * min(u / w.half, 1.0) * (1.0 - cross_);
        if (!stone) {
            let dry = smoothstep(0.30, 0.75, n1);
            alb = select(mix(vec3<f32>(0.105, 0.068, 0.040), vec3<f32>(0.215, 0.150, 0.088), dry), mix(vec3<f32>(0.160, 0.135, 0.100), vec3<f32>(0.255, 0.220, 0.165), dry), cls == 1u) * grit;
            // ---- two ruts of the carts, wandering
            let wander = (vnoise(vec2<f32>(w.along * 0.17, 3.0)) - 0.5) * 0.45 + (vnoise(vec2<f32>(w.along * 0.9, side * 5.0)) - 0.5) * 0.16;
            let ru = abs(w.lat + wander) - min(0.75, w.half * 0.55);
            let broad = mix(16.0, 60.0, vnoise(vec2<f32>(w.along * 0.55, side * 13.0 + 8.0)));       // here narrow and sharp, there churned wide
            let rut = exp2(-ru * ru * broad) * (1.0 - cross_) * mix(0.55, 1.0, n2);
            slope += rut * ru * select(4.5, 2.4, cls == 1u);
            alb *= 1.0 - rut * select(0.40, 0.24, cls == 1u);
            rough -= rut * 0.25;
            // between and beside the ruts: the hooves' strip, and on a quiet earth road grass in the middle
            let mid = 1.0 - smoothstep(0.18, 0.42, abs(w.lat + wander));
            if (cls == 0u && w.half < 2.0) {
                let green = mid * smoothstep(0.42, 0.62, vnoise(xz * 1.7)) * (1.0 - cross_);
                alb = mix(alb, vec3<f32>(0.060, 0.090, 0.022) * (0.6 + 0.8 * vnoise(xz * 23.0)), green * 0.85);
            } else {
                let hoof = town_dice(vec2<i32>(floor(vec2<f32>(w.along, w.lat) / 0.34)), 5u);
                let at = (fract(vec2<f32>(w.along, w.lat) / 0.34) - 0.3 - 0.4 * hoof.xy) * 0.34;
                let dent = (1.0 - smoothstep(0.045, 0.075, length(at * vec2<f32>(0.8, 1.0)))) * step(0.45, hoof.z) * (1.0 - smoothstep(0.4, 0.9, abs(w.lat))) * town_fine(0.12, fp);
                alb *= 1.0 - 0.33 * dent;
                nxy += at * dent * 7.0;
            }
            // pebbles: many in gravel, a few in earth
            let cell = xz / select(0.11, 0.075, cls == 1u);
            let h = town_dice(vec2<i32>(floor(cell)), 41u);
            let at = fract(cell) - 0.25 - 0.5 * h.xy;
            let fine = town_fine(0.08, fp);
            let big = 0.08 + 0.20 * h.x * h.x;
            let pebble = (1.0 - smoothstep(big, big + 0.09, length(at))) * step(select(0.84, 0.45, cls == 1u), h.z) * fine;
            alb = mix(alb, (vec3<f32>(0.10, 0.095, 0.085) + vec3<f32>(0.21, 0.19, 0.155) * h.w) * (0.6 + 0.4 * grit), pebble * 0.85);
            nxy += at * pebble * 2.6;
            // ---- puddles stand where the way is low, most of all in the ruts
            let low = vnoise(turned * 0.55 + vec2<f32>(40.0, 9.0)) * 0.6 + vnoise(turned.yx * 1.6) * 0.25 + vnoise(xz * 5.0) * 0.06 + 0.24 * exp2(-ru * ru * 9.0) * (1.0 - cross_);
            let full = select(0.80, 0.87, cls == 1u);
            water = smoothstep(full, full + 0.035, low + lie) * k * holds;
            o.tread = max(rut, (1.0 - smoothstep(0.3, 1.0, abs(w.lat))) * 0.5) * k;
        } else {
            let footway = select(0.0, step(w.half - 0.85, u), cls == 3u) * (1.0 - cross_);
            let kerb_at = w.half - select(0.14, 0.92, cls == 3u);
            let kerb = step(kerb_at, u) * step(u, kerb_at + 0.17) * (1.0 - cross_);
            var s: vec4<f32>;
            if (kerb > 0.0) {
                s = town_stones(vec2<f32>(w.along, u - kerb_at), vec2<f32>(0.95, 0.17), 0.25, fp);
                alb = vec3<f32>(0.270, 0.255, 0.230) * s.w;
                rough = 0.75;
            } else if (footway > 0.0) {
                s = town_stones(vec2<f32>(w.along, u - kerb_at - 0.17), vec2<f32>(0.70, 0.50), 0.12, fp);
                s = vec4<f32>(s.x, s.yz * 0.35, s.w);
                alb = vec3<f32>(0.205, 0.183, 0.155) * mix(1.0, s.w, 0.75) * (0.85 + 0.3 * n2);
                rough = 0.82;
            } else if (cls == 3u) {
                // rows of squared setts across the carriageway
                s = town_stones(vec2<f32>(w.lat, w.along), vec2<f32>(0.21, 0.135), 0.35, fp);
                alb = mix(vec3<f32>(0.135, 0.135, 0.140), vec3<f32>(0.215, 0.190, 0.165), smoothstep(0.3, 0.7, n1)) * s.w;
                rough = 0.68;
            } else {
                // round cobbles from the river
                s = town_stones(vec2<f32>(w.lat, w.along) + (vec2<f32>(n2, vnoise(xz * 3.1)) - 0.5) * 0.07, vec2<f32>(0.175, 0.155), 1.0, fp);
                alb = mix(vec3<f32>(0.160, 0.155, 0.145), vec3<f32>(0.290, 0.245, 0.185), smoothstep(0.3, 0.7, vnoise(xz * 2.2))) * s.w;
                rough = 0.72;
            }
            // feet and wheels polish the tops and leave them lighter; earth fills the gaps
            let worn = exp2(-(u - 0.75) * (u - 0.75) * 9.0) * (1.0 - footway);
            alb *= 1.0 + 0.20 * worn;
            rough -= 0.12 * worn;
            let gap = mix(vec3<f32>(0.055, 0.043, 0.028), vec3<f32>(0.050, 0.066, 0.022), smoothstep(0.62, 0.8, n1) * step(1.0, u) * (1.0 - worn)) * grit;
            alb = mix(gap, alb, s.x);
            nxy += (w.dir * select(s.y, s.z, footway + kerb < 0.5) + across * side * select(s.z, s.y, footway + kerb < 0.5)) * s.x;
            // the gutter beside the kerb: darker, with what the rain brought
            let in_gutter = u - kerb_at + 0.13;
            let gutter = exp2(-in_gutter * in_gutter * 90.0) * (1.0 - cross_);
            alb *= 1.0 - 0.45 * gutter;
            slope += gutter * (u - kerb_at + 0.13) * 5.0;
            // the kerb stands proud: a shadow at its foot
            alb *= 1.0 - 0.35 * step(kerb_at - 0.035, u) * step(u, kerb_at) * (1.0 - cross_);
            let low = vnoise(vec2<f32>(w.along * 0.31 + 90.0, side * 9.0));
            water = smoothstep(0.70, 0.76, low + lie) * smoothstep(0.35, 0.7, gutter) * (1.0 - s.x * 0.4) * k * holds;
            o.tread = max(worn * 0.8, gutter * 0.3) * k;
            // where money is short stones are missing and the holes are full of earth
            let lost = want * smoothstep(0.66, 0.70, vnoise(turned * 1.9 + vec2<f32>(5.0, 71.0)) * 0.6 + vnoise(xz * 6.3) * 0.4) * (1.0 - footway) * town_fine(0.3, fp);
            alb = mix(alb, vec3<f32>(0.095, 0.068, 0.042) * grit, lost);
            nxy *= 1.0 - lost;
        }
        nxy -= across * side * slope;
        rough = mix(rough, 0.06, water);
        alb = mix(alb, alb * 0.5, water);
        nxy *= 1.0 - water;
        // ---- the ditch beside an unpaved way
        if (!stone && e > -0.05 && e < 0.7) {
            let t = (e - 0.33) / 0.33;
            let dk = (1.0 - smoothstep(0.55, 1.0, abs(t))) * (1.0 - cross_);
            let dalb = mix(vec3<f32>(0.060, 0.042, 0.025), vec3<f32>(0.050, 0.068, 0.018), smoothstep(0.45, 0.7, vnoise(xz * 1.9))) * grit;
            alb = mix(alb, dalb, dk * (1.0 - k));
            alb *= 1.0 - 0.3 * dk * k;
            nxy -= across * side * (clamp(t, -1.0, 1.0) * 0.45 * dk);
            k = max(k, dk * 0.92);
        }
    }
    // ---- worn ways to the doors
    let trod = (1.0 - smoothstep(-0.25, 0.30, w.trod + (n2 - 0.5) * 0.45)) * (1.0 - k);
    o.tread = max(o.tread, trod);
    if (trod > 0.0) {
        var t = mix(vec3<f32>(0.200, 0.140, 0.082), vec3<f32>(0.300, 0.225, 0.135), n1) * grit;
        if (stone) {
            let s = town_stones(xz, vec2<f32>(0.46, 0.38), 0.5, fp);
            t = mix(t, vec3<f32>(0.265, 0.245, 0.210) * s.w, s.x * step(0.35, n2 + 0.3 * n1));
        }
        alb = mix(alb, t, trod / max(k + trod, 1.0e-4));
        k += trod * 0.95;
    }
    // ---- tufts and stones where the way ends and the grass begins
    if (w.e > -0.55 && w.e < 0.75 && town_fine(0.16, fp) > 0.0) {
        let cell = xz / 0.23;
        let h = town_dice(vec2<i32>(floor(cell)), 77u);
        let at = fract(cell) - 0.35 - 0.3 * h.xy;
        let fine = town_fine(0.16, fp);
        let edge = 1.0 - smoothstep(0.05, select(0.50, 0.14, stone), abs(e - select(0.08, 0.03, stone)));
        if (h.z < edge * select(0.75, 0.35, stone)) {
            // a tuft: ragged blades from one root
            let r = length(at) * (1.0 + 0.55 * sin(atan2(at.y, at.x) * (5.0 + floor(h.w * 4.0)) + h.x * 6.0));
            let tuft = (1.0 - smoothstep(0.24, 0.36, r)) * fine * step(w.trod, 0.1 + w.trod * step(0.25, w.trod));
            let green = mix(vec3<f32>(0.045, 0.080, 0.016), vec3<f32>(0.150, 0.150, 0.045), h.w * h.w) * (0.75 + 1.3 * length(at));
            alb = mix(alb, green, tuft / max(k + tuft * (1.0 - k), 1.0e-4));
            nxy = mix(nxy, at * 2.4, tuft);
            k += tuft * (1.0 - k);
            water *= 1.0 - tuft;
        } else if (h.w < edge * 0.30) {
            let s = (1.0 - smoothstep(0.20, 0.30, length(at * vec2<f32>(1.0, 1.4)))) * fine;
            alb = mix(alb, (vec3<f32>(0.20, 0.18, 0.15) + 0.16 * h.x) * grit, s / max(k + s * (1.0 - k), 1.0e-4));
            nxy = mix(nxy, at * 2.8, s);
            k += s * (1.0 - k);
        }
    }
    // ---- coal dust lies over everything by a mine
    if (w.coal > 0.0) {
        let dust = w.coal * smoothstep(0.15, 0.75, n1 * 0.6 + n2 * 0.4 + 0.25 * w.coal);
        let lump = step(0.88, vnoise(xz * 17.0)) * town_fine(0.07, fp);
        let black = vec3<f32>(0.016, 0.015, 0.015) * (0.7 + 0.6 * grain) + 0.02 * lump;
        alb = mix(alb, black, clamp(dust / max(k + dust * (1.0 - k), 1.0e-4), 0.0, 0.88));
        rough = mix(rough, 0.55, dust * lump);
        k += dust * (1.0 - k) * 0.9;
    }
    // ---- straw before the barn
    if (w.straw > 0.0) {
        var straw = 0.0;
        var tone = 0.0;
        for (var i = 0; i < 3; i++) {
            let cell = xz / 0.19 + f32(i) * vec2<f32>(0.37, 0.61);
            let h = town_dice(vec2<i32>(floor(cell)), 91u + u32(i));
            let at = fract(cell) - 0.5;
            let a = h.x * 3.14159;
            let v = vec2<f32>(dot(at, vec2<f32>(cos(a), sin(a))), dot(at, vec2<f32>(-sin(a), cos(a))));
            let s = (1.0 - smoothstep(0.05, 0.11, abs(v.y))) * (1.0 - smoothstep(0.36, 0.48, abs(v.x))) * step(h.y, w.straw * 1.2);
            if (s > straw) { straw = s; tone = h.z; }
        }
        straw = mix(w.straw * 0.6, straw, town_fine(0.06, fp));
        // trodden into the mud, a mat of it
        alb = mix(alb, vec3<f32>(0.23, 0.165, 0.060) * grit, smoothstep(0.25, 0.9, w.straw) * 0.6 / max(k + w.straw * (1.0 - k), 1.0e-4) * w.straw);
        k += smoothstep(0.25, 0.9, w.straw) * 0.6 * (1.0 - k);
        alb = mix(alb, mix(vec3<f32>(0.36, 0.25, 0.075), vec3<f32>(0.66, 0.53, 0.22), tone), straw / max(k + straw * (1.0 - k), 1.0e-4));
        k += straw * (1.0 - k);
    }
    o.k = clamp(k, 0.0, 1.0) * far;
    o.alb = alb;
    o.nxy = nxy;
    o.rough = rough;
    o.water = water * far;
    return o;
}

// lp: the place, counted from g.org. wp is the same place in the world, to look things up that are not finer than some centimetres
fn shade_ground(lp: vec3<f32>, d: vec3<f32>, dist: f32, sv: f32, hs: f32) -> vec3<f32> {
    let wp = abs_l(lp);
    // the height of the land is looked up at a place near by that a world coordinate can hold exactly; what is missing to lp is added
    // along the slope, or far out the land would climb in steps
    let wqi = floor(lp.xz * 128.0) * (1.0 / 128.0);
    let wq = g.org.xy + wqi;
    lw_ln = lw_lines(wp.xz);
    land_px = dist * 0.0011;
    var st = site_at(wq, spom_seed);         // from the land cache where it reaches: sets water_y and above_w as terrain_h does
    var h0 = st.h;
//<all
    if (!st.ok) {
        if (bake_h0 > -1.0e8) { h0 = bake_h0; bake_h0 = -1.0e9; } else { h0 = terrain_h(wq); }
    }
//>
    flood();
//<all
    if (water_y < 0.01 && h0 < 2.0) { water_y += sea_level(wp.xz, h0); }
//>
    let sun = g.sun.xyz;
    var cl = 0.0;
    if (hs > 0.001 && sun.y > -0.01) {
        cl = cached_cl;
//<all
        if (cl < 0.0) { cl = cloud_shadow(wp); }
//>
    }
    ground_in_sun = hs > 0.001 && cl > 0.001 && sun.y > -0.01;
//<all
    let foot = dist * 0.0011;   // metres covered by one pixel
    let wl = water_y;
    if (h0 < wl) {
        // ---------------- water
        if (st.ok && wl > 1.0) { h0 = terrain_h(wp.xz); water_y = wl; }      // the course of a river is not in the cache
        let depth = wl - h0;
        spom_hit = lp;             // the surface itself is what is seen: terrain.wgsl takes its depth from here
        // Underwater camera looking up at a wave underside: let underwater.wgsl render Snell's Window, TIR & meniscus cleanly
        if (g.cam_pos.y < wl + 0.45 && d.y > -0.015 && wp.y >= g.cam_pos.y - 0.05) {
            return select(vec3<f32>(0.02, 0.09, 0.14), vec3<f32>(0.015, 0.06, 0.05), wl > 1.0);
        }
        let tm = g.cam_pos.w;
        let sea = wl < 1.0;                                       // lakes lie above 8 m, rivers above the sea too
        let wh = pv(P_WAVES);
        // what a pixel covers on the water
        let fpw = dist * (2.0 * g.cam_up.w / g.cam_fwd.w);
        let ah = normalize(d.xz + vec2<f32>(1.0e-5, 0.0));
        let gxw = ah * (fpw / max(abs(d.y), 0.04));
        let gyw = vec2<f32>(-ah.y, ah.x) * max(fpw, length(gxw) * 0.125);
        // the simulated waves (ocean.wgsl). They die in the shallows; a lake has no room for swell, only for what the wind raises on it
        let calm = smoothstep(0.05, 3.0, depth);
        var bands = vec3<f32>(wh * calm) * sea_gust(wp.xz);
        if (!sea) { bands *= vec3<f32>(0.0, 0.30, 0.55); }
        let rivr = riv_q.w != 0.0 || riv_q.z != 0.0;
        if (rivr) { bands *= vec3<f32>(0.0, 0.0, 0.5); }
        if (sea) { let hand = sea_hand(wp.xz, depth); bands *= vec3<f32>(hand, hand, 1.0); }
        // the mesh has been moved sideways by the waves: back to the point of still water this pixel shows (ocean only)
        var still_xz = lp.xz;
        if (sea) { still_xz -= sea_shift(lp.xz, bands, max(0.03, dist * (1.0 / 220.0))).xz; }
        var bandr = bands;
        var sw = Shore(0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        var foam_xz = still_xz;        // ripples and foam lie on the water and go where it goes
        if (sea) {
            // short ripples run on where the swell has died
            bandr.z = max(bandr.z, wh * 0.5 * smoothstep(0.01, 0.6, depth));
            sw = shore_at(wp.xz);
            if (sw.k > 0.0) { foam_xz -= shore_flow(wp.xz).zw * sw.k; }
        }
        let sf = sea_surf(foam_xz, gxw, gyw, bandr);
        var s = sf.xy;
        var white = 0.0;
        // surf on the beach: the breaking wave's own slope, and its foam
        var fz = sf.z;
        if (sea && h0 > -10.0 && sw.k < 1.0) {
            // the slope of a wave counts where a pixel can show it; its foam is a line along the shore that is seen from far away
            let ks = (1.0 - sw.k) * (1.0 - smoothstep(0.35, 0.7, fpw));
            if (ks > 0.0) {
                let bk = sea_surf_break(wp.xz, -h0) * min(wh, 1.5);
                let be = 0.4;
                s -= vec2<f32>(th(wp.xz + vec2<f32>(be, 0.0)) - h0, th(wp.xz + vec2<f32>(0.0, be)) - h0) * (bk.z / be * ks);
                fz = max(fz, min(bk.y, 1.0) * (1.0 - sw.k));
            } else if (h0 > -1.8) { fz = max(fz, min(surf_h(wp.xz, -h0).y * min(wh, 1.5), 1.0)); }
        }
        var surf_s = vec2<f32>(0.0);       // the slope of the surf's own water
        if (sw.k > 0.0) {
            surf_s = clamp(shore_grad(wp.xz), vec2<f32>(-1.2), vec2<f32>(1.2)) * sw.k;
            s += surf_s;
            // water full of air stands in lumps, with light and shade of their own
            if (sw.air > 0.03 && fpw < 0.15) {
                let lq = foam_xz + vec2<f32>(tm * 0.35, -tm * 0.20);
                let l0 = vl(lq, 2.9, fpw);
                s += vec2<f32>(vl(lq + vec2<f32>(0.09, 0.0), 2.9, fpw) - l0, vl(lq + vec2<f32>(0.0, 0.09), 2.9, fpw) - l0) * (1.3 * sw.air * sw.k);
            }
            fz = max(fz * (1.0 - sw.k * (1.0 - calm)), sw.foam * sw.k);
        }
        let f2 = clamp(1.0 - foot * 0.2, 0.0, 1.0);
        let f3 = clamp(1.0 - foot * (1.0 / 1.4), 0.0, 1.0);
        // a river carries its ripples along: two copies of the pattern take turns, each drawn out along the stream, so it never tears
        if (rivr && (f2 > 0.0 || foot < 0.55)) {
            let along = riv_q.zw;
            let fall = riv_fall;
            let speed = clamp(fall * 90.0, -1.0, 1.0) * (0.5 + 9.0 * sqrt(min(abs(fall), 0.1)));
            let q = vec2<f32>(dot(lp.xz, along), dot(lp.xz, vec2<f32>(-along.y, along.x)));
            let fast = smoothstep(0.010, 0.055, abs(fall));
            var rs = vec2<f32>(0.0);
            for (var i = 0; i < 2; i++) {
                let ph = fract(tm * 0.35 + 0.5 * f32(i));
                let wt = 1.0 - abs(2.0 * ph - 1.0);
                let u = vec2<f32>(q.x - speed * (ph - 0.5) * (1.0 / 0.35), q.y) + f32(i) * vec2<f32>(37.0, 11.0);
                if (f2 > 0.0) { rs += ripple(u * vec2<f32>(0.5, 1.0), 0.9, vec2<f32>(0.0)) * (wt * 0.034 * f2); }
                if (f3 > 0.0) { rs += ripple(u * vec2<f32>(0.6, 1.0), 3.1, vec2<f32>(5.0, 2.0)) * (wt * 0.026 * f3); }
                // foam: streaks, broken up into clumps and then into bubbles
                let streak = vn(u * vec2<f32>(0.35, 1.5) + vec2<f32>(7.0, 70.0), 1.0, foot) * 0.55 + vn(u * vec2<f32>(1.3, 3.1) + vec2<f32>(90.0, 7.0), 1.0, foot) * 0.45;
                let fine = vn(u * vec2<f32>(5.0, 8.0) + vec2<f32>(3.0, 50.0), 1.0, foot) * 0.5 + vn(u.yx * vec2<f32>(17.0, 14.0), 1.0, foot) * 0.3 + vn(u * vec2<f32>(41.0, 47.0), 1.0, foot) * 0.2;
                white += wt * smoothstep(0.54, 0.98, streak + (fine - 0.5) * 0.8) * (0.4 + 0.9 * fine);
            }
            let k = 0.35 + 1.4 * fast;
            s += (along * rs.x + vec2<f32>(-along.y, along.x) * rs.y) * k;
            white *= fast;
        }
        let n = normalize(vec3<f32>(-s.x, 1.0, -s.y));
        // the waves a pixel hides spread its mirror image: ripples under the simulation's 4 cm always do
        let rough = clamp(sqrt(sf.w + 0.0009 * wh) * 1.9, 0.0, 1.0);
        let r0 = reflect(d, n);
        let r = normalize(vec3<f32>(r0.x, abs(r0.y) + 0.02 + 0.10 * rough, r0.z));
        let cosv = max(dot(-d, n), 0.0);
        let omc = max(1.0 - cosv, 0.0);
        let omc2 = omc * omc;
        let fres = min(0.02 + 0.98 * (omc2 * omc2 * omc), 1.0 - 0.45 * rough);
        var refl = vec3<f32>(0.0);
        var mir = vec4<f32>(0.0);
        // Adaptive 0.5x..4x hardware Vulkan RT reflections (trees, characters, terrain, 3D volumetric clouds)
        let rtr = rt_refl_fetch(frag_px);
        if (rtr.a > 0.1) {
            // (the rays do not know how the surf is tilted: on the face of a wave the sky answers)
            let rmix = max(smoothstep(0.30, 0.85, rough) * 0.35, smoothstep(0.08, 0.35, length(surf_s)));
            if (rmix > 0.002) {
                refl = mix(rtr.rgb, sky_reflect(r), rmix);
            } else {
                refl = rtr.rgb;
            }
            mir.a = 0.0;
        } else {
            // Fallback for non-RT GPUs or uninitialized edge pixels
            refl = sky_reflect(r);
            let rm0 = reflect(d, normalize(vec3<f32>(-s.x * 0.25, 1.0, -s.y * 0.25)));
            let rm = normalize(vec3<f32>(rm0.x, abs(rm0.y) + 0.02 + 0.10 * rough, rm0.z));
            mir = land_mirror(wp, rm, dist);
            refl = mix(refl, mir.rgb, mir.a * (1.0 - 0.75 * smoothstep(0.08, 0.45, rough)));
        }
        // the sun's glitter path: a tight mirror image up close, a broad sheen where the waves are sub-pixel
        var glint = vec3<f32>(0.0);
        if (sun.y >= 0.0 && hs > 0.001 && cl > 0.001 && mir.a < 0.999) {
            let shin = mix(900.0, 24.0, sqrt(rough));
            let sd = max(dot(normalize(r0 + vec3<f32>(0.0, 0.02, 0.0)), sun), 0.0);
            if (sd > 0.0) {
                let e_sun0 = SUN_E * pv(P_SUN_POWER) * sun_trans(0.0);
                let e_sun = mix(e_sun0, vec3<f32>(luma(e_sun0)), 0.5);       // glitter reads as white: the eye sees it far over its limit
                let glint_p = pow(sd, shin);
                glint = min(e_sun * (glint_p * (shin + 2.0) * (1.0 / (2.0 * PI))) * 0.55, vec3<f32>(60.0 / max(fres, 0.02))) * (fres * hs * cl * (1.0 - mir.a));
            }
        }
        // what is under the surface: sunlit sand through shallow water, scattered blue-green in the deep
        let k = select(vec3<f32>(0.42, 0.085, 0.050), vec3<f32>(0.36, 0.25, 0.29), !sea) * (1.0 / pv(P_WATER_CLARITY));
        let tr = exp2(-k * ((depth * 2.2 + select(min(0.3, depth), 0.0, !sea)) * 1.44269504));
        let light = sun_col() * (max(sun.y, 0.0) * hs * cl) + g.amb_sky.rgb;
        // lakes and rivers: the washed stones of the bank go on under water, where the bent ray meets them
        var sand = vec3<f32>(0.40, 0.35, 0.24);
        if (!sea && max(tr.x, max(tr.y, tr.z)) >= 0.002) {
            let dr = refract(d, n, 0.75);
            let bx = lp.xz + dr.xz / max(-dr.y, 0.3) * min(depth, 6.0);
            if (dist < 60.0) {
                sand = mix(mat_fetch_alb(M_PEBBLE, bx, vec2<f32>(-ah.y, ah.x) * fpw, ah * (fpw / max(-d.y, 0.06)), mat_tile(M_PEBBLE)), mat_mean(M_PEBBLE), smoothstep(12.0, 60.0, dist)) * 0.55;
            } else {
                sand = mat_mean(M_PEBBLE) * 0.55;
            }
            // weed and silt gather where it is deep and slow
            sand = mix(sand, vec3<f32>(0.045, 0.050, 0.022), smoothstep(0.4, 2.2, depth) * 0.6 * smoothstep(0.35, 0.65, vl(bx, 0.16, fpw)));
        }
        let deep = select(vec3<f32>(0.005, 0.030, 0.052), vec3<f32>(0.010, 0.017, 0.015), !sea);
        // the sea bed through clear water: sand, with the net of light the waves above focus on it
        var lit = light;               // what falls on the bed
        var net = vec3<f32>(1.0);
        if (sea && depth < 9.0 && dist < 400.0) {
            let dr = refract(d, n, 0.75);
            let bx = lp.xz + dr.xz / max(-dr.y, 0.3) * min(depth, 6.0);
            if (dist < 60.0) {
                sand = mix(mat_fetch_alb(M_BEACH, bx, gyw, gxw, mat_tile(M_BEACH)), mat_mean(M_BEACH), smoothstep(12.0, 60.0, dist)) * (0.9 * 0.68);
            } else {
                sand = mat_mean(M_BEACH) * (0.9 * 0.68);
            }
            if (sun.y > 0.0 && hs > 0.001 && cl > 0.001) {
                let cq = bx + sun.xz / max(sun.y, 0.25) * depth * 0.75;
                net = caustic(cq, depth, max(length(gxw) * 0.35, fpw));
                let by = vec3<f32>(bx.x, h0, bx.y);
                lit = sun_col() * (sun.y * hs * cl * shore_sun(rel_l(by))) * net + g.amb_sky.rgb;
            } else {
                lit = g.amb_sky.rgb;
            }
        }
        var body = sand * tr * lit + deep * (vec3<f32>(1.0) - tr) * light;
        // the stones that stand in the water, where the bent ray meets them
        if (sw.k > 0.0 && frag_px.x >= 0.0) {
            let dr = refract(d, normalize(vec3<f32>(-s.x * 0.6, 1.0, -s.y * 0.6)), 0.75);
            let along = 0.1 / max(dot(d, g.cam_fwd.xyz), 0.05);
            let way = depth / max(-dr.y, 0.2);                  // under water to the bed
            var go = min(way, 2.0);
            let u0 = shore_under(frag_px);
            if (u0.w > 0.0) { go = clamp(along / u0.w - dist, 0.0, go); }
            let c = to_clip(rel_l(lp) + dr * go);
            let u1 = shore_under((c.xy / c.w * vec2<f32>(0.5, -0.5) + 0.5) * vec2<f32>(textureDimensions(under_d)));
            if (u1.w > 0.0) {
                let far = along / u1.w - dist;
                if (far > 0.0 && far < way * 1.15 + 0.15) {
                    let ts = exp2(-k * ((far * 1.1 + max(-dr.y, 0.2) * far) * 1.44269504));
                    body = u1.rgb * mix(vec3<f32>(1.0), net, 0.6) * ts + deep * (vec3<f32>(1.0) - ts) * light;
                }
            }
        }
        // where a wave has broken the water is full of air and sand
        let milk = sw.k * smoothstep(0.05, 0.70, max(sw.air, sw.foam * 0.45)) * smoothstep(0.03, 0.45, depth);
        body = mix(body, vec3<f32>(0.34, 0.45, 0.42) * light * 0.75, milk * 0.7);
        var col = mix(body, refl, fres) + glint;
        // sunlight that enters the back of a wave leaves through its face: the green glow of a crest seen against the sun
        if (sea && hs > 0.001 && cl > 0.001 && sun.y > -0.01) {
            let lift = wp.y - wl + max(wl, 0.0) * sw.k;
            let td = max(dot(d.xz, normalize(sun.xz + vec2<f32>(1.0e-4, 0.0))), 0.0);
            let thru = (td * td * td) * smoothstep(0.02, 0.50, dot(sf.xy + surf_s, ah)) * smoothstep(-0.2, 0.9, lift);
            col += vec3<f32>(0.014, 0.070, 0.066) * sun_col() * (thru * hs * cl * (1.0 - fres) * max(calm * 0.9, sw.k * smoothstep(0.15, 0.55, wl) * (1.0 - sw.air)));
        }
        // a wave that stands up before it breaks is thin at its crest: daylight comes through it from every side, green
        if (sw.k > 0.0 && wl > 0.12) {
            let thin = sw.k * smoothstep(0.12, 0.75, wl) * smoothstep(0.10, 0.60, dot(surf_s, ah)) * (1.0 - sw.air);
            col += vec3<f32>(0.018, 0.085, 0.074) * light * (thin * (1.0 - fres));
        }
        // foam where the waves broke, torn into streaks and bubbles
        var froth = 1.0;
        let thick = sw.k * sw.air;
        if (fz > 0.01 || thick > 0.01) {
            // fresh foam is a closed sheet; as it thins it opens into a web of bubbles, the ridges between cells of two sizes
            let n1 = vl(foam_xz + vec2<f32>(tm * 0.04, 0.0), 1.6, fpw);
            let n2 = vl(foam_xz + vec2<f32>(5.0, 9.0), 5.3, fpw);
            let n3 = vl(foam_xz + vec2<f32>(1.0, tm * 0.03), 17.0, fpw);
            let n4 = vl(foam_xz + vec2<f32>(3.0, 3.0), 53.0, fpw);
            let pat = n1 * 0.35 + (1.0 - abs(2.0 * n2 - 1.0)) * 0.30 + (1.0 - abs(2.0 * n3 - 1.0)) * 0.20 + n4 * 0.15 + 0.15;
            let edge = 1.0 - fz * mix(1.15, 0.94, sw.k);
            white = max(white, smoothstep(edge, edge + 0.22, pat) * (0.65 + 0.35 * n4));
            // where the wave is breaking right now it is a closed white
            white = max(white, smoothstep(0.20, 0.62, thick + (pat - 0.65) * 0.55) * (0.80 + 0.25 * n4));
            froth = mix(1.0, 0.62 + 0.34 * n3 + 0.20 * n2 + 0.14 * n4, sw.k);
        }
        // a thin broken line of foam where the water meets the sand
        var fo = 0.0;
        if (dist < 500.0 && sw.k < 1.0 && depth < select(0.35, 0.9, sea)) {
            let lace = vl(lp.xz + vec2<f32>(tm * 0.2, 0.0), 0.9, fpw) * 0.40 + vl(lp.xz - vec2<f32>(0.0, tm * 0.3), 4.3, fpw) * 0.32 + vl(lp.xz + vec2<f32>(tm * 0.11, 5.0), 17.0, fpw) * 0.28;
            fo = max(smoothstep(0.35, 0.0, depth) * smoothstep(0.35, 0.75, lace), f32(sea) * smoothstep(0.9, 0.1, depth) * smoothstep(0.52, 0.80, lace + 0.25 * sin(depth * 9.0 - tm * 1.6))) * (1.0 - smoothstep(60.0, 500.0, dist)) * (1.0 - sw.k);
        }
        var fl = light;
        if (sw.k > 0.0) {
            var fsun = 0.0;
            if (sun.y > -0.01 && hs > 0.001 && cl > 0.001) {
                fsun = mix(max(sun.y, 0.0), max(dot(n, sun), 0.0), 0.7) * hs * cl * shore_sun(rel_l(lp) + vec3<f32>(0.0, 0.05, 0.0));
            }
            fl = sun_col() * fsun + g.amb_sky.rgb * (0.75 + 0.25 * n.y);
        }
        col = mix(col, vec3<f32>(0.85) * fl * froth, max(fo * select(0.7, 0.15, !sea), min(white, 1.0) * mix(0.8, 0.94, thick)));
        return col;
    }
//>
    // ---------------- land
    // Defer terrain HW RT sun-disc shadow rays lazily until sward_haze or lit land (after ndl & self_sun)
    var sv_use = sv;
    let e = clamp(dist * 0.0012, 3.0, 220.0);
    let hx = th(wq + vec2<f32>(e, 0.0));
    let hz = th(wq + vec2<f32>(0.0, e));
    var grad = vec2<f32>(hx - h0, hz - h0) * (1.0 / e);
    // close by, the hummocks and hollows of gentle land are smaller than that (a cliff's ledges are not asked for: every one of them would
    // be marched as rock)
    let kn = select(0.0, (1.0 - smoothstep(0.35, 0.60, length(grad))) * (1.0 - smoothstep(170.0, 250.0, dist)), st.ok);
    if (kn > 0.0) {
        let e2 = clamp(dist * 0.012, 0.35, 3.0);
        grad = mix(grad, vec2<f32>(th(wq + vec2<f32>(e2, 0.0)) - h0, th(wq + vec2<f32>(0.0, e2)) - h0) * (1.0 / e2), kn);
    }
    let ng = normalize(vec3<f32>(-grad.x, 1.0, -grad.y));
    var slope_t = length(grad);
    var slope = 1.0 - ng.y;
//<all
    if (dist < ROCK_FAR && dot(geo_n, geo_n) > 0.5) {
        // the triangles wrap every stone: the face a rock scan is laid on is the land's own, over no more than 0.8 m
        let e1 = 0.8;
        if (e <= e1) { geo_n = ng; }
        else if (max(slope, 1.0 - geo_n.y) > 0.08) { geo_n = normalize(vec3<f32>(h0 - th(wq + vec2<f32>(e1, 0.0)), e1, h0 - th(wq + vec2<f32>(0.0, e1)))); }
        else { geo_n = ng; }
        // at the foot and the rim of a ledge the slope over 3 m says flat: there the steepness of the drawn face counts
        let gs = 1.0 - geo_n.y;
        let kf = smoothstep(0.12, 0.24, gs) * (1.0 - smoothstep(ROCK_FAR * 0.5, ROCK_FAR * 0.95, dist));
        slope = mix(slope, max(slope, gs), kf);
        slope_t = mix(slope_t, max(slope_t, length(geo_n.xz) / max(geo_n.y, 0.05)), kf);
    }
//>
    h0 += dot(grad, lp.xz - wqi);
    // pixel footprint on the ground (metres), for filtering that does not depend on how the point was found
    let fpx = dist * (2.0 * g.cam_up.w / g.cam_fwd.w);
//<all
    if (!st.ok) { st = site_fields(wp.xz, h0, fpx); }
//>
    let cm = vec2<f32>(st.cmx, st.cmy);
    let dens0 = st.dens0;
    let dens = dens0 * (1.0 - smoothstep(0.30, 0.55, slope_t));
    let canopy = smoothstep(0.28, 0.72, dens);
    let ptch = st.ptch;
    let pat2 = st.pat2;
    let big = st.big;
    let bio = bio_of(st, h0, slope_t);
    let arid = bio.arid;
    let semi = bio.semi;
    let red = bio.red;
    let alp = bio.alp;
    let shore = bio.shore;
    let dry = bio.dry;
    let sl0 = lw_ln.y;
    var sn = smoothstep(sl0 - 90.0, sl0 + 90.0, h0 + (big - 0.5) * 260.0 + (ptch - 0.5) * 60.0) * (1.0 - smoothstep(0.30, 0.62, slope));
//+    sn = 0.0;
    // ---- the grass that is not drawn as blades stands over the ground as a haze (sward.wgsl)
    var haze = Haze(vec3<f32>(0.0), 1.0, 1.0, 1.0);
    var has_gi2 = false;
    var gi2_c = Amb(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    if (!baking && above_w > 0.5 && pv(P_GRASS_DENSITY) > 0.001) {
        let gcx = st.cover * (1.0 - smoothstep(0.10, 0.30, slope_t));
        if (gcx > 0.01) {
            let bare = 1.0 - smoothstep(sl0 - 90.0, sl0 + 30.0, h0);       // lying snow buries it
            if (bare > 0.005) {
                let gi2 = gi_at(vec3<f32>(wp.x, h0, wp.z), 0.4, vec3<f32>(0.0, 1.0, 0.0));
                gi2_c = gi2;
                has_gi2 = true;
                var lit = 0.0;
                if (hs > 0.001 && cl > 0.001 && sun.y > -0.01) {
                    if (sv_use < 0.0) { sv_use = sun_vis(wp + vec3<f32>(0.0, 0.25, 0.0), frag_px); }
                    let sv_h = mix(shadow_k(sv_use), 0.55, canopy * (1.0 - gi2.w)) * hs * cl;
                    if (sv_h > 0.001) { lit = sv_h * shadow_k(near_sun(rel_l(lp) + vec3<f32>(0.0, 0.2, 0.0))); }
                }
                haze = sward_haze(lp, d, ng, dist, fpx, gcx, st.tall, st.sward, lit, amb_of(gi2, vec3<f32>(0.0, 1.0, 0.0)), spom_seed);
                haze.col *= bare;
                haze.t = mix(1.0, haze.t, bare);
                // nothing of the ground shows: its materials need not be worked out
                if (haze.t < 0.02 && !(dist > 3000.0 && dens > 0.0)) {
                    spom_hit = lp + d * clamp((wp.y - h0) / max(dot(grad, d.xz) - d.y, 0.04), 0.0, 4.0);
                    return haze.col / (1.0 - haze.t);
                }
            }
        }
    }
//<all
    if (!st.mixed) {
        let mq = site_mix(st, wp.xz, h0, slope, slope_t, fpx, dist);
        st.id = mq.id;
        st.w = mq.w;
    }
//>
    var wn = st.w;
    let id = st.id;
    // each material comes and goes in its own small clumps, so where two meet they break up into each other instead of sharing a smooth line
    let clump = 1.0 - smoothstep(45.0, 90.0, dist);
    if (clump > 0.0 && max(wn.x, max(wn.y, wn.z)) < 0.995) {
        for (var i = 0; i < 3; i++) {
            if (wn[i] <= 0.0) { continue; }
            let o = vec2<f32>(f32(id[i]) * 17.3, f32(id[i]) * 5.9);
            let c = vl(lp.xz + o, 0.9, fpx) * 0.55 + vl(lp.xz - o, 3.7, fpx) * 0.45;
            wn[i] *= mix(1.0, 0.15 + 1.7 * smoothstep(0.2, 0.8, c), clump);
        }
        wn *= 1.0 / max(wn.x + wn.y + wn.z, 1.0e-5);
    }
    var rk = smoothstep(0.17, 0.36, slope + (ptch - 0.5) * 0.06);
//+    rk = 0.0;
//<all
    if (baking) {
        baked_mix = Mix(id, wn, 1.0 / vec3<f32>(mat_tile(id.x), mat_tile(id.y), mat_tile(id.z)),
                        vec3<f32>(mat_rel(id.x), mat_rel(id.y), mat_rel(id.z)) * pv(P_TEX_SCALE));
        baked_rock = rk;
        return vec3<f32>(0.0);
    }
//>
    // what people walk on lies over all this, and is flat: no relief is looked for under it
    var way = Way(1.0e3, 1.0e3, 0.0, 0.0, 1.0, vec2<f32>(1.0, 0.0), 0u, 1.0e3, 0.0, 0.0);
    if (dist < TOWN_FAR && above_w > 0.25) { way = way_at(wp.xz); }
    // the grass material is re-coloured: lush where it is wet, straw where it is dry or high
    let ax0 = d.xz / max(length(d.xz), 1.0e-4);
    // where the relief stands up, what one sees of it are the sides that face the eye, however flat the ray comes in over the land
    let gx = ax0 * (fpx / max(abs(dot(d, ng)), mix(0.06, 0.20, clamp(spom_amp, 0.0, 1.0))));
    // the sampler takes 8 taps along the long axis at most: past that ratio the short axis is widened, or the texture
    // would be undersampled along the view and crawl with hatching at grazing angles
    let gy = vec2<f32>(-ax0.y, ax0.x) * max(fpx, length(gx) * 0.125);
    var gxz = lp.xz;
    var bump_sun = 1.0;
    let paved = min(smoothstep(-0.3, 0.5, way.e), min(smoothstep(-0.2, 0.3, way.trod), 1.0 - max(way.coal, way.straw)));
    let amp = spom_amp * smoothstep(0.0, 0.5, above_w) * (1.0 - smoothstep(0.35, 0.5, rk)) * paved;      // steep rock has its own (rock_march)
    var bump_ao = 1.0;
    var root = 0.0;
    // the mesh is a lid: without any relief the ray still has to go on to the terrain under it
    spom_hit = lp + d * clamp((wp.y - h0) / max(dot(grad, d.xz) - d.y, 0.04), 0.0, max(4.0, dist * 0.25));
    gxz = spom_hit.xz;
    spom_over = wp.y - h0;
    var spom_moved = false;
    if (amp > 0.01) {
        spom_over = 0.0;
        spom_moved = true;
        var hit = relief_march(lp, d, h0, grad, dist, fpx, amp, spom_seed);
//+        if (hit.miss) { hit = Hit(lp, 1.0, false, 1.0, 0.0, lp.xz); }       // over the rim of a pebble at the very edge of a tile
        spom_hit = hit.p;
        spom_miss = hit.miss;
        if (spom_miss) { return vec3<f32>(0.0); }
        gxz = hit.tex;
        bump_sun = hit.sun;
        bump_ao = hit.ao;
        root = hit.root;
    }
    var base = vec3<f32>(0.0);
    var nxy = vec2<f32>(0.0);
    var rough = 0.0;
    var ao = 0.0;
    if (rk < 0.985 && sn < 0.985) {
        // crisp, height-led borders only where a pixel is smaller than the stones; beyond that whole tiles of the texture would flip from one
        // material to the other
        let ksoft = max(smoothstep(40.0, 220.0, dist), smoothstep(0.016, 0.06, length(gy)));
        var has_gc = false;
        var grass_c = vec3<f32>(0.0);
        if (ksoft >= 1.0) {
            var bs = 0.0;
            for (var k = 0; k < 3; k++) {
                let wk = wn[k];
                if (wk < 0.004) { continue; }
                var m = mat_fetch(id[k], gxz, gx, gy, mat_tile(id[k]));
                if (id[k] == M_GRASS || id[k] == M_STRAW) {
                    if (!has_gc) { grass_c = grass_colour(wp.xz, cm, dry, fpx); has_gc = true; }
                    m.alb = m.alb * mix(vec3<f32>(1.0), grass_c * (1.0 / mat_mean(id[k])), 0.85);
                    m.rough = max(m.rough, 0.72);
                }
                if (id[k] == M_PATH || id[k] == M_NEEDLE || id[k] == M_HUMUS) { m.alb = mix(vec3<f32>(luma(m.alb)), m.alb, 0.62) * vec3<f32>(0.86, 0.84, 0.82); }
                base += m.alb * wk;
                nxy += m.nxy * wk;
                rough += m.rough * wk;
                ao += m.ao * wk;
                bs += wk;
            }
            let inv_bs = 1.0 / max(bs, 1.0e-5);
            base *= inv_bs;
            nxy *= inv_bs;
            rough *= inv_bs;
            ao *= inv_bs;
        } else {
            var sc = array<f32, 3>(0.0, 0.0, 0.0);
            var sf = array<Surf, 3>();
            var top = 0.0;
            let hk = 0.55 * (1.0 - ksoft);
            let wk_min = select(0.004, 0.075, ksoft == 0.0);
            for (var k = 0; k < 3; k++) {
                let wk = wn[k];
                if (wk < wk_min) { continue; }
                var m = mat_fetch(id[k], gxz, gx, gy, mat_tile(id[k]));
                if (id[k] == M_GRASS || id[k] == M_STRAW) {
                    // the scan's own colours carry the litter and soil between the stems; its mean is moved to the colour of the blades that stand on it
                    if (!has_gc) { grass_c = grass_colour(wp.xz, cm, dry, fpx); has_gc = true; }
                    m.alb = m.alb * mix(vec3<f32>(1.0), grass_c * (1.0 / mat_mean(id[k])), 0.85);
                    m.rough = max(m.rough, 0.72);
                }
                // the litter scans were taken in autumn; under green crowns it is last year's leaves, browner and darker
                if (id[k] == M_PATH || id[k] == M_NEEDLE || id[k] == M_HUMUS) { m.alb = mix(vec3<f32>(luma(m.alb)), m.alb, 0.62) * vec3<f32>(0.86, 0.84, 0.82); }
                sf[k] = m;
                sc[k] = wk + m.h * hk * min(wk * 5.0, 1.0);
                top = max(top, sc[k]);
            }
            var bs = 0.0;
            var ns = 0.0;
            for (var k = 0; k < 3; k++) { if (sc[k] > 0.0) { ns += max(sc[k] - (top - 0.14), 0.0); } }
            let inv_ns = 1.0 / max(ns, 1.0e-5);
            for (var k = 0; k < 3; k++) {
                if (sc[k] <= 0.0) { continue; }
                let bk = mix(max(sc[k] - (top - 0.14), 0.0) * inv_ns, wn[k], ksoft);
                if (bk <= 0.0) { continue; }
                base += sf[k].alb * bk;
                nxy += sf[k].nxy * bk;
                rough += sf[k].rough * bk;
                ao += sf[k].ao * bk;
                bs += bk;
            }
            let inv_bs = 1.0 / max(bs, 1.0e-5);
            base *= inv_bs;
            nxy *= inv_bs;
            rough *= inv_bs;
            ao *= inv_bs;
        }
        // slow drifts of tone so large areas of one material are not flat
        base *= 0.84 + 0.20 * big + 0.12 * pat2;
        // between the reach of the close scans and the far view, aerial scans of real land carry the variation: grass breaking up into soil
        // and stone, darker hollows, paler ridges. Only their departure from their own mean is used, so every biome keeps its colour
//+        base *= st.drift;
//<all
        let stone = max(smoothstep(0.05, 0.45, rk), alp * 0.6);
        if (stone < 1.0) { base *= mix(st.drift, 1.0, stone); }
        if (dist < 4000.0 && stone > 0.0) {
            let k1 = 0.30 + 0.45 * smoothstep(6.0, 50.0, dist);
            let calmk = stone;
            if (dist < 10.0) {
                let v1 = mat_fetch_alb(M_AIR_GRASS, lp.xz, gx, gy, 15.0) * (1.0 / mat_mean(M_AIR_GRASS));
                let v2 = mat_fetch_alb(M_AIR_ROCK, lp.xz, gx, gy, 62.0) * (1.0 / mat_mean(M_AIR_ROCK));
                base *= mix(vec3<f32>(1.0), mix(vec3<f32>(luma(v1)), v1, 0.12), k1 * calmk);
                base *= mix(vec3<f32>(1.0), mix(vec3<f32>(luma(v2)), v2, 0.12), 0.45 * calmk);
            } else {
                let m1 = mat_fetch_an(M_AIR_GRASS, lp.xz, gx, gy, 15.0);
                let m2 = mat_fetch_an(M_AIR_ROCK, lp.xz, gx, gy, 62.0);
                let v1 = m1.alb * (1.0 / mat_mean(M_AIR_GRASS));
                let v2 = m2.alb * (1.0 / mat_mean(M_AIR_ROCK));
                base *= mix(vec3<f32>(1.0), mix(vec3<f32>(luma(v1)), v1, 0.12), k1 * calmk);
                base *= mix(vec3<f32>(1.0), mix(vec3<f32>(luma(v2)), v2, 0.12), 0.45 * calmk);
                nxy += (m1.nxy * 0.35 * smoothstep(10.0, 40.0, dist) + m2.nxy * 0.45 * smoothstep(15.0, 80.0, dist)) * calmk;
            }
        }
//>
    }

    // ---- steep ground: scanned rock faces projected onto it from the side it faces
    var rgrad = vec2<f32>(0.0);
    var rockn = vec3<f32>(0.0);
    var rock_sun = 1.0;
//<all
    let crag = max(rk, alp * 0.6) * pv(P_GROUND_DETAIL);
    if (crag > 0.0) {
        let rg = relief_grad(wp.xz, 0.0, fpx);
        rgrad = rg.xy * crag;
        // the hollows between the crags are darker, their crests catch a little more light
        if (rk < 1.0) { base *= 1.0 + (rg.z * (1.0 / 24.0) - 0.45) * 0.5 * crag; }
    }
    let dune = arid * (1.0 - red) * (1.0 - rk) * (1.0 - shore) * pv(P_GROUND_DETAIL);
    if (dune > 0.0) { rgrad += relief_grad(wp.xz, 1.0, fpx).xy * dune; }
    if (rk > 0.0) {
        // the face as it is drawn decides how the scan is laid on it: the slope over 3 m misses the edges of a ledge
        let pn = select(ng, geo_n, dot(geo_n, geo_n) > 0.5);
        let rfp = fpx / max(abs(dot(d, pn)), 0.15);
        let ml = select(M_CLIFF, M_CLIFF_RED, arid * red + semi * 0.3 > 0.5);
        let ts = mat_tile(ml) * 1.6;
        // the side the face points to decides the projection; both are read only where it turns from one to the other. The same scan is
        // read again five times as large: the big cracks and ledges that a cliff shows from a distance
        let px2 = pn.x * pn.x;
        let bw = smoothstep(0.35, 0.65, px2 / max(px2 + pn.z * pn.z, 1.0e-4));
        var ra = vec3<f32>(0.0);
        var rb = vec3<f32>(0.0);
        var rs = vec2<f32>(0.0);
        let flatk = smoothstep(0.66, 0.80, pn.y);       // below about 45 degrees the scan is laid on from above, or it would be drawn out downhill
        var pw = vec3<f32>((1.0 - bw) * (1.0 - flatk), bw * (1.0 - flatk), flatk);
        var rw = spom_hit;
        var rao = 1.0;
        let rkk = smoothstep(0.5, 0.85, rk) * rock_fade(dist) * smoothstep(0.0, 0.5, above_w);
        var fn1 = pn;
        if (rkk > 0.01) {
            spom_moved = true;
            let cut = rock_march(lp, d, h0, pn, pw, ml, ts, rfp, dist, rkk);
            rw = cut.p;
            spom_over = 0.0;
            spom_hit = cut.p;
            spom_miss = cut.miss;
            if (spom_miss) { return vec3<f32>(0.0); }
            rock_sun = cut.sun;
            rao = cut.ao;
            rockn = cut.n;
            // the side of a block faces another way than the wall: the scan is laid on it from there
            let hn = normalize(pn + cut.n);
            fn1 = hn;
            let ahn = abs(hn);
            let ahn2 = ahn * ahn;
            let q2 = ahn2 * ahn2 * ahn;
            let hw = q2.zxy / (q2.x + q2.y + q2.z);
            pw = mix(pw, hw, smoothstep(0.15, 0.5, length(cut.n)));
        }
        // what one pixel covers on the face it sees
        let across = normalize(cross(d, fn1) + vec3<f32>(1.0e-5, 0.0, 0.0));
        let along = normalize(d - fn1 * dot(d, fn1) + vec3<f32>(0.0, 1.0e-5, 0.0)) * (fpx / max(abs(dot(d, fn1)), 0.08));
        let thin = max(fpx, length(along) * 0.125);
        pw = select(vec3<f32>(0.0), pw, pw >= vec3<f32>(0.015));
        pw *= 1.0 / max(pw.x + pw.y + pw.z, 1.0e-5);
        let ts_m = ts * 5.3;
        let need_f2 = fpx <= ts_m;
        let ml_mean = mat_mean(ml);
        for (var a = 0; a < 3; a++) {
            let wa = select(select(pw.x, pw.y, a == 1), pw.z, a == 2);
            if (wa <= 0.0) { continue; }
            let q = rock_uv(rw, a);
            mat_axis = a;
            let g1 = rock_uv(across * thin, a);
            let g2 = rock_uv(along, a);
            let f1 = mat_fetch(ml, q, g1, g2, ts);
            ra += f1.alb * wa;
            if (need_f2) {
                let f2 = mat_fetch(ml, q + vec2<f32>(31.0, 7.0), g1, g2, ts_m);
                rb += f2.alb * wa;
                rs += vec2<f32>(f1.rough, f1.ao * f2.ao * rao) * wa;
                let nn = (f1.nxy + f2.nxy * 1.2) * wa;
                rockn += select(select(vec3<f32>(nn.x, -nn.y, 0.0), vec3<f32>(0.0, -nn.y, nn.x), a == 1), vec3<f32>(nn.x, 0.0, nn.y), a == 2);
            } else {
                rb += ml_mean * wa;
                rs += vec2<f32>(f1.rough, f1.ao * rao) * wa;
                let nn = f1.nxy * wa;
                rockn += select(select(vec3<f32>(nn.x, -nn.y, 0.0), vec3<f32>(0.0, -nn.y, nn.x), a == 1), vec3<f32>(nn.x, 0.0, nn.y), a == 2);
            }
        }
        mat_axis = 2;
        rockn *= rk * pv(P_GROUND_DETAIL);
        let big_l = select(1.0, luma(rb) * (1.0 / luma(ml_mean)), need_f2);
        let strata = vnoise(vec2<f32>(rw.y * 0.045 + vn(wp.xz, 0.004, fpx) * 6.0, 0.5));
        var rock = ra * mix(1.0, big_l, 0.7) * mix(vec3<f32>(0.70, 0.74, 0.80), vec3<f32>(1.25, 1.18, 1.08), strata * 0.6 + vn(wp.xz, 0.02, fpx) * 0.4);
        rock = mix(mix(vec3<f32>(luma(rock)), rock, 0.55), rock * 1.7, arid * red + semi * 0.3);       // grey in the wet, iron-red in the badlands
        let rk_mix = select(rk, 1.0, rk >= 0.985);
        base = mix(base, rock, rk_mix);
        rough = mix(rough, rs.x, rk_mix);
        ao = mix(ao, rs.y, rk_mix);
        nxy *= 1.0 - rk;
    }
//>
    // the foot of a trunk stands in its own shade, on damp dark soil
    let fv = gxz - (tree_foot.xy - g.org.xy);
    let fr_max = tree_foot.z + 5.0;
    var footk = 0.0;
    if (dot(fv, fv) < fr_max * fr_max) { footk = exp2(-max(length(fv) - tree_foot.z, 0.0) * (2.6 * 1.44269504)); }
    ao *= (1.0 - 0.35 * footk) * bump_ao;
    if (root > 0.0) {
        // bare root: bark worn by weather and feet, moss in its lee; its round back turns the light
        let grain = vl(gxz, 38.0, 0.0) * 0.5 + vl(gxz, 11.0, 0.0) * 0.5;
        base = mix(base, mix(vec3<f32>(0.125, 0.095, 0.066), vec3<f32>(0.055, 0.070, 0.022), smoothstep(0.50, 0.80, grain) * 0.6) * (0.65 + 0.6 * grain), root * 0.85);
        rough = mix(rough, 0.85, root);
        let f0 = foot_mound(gxz);
        nxy = mix(nxy, -vec2<f32>(foot_mound(gxz + vec2<f32>(0.02, 0.0)) - f0, foot_mound(gxz + vec2<f32>(0.0, 0.02)) - f0) * 50.0, root * 0.8);
    }
    base *= 1.0 - 0.35 * footk;
    // ---- wet ground: the sand at the waterline, and everything when it has rained
    var wet = 1.0 - smoothstep(0.0, mix(0.55, 1.3, min(fresh * 4.0, 1.0)), above_w + (ptch - 0.5) * 0.4);
    var left = 0.0;                // foam the last wave left on the sand
//<all
    if (h0 < 2.5 && water_y < 1.0) {
        let sw = shore_at(wp.xz);
        wet = mix(wet, sw.wet, sw.k);
        left = sw.foam * sw.k * smoothstep(0.75, 0.95, sw.wet);
    }
//>
    // rain: all of it darkens, water stands only in the flat hollows
    let pool = smoothstep(0.50, 0.66, vl(gxz + vec2<f32>(31.0, 7.0), 0.42, fpx) * 0.7 + vl(gxz, 1.9, fpx) * 0.3) * (1.0 - smoothstep(0.04, 0.16, slope));
    let rained = pv(P_WETNESS) * mix(0.55, 1.0, pool);
    // ---- streets and yards
    var puddle = 0.0;
    var tread = 0.0;
    if (way.e < 1.2 || way.trod < 0.8 || way.coal > 0.0 || way.straw > 0.0) {
        let grain = clamp(luma(base) / max(luma(mat_mean(id.x)), 0.02), 0.5, 1.6);
        // does this spot lie lower than the land 6 m round it? (near by only: a puddle is not seen from far off)
        var dip = 0.0;
        if (way.e < 0.3 && dist < 90.0) {
            let round_ = (th(wq + vec2<f32>(6.0, 0.0)) + th(wq - vec2<f32>(6.0, 0.0)) + th(wq + vec2<f32>(0.0, 6.0)) + th(wq - vec2<f32>(0.0, 6.0))) * 0.25 - th(wq);
            dip = clamp(round_ * 12.0, -1.0, 1.0) * (1.0 - smoothstep(55.0, 90.0, dist));
        }
        let town = town_ground(way, spom_hit.xz + g.org.xy, dist, max(fpx, length(gx) * 0.25), grain, dip, slope_t);
        base = mix(base, town.alb, town.k);
        nxy = mix(nxy, town.nxy, town.k);
        rough = mix(rough, town.rough, town.k);
        ao = mix(ao, 1.0, town.k);
        haze = Haze(haze.col * (1.0 - town.k), mix(haze.t, 1.0, town.k), mix(haze.sun, 1.0, town.k), mix(haze.sky, 1.0, town.k));
        puddle = town.water;
        tread = town.tread;
    }
    wet = max(wet, max(rained, puddle));
    base *= mix(1.0, 0.55, wet);
    rough = mix(rough, 0.22, wet * 0.85);
//<all
    if (left > 0.02) {
        let q = gxz - shore_flow(wp.xz).zw;
        let web = vl(q, 3.1, fpx) * 0.35 + (1.0 - abs(2.0 * vl(q + vec2<f32>(5.0, 9.0), 9.0, fpx) - 1.0)) * 0.35 + (1.0 - abs(2.0 * vl(q, 27.0, fpx) - 1.0)) * 0.30;
        let k = smoothstep(1.0 - left * 0.8, 1.15 - left * 0.8, web) * 0.8;
        base = mix(base, vec3<f32>(0.75), k);
        rough = mix(rough, 0.7, k);
    }
    // ---- snow above the snow line, sliding off the steepest faces (sn computed above)
    let sn_mix = select(sn, 1.0, sn >= 0.985);
    if (sn > 0.01) {
        let ms = mat_fetch_an(M_SNOW, gxz, gx, gy, mat_tile(M_SNOW) * 2.0);
        // (along the streets it is trodden to slush, and the ground shows through in the ruts)
        let slush = tread * (0.6 + 0.4 * vl(gxz, 2.3, fpx));
        base = mix(base, mix(vec3<f32>(0.86, 0.88, 0.92), vec3<f32>(0.34, 0.30, 0.26), slush) * mix(1.0, luma(ms.alb) * (1.0 / 0.376), 0.5), sn_mix * (1.0 - 0.35 * slush));
        nxy = mix(nxy, ms.nxy * 0.7, sn_mix * (1.0 - 0.7 * slush));
        rough = mix(rough, 0.55, sn_mix);
    }
    ao = mix(ao, 1.0, sn_mix);
//>

    // ---- light
    let nk = pv(P_GROUND_DETAIL) * (1.0 - smoothstep(400.0, 2500.0, dist) * 0.6);
    let n_base = select(ng, mix(ng, select(ng, geo_n, dot(geo_n, geo_n) > 0.5), rk), dist < ROCK_FAR);
    let n = normalize(n_base + vec3<f32>(nxy.x, 0.0, nxy.y) * nk + rockn * (1.0 - 0.6 * sn) - vec3<f32>(rgrad.x, 0.0, rgrad.y) * (1.0 - 0.7 * sn));
    let ndl = max(dot(n, sun), 0.0);
    // under the canopy the ground is in shade whatever the cascades say (their resolution differs, which showed as bands and acne),
    // so forest ground takes one constant shade; open ground keeps real cast shadows
    // near the camera the light volume fills that shade, and the sun flecks between the crowns are real
    var gi = gi2_c;
    if (!(has_gi2 && n.y > 0.92)) {        // the same place, and the volume is coarser than what is left between the two
        gi = gi_at(vec3<f32>(wp.x, h0, wp.z), 0.6, n);
    }
    let sky_left = near_sky(spom_hit.xz + g.org.xy);
    var vis = 0.0;
    if (ndl > 0.0 && hs > 0.001 && cl > 0.001 && sun.y > -0.01) {
        let self_sun = mix(1.0, bump_sun, 1.0 - rk) * rock_sun;
        if (self_sun > 0.001) {
            if (sv_use < 0.0) {
                sv_use = sun_vis(abs_l(spom_hit) + vec3<f32>(0.0, 0.08, 0.0), frag_px);
            }
            // the shadow maps hold crowns as solid bodies; real ones let small suns through: soft flecks on the shaded floor
            let leak_w = max(tree_litter, canopy) * gi.w;
            var leak = 0.0;
            if (leak_w > 0.001 && sv_use < 0.62 * leak_w) {
                let fq = lp.xz - sun.xz * (9.0 / max(sun.y, 0.2));
                let fleck = smoothstep(0.50, 0.78, vl(fq, 1.1, fpx) * 0.55 + vl(fq + vec2<f32>(31.0, 7.0), 2.9, fpx) * 0.45) * smoothstep(0.35, 0.65, vl(fq, 0.23, fpx));
                leak = (0.07 + 0.55 * fleck) * leak_w;
            }
            // light that leaks through crowns comes from a patch of sky, so what hides the sky from this point dims it too
            // Use min(RT, near) before shadow_k so overlapping tree RT rays and close-range shadow maps never double-darken
            let sv_base = max(sv_use, leak * mix(0.4, 1.0, sky_left));
            var sv_comb = sv_base;
            if (sv_base > 0.001) {
                sv_comb = min(sv_base, near_sun(rel_l(spom_hit)) * near_grass(rel_l(spom_hit)));
            }
            vis = mix(shadow_k(sv_comb), 0.55, canopy * (1.0 - gi.w)) * hs * cl * self_sun;
            vis *= mix(haze.sun, 1.0, near_e * 0.82);
        }
    }
    let aof = haze.sky * mix(1.0, ao, min(pv(P_GROUND_DETAIL), 1.0)) * sky_left;
    var col = base * (sun_col() * ndl * vis + amb_of(gi, n) * aof * (1.0 - 0.45 * canopy * (1.0 - gi.w)));
    // sunlight off the surface (GGX, 4 % reflectance): barely there on dry soil, a real sheen on wet mud and sand
    let ndv = max(dot(n, -d), 0.05);
    var spec_sun = vec3<f32>(0.0);
    if (ndl > 0.0 && vis > 0.001) {
        let hv = normalize(sun - d);
        let ndh = max(dot(n, hv), 0.0);
        let a2 = max(rough * rough, 0.04);
        let a4 = a2 * a2;
        let dd = ndh * ndh * (a4 - 1.0) + 1.0;
        let inv_dd = 1.0 / dd;
        let kv = a2 * 0.5;
        let vg = 1.0 / ((ndl * (1.0 - kv) + kv) * (ndv * (1.0 - kv) + kv) * 4.0 + 1.0e-4);
        // rough ground hides its own grazing reflections (the bumps shadow each other), so the Fresnel rise is held back by roughness
        let omhv = max(1.0 - max(dot(hv, -d), 0.0), 0.0);
        let omhv2 = omhv * omhv;
        let omr = 1.0 - rough;
        let fr = 0.04 + 0.96 * (omhv2 * omhv2 * omhv) * omr * omr;
        let spec = min(a4 * inv_dd * inv_dd * min(vg, 1.0) * fr, 2.0);
        // sun_col is radiance per unit albedo (already / pi), and the D term above leaves out its own 1 / pi: the two cancel
        spec_sun = sun_col() * (spec * ndl * vis * aof * (1.0 - 0.8 * canopy * (1.0 - gi.w)));
    }
    // and the sky/world in the wet: puddles and soaked ground mirror it at grazing angles via RT reflections
    // far off, grass and stones break the mirror up
    let omdv = max(1.0 - ndv, 0.0);
    let omdv2 = omdv * omdv;
    let wetk = wet * (1.0 - rough) * (omdv2 * omdv2) * mix(1.0, mix(0.10, 1.0, pool) * (1.0 - 0.75 * smoothstep(15.0, 120.0, dist)), step(0.01, pv(P_WETNESS)) * step(1.5, above_w));
    if (wetk > 0.002) {
        let rtr = rt_refl_fetch(frag_px);
        var wref = rtr.rgb;
        if (rtr.a <= 0.1) {
            let rd = reflect(d, n);
            if (dist >= 260.0 || frag_px.x < 0.0) { wref = sky_air(rd, 2); } else { wref = sky_reflect(rd); }
        }
        col = mix(col, wref, min(wetk, mix(0.65, mix(0.10, 0.40, smoothstep(-0.1, 0.25, sun.y)), puddle)));      // a puddle is shallow and muddy, and dull at night
    }
    col += spec_sun;
    col = col * haze.t + haze.col;
//<all
    // far away single trees are smaller than a pixel: the forest becomes a surface with the mean colour of its crowns
    let wfar = smoothstep(3000.0, 7000.0, dist) * (1.0 - sn);
    if (wfar > 0.0 && dens > 0.0) {
        let cov = 1.0 - exp2(-dens * (3.3 * 1.44269504) / max(-d.y, 0.30));
        col = mix(col, forest_mean(wp.xz, ng, hs * cl, cm), cov * wfar);
    }
//>
    return col;
}
