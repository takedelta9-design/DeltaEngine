struct G {
    vp_rel: mat4x4<f32>,   // to the screen, from places relative to cam_pos (see to_clip)
    cam_pos: vec4<f32>,    // xyz, w = time
    cam_right: vec4<f32>,  // xyz, w = tan(half fov x)
    cam_up: vec4<f32>,     // xyz, w = tan(half fov y)
    cam_fwd: vec4<f32>,    // xyz, w = screen height px
    sun: vec4<f32>,        // xyz = direction to the sun, w = max draw distance
    planes: array<vec4<f32>, 4>,
    info: vec4<u32>,       // x = instance count, y = frustum culling on
    variants: array<vec4<f32>, 16>, // xyz = baked centre, w = bounding radius
    vcol: array<vec4<f32>, 16>,     // rgb = mean leaf colour of the variant (linear), w = species (0 oak 1 beech 2 birch 3 spruce 4 pine 5 acacia 6 snag 7 shrub, -1 = unused slot)
    sm: array<mat4x4<f32>, 3>,     // sun-space cascade matrices (world -> ndc, z = 0..1 away from the sun)
    sm_bias: vec4<f32>,            // depth bias per cascade, w = shadows enabled
    sm_r: vec4<f32>,               // cascade radii in metres, w = terrain mesh radius
    far: vec4<f32>,                // x = impostors start fading, y = impostors gone, z = far field on, w = debug tint
    win: vec4<f32>,                // xy = centre of the generated window (world metres)
    sun_rad: vec4<f32>,            // sunlight at the ground, as radiance per unit albedo (already / pi); w = terrain height bound
    amb_sky: vec4<f32>,            // sky light on an upward surface, radiance per unit albedo; w = exposure
    amb_gnd: vec4<f32>,            // light bounced off the ground, for downward surfaces
    ms: vec4<f32>,                 // multiple-scattering fill of the air (radiance source); w = mesh-shadow radius
    p: array<vec4<f32>, 17>,       // live parameters, see the P_* constants generated from params.rs
    lake_o: vec4<f32>,             // first square of the lake table, z = table filled
    lakes: array<vec4<f32>, 21>,   // level of the lake in each of 9 x 9 squares around the camera (lake_near)
    vpt_rel: mat4x4<f32>,          // vp_rel without this frame's shift of a part of a pixel
    prev_rel: mat4x4<f32>,         // the same of the frame before, from places relative to the cam_pos of this one
    jit: vec4<f32>,                // the shift in clip space (y up); z = the picture is rebuilt over time (taa.wgsl); w = nothing gathered yet
    rt: vec4<f32>,                 // the block whose trees rays can hit: centre x z, half width, 1 = there is one (rays.wgsl)
    touch: array<vec4<f32>, 8>,    // 0..4 live character feet/body spheres (xyz, radius); 4..8 decaying footstep trample trail
    vfx: array<vec4<f32>, 16>,     // of each variant: radius of the trunk, what it is (VF_*), height of the model, top height of its kind
    vaut: array<vec4<f32>, 16>,    // autumn colour; day the leaves come + 1000 * day they fall
    year: vec4<f32>,               // day of the year, warmth of the year here (days the spring is early), height the two hold for, snow line sinks by
    wx: vec4<f32>,                 // x = how hard it rains
    atmo0: vec4<f32>,              // airmass, tr_m, 1/hm, 1/hf
    atmo1: vec4<f32>,              // ozone.rgb, e_sun
    atmo2: vec4<f32>,              // tr_r.rgb, air
    cloud_st: vec4<f32>,           // sun_trans(CLOUD_Y).rgb, w = how the ground is drawn: 0 as it should be, 1 all of it by the large program, 2 and with flat tiles (to measure)
    org: vec4<f32>,                // xy = a place near the camera that fine things count from (whole metres, a multiple of ORG_M), zw = cam_pos.xz from there
    cam_lo: vec4<f32>,             // what cam_pos lost when it was rounded to 32 bits: the eye stands at cam_pos + cam_lo
    cut: vec4<f32>,                // the view from above (above.rs): the player from the camera, w = how wide it is open round them; 0: no such view
    cut2: vec4<f32>,               // x = the ground they stand on, from the height of the camera
    clouds: vec4<f32>,             // x = how far the clouds have gone: seconds times their speed, added up as they go
}
// Seen from above: how much of a thing is left there, 1 all of it, 0 nothing. rel: its place from cam_pos. What is over the player's head goes in
// a wide circle, what stands between them and the camera in a narrow one, and nothing hangs right before the lens. For the pass that writes
// the depth; shadows keep the whole thing
fn cut_k(rel: vec3<f32>) -> f32 {
    if (g.cut.w <= 0.0) { return 1.0; }
    let l = length(g.cut.xyz);
    let d = g.cut.xyz / l;
    let along = dot(rel, d);
    let off = length(rel - d * along) * l / max(along, 0.1);
    let over = rel.y - g.cut2.x;
    let lens = smoothstep(4.0, 8.0, along);
    let high = smoothstep(1.9, 3.0, over) * (1.0 - smoothstep(g.cut.w * 0.70, g.cut.w, off)) * (1.0 - smoothstep(l + g.cut.w * 0.8, l + g.cut.w * 1.3, along));
    let front = (1.0 - smoothstep(l - 1.5, l - 0.6, along)) * (1.0 - smoothstep(1.0, 2.0, off)) * smoothstep(0.25, 0.7, over);
    return lens * (1.0 - max(high, front * 0.9));
}
// A world coordinate is a 32 bit number: 8 km from the middle of the world it moves in steps of a millimetre, 100 km out in steps of 8.
// So whatever is seen from close by is placed by its way from the camera (rel = place - g.cam_pos.xyz), and whatever repeats in fine
// detail counts from g.org. The plain world coordinate is for looking things up: maps, noise, caches.
const ORG_M: f32 = 1536.0;
const VF_NEEDLES: u32 = 1u;
const VF_EVERGREEN: u32 = 2u;
const VF_GRADED: u32 = 4u;
const VF_WORLD: u32 = 8u;
const VF_SHRUB: u32 = 16u;
const VF_DEAD: u32 = 32u;
const VF_FIRST: u32 = 64u;
fn v_is(v: u32, f: u32) -> bool { return (u32(g.vfx[v & 15u].y + 0.5) & f) != 0u; }
@group(0) @binding(0) var<uniform> g: G;
fn pv(i: u32) -> f32 { return g.p[i >> 2u][i & 3u]; }
fn to_clip(rel: vec3<f32>) -> vec4<f32> { return g.vp_rel * vec4<f32>(rel, 1.0); }
fn world_of(rel: vec3<f32>) -> vec3<f32> { return g.cam_pos.xyz + rel; }
fn rel_l(lp: vec3<f32>) -> vec3<f32> { return vec3<f32>(lp.x - g.org.z, lp.y - g.cam_pos.y, lp.z - g.org.w); }      // lp counts from g.org
fn loc_of(rel: vec3<f32>) -> vec3<f32> { return vec3<f32>(g.org.z + rel.x, g.cam_pos.y + rel.y, g.org.w + rel.z); }
// the place a pixel of depth z shows, from cam_pos
fn rel_at(ray: vec3<f32>, z: f32) -> vec3<f32> { return g.cam_lo.xyz + ray * (0.1 / z); }

const GRID: u32 = 3072u;      // cells per side
const CELL: f32 = 6.0;        // metres
const NG: u32 = 12u;          // impostor views per side
const SHEET: f32 = 2048.0;    // how wide the pictures of ground, stones and logs are on the card (main.rs: half of it, if one wants that)
const FPX: f32 = 192.0;       // pixels per baked view
const ATLAS: f32 = 2304.0;
const HM: u32 = 4096u;
const TS: f32 = 4.5;          // texel of the toroidal height / canopy maps (HM * TS = the generated window, 18.4 km)
const CANOPY_ALBEDO: vec3<f32> = vec3<f32>(0.080, 0.215, 0.022);   // mean leaf colour of the far canopy (calibrated against the impostors)
const FAR_AO: f32 = 0.8;
const FAR_GAIN: f32 = 0.45;
const PI: f32 = 3.14159265;

fn hash2(p: vec2<i32>) -> f32 {
    var h = bitcast<u32>(p.x) * 374761393u + bitcast<u32>(p.y) * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h & 0xffffffu) * (1.0 / 16777215.0);
}
fn hash_u(x: u32) -> u32 {
    var h = x * 747796405u + 2891336453u;
    h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
    return (h >> 22u) ^ h;
}
// value noise with a quintic fade: smooth second derivative, so lighting shows no lattice creases
fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let ii = vec2<i32>(i);
    let a = hash2(ii);
    let b = hash2(ii + vec2<i32>(1, 0));
    let c = hash2(ii + vec2<i32>(0, 1));
    let d = hash2(ii + vec2<i32>(1, 1));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}
// value noise with its gradient: x = value, yz = d/dp
fn vnoise_d(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    let ii = vec2<i32>(i);
    let a = hash2(ii);
    let b = hash2(ii + vec2<i32>(1, 0));
    let c = hash2(ii + vec2<i32>(0, 1));
    let d = hash2(ii + vec2<i32>(1, 1));
    let k1 = b - a;
    let k2 = c - a;
    let k4 = a - b - c + d;
    return vec3<f32>(a + k1 * u.x + k2 * u.y + k4 * u.x * u.y, du.x * (k1 + k4 * u.y), du.y * (k2 + k4 * u.x));
}
// fbm shaped like eroded land: each octave is held back where the octaves before it are steep, so detail gathers on the crests
// and spurs while the valley floors and fans stay smooth, the way running water leaves them. main.rs has the same function.
fn eroded(p0: vec2<f32>, oct: i32) -> f32 {
    var p = p0;
    var a = 0.5;
    var s = 0.0;
    var ds = vec2<f32>(0.0);
    for (var i = 0; i < oct; i++) {
        let v = vnoise_d(p);
        ds += v.yz;
        s += a * v.x / (1.0 + dot(ds, ds));
        a *= 0.5;
        p = vec2<f32>(1.624 * p.x - 1.218 * p.y, 1.218 * p.x + 1.624 * p.y) + vec2<f32>(17.1, 9.7);
    }
    return s / max(1.0 - 2.0 * a, 1.0e-6);
}
fn fbm(p0: vec2<f32>, oct: i32) -> f32 {
    var p = p0;
    var a = 0.5;
    var s = 0.0;
    for (var i = 0; i < oct; i++) {
        s += a * vnoise(p);
        a *= 0.5;
        p = p * 2.03 + vec2<f32>(17.1, 9.7);
    }
    return s / max(1.0 - 2.0 * a, 1.0e-6);
}
// ridged multifractal: sharp crests, each octave weighted by the one above so valleys stay smooth
fn ridged(p0: vec2<f32>, oct: i32) -> f32 {
    var p = p0;
    var a = 0.5;
    var s = 0.0;
    var w = 1.0;
    for (var i = 0; i < oct; i++) {
        let v = 1.0 - abs(2.0 * vnoise(p) - 1.0);
        let r = v * v * w;
        s += a * r;
        w = clamp(r * 1.8, 0.0, 1.0);
        a *= 0.5;
        p = p * 2.03 + vec2<f32>(17.1, 9.7);
    }
    return s / max(1.0 - 2.0 * a, 1.0e-6);
}
// the tree of a global lattice cell is a pure function of the cell, wherever the generated window sits
fn cell_key(cx: i32, cz: i32) -> u32 {
    return hash_u(bitcast<u32>(cx) * 73856093u ^ hash_u(bitcast<u32>(cz) * 19349663u + 7u));
}
// The same noises at w + c, for the land. c is a constant: its whole cells go into the lattice and only its fraction is added to w. Added in
// one piece it costs w its last digits, and the land climbs in steps of centimetres, which a ray that grazes it sees as slices
fn vnoise_c(w: vec2<f32>, c0: vec2<f32>) -> f32 {
    let p = w + fract(c0);
    let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let ii = vec2<i32>(i) + vec2<i32>(floor(c0));
    let a = hash2(ii);
    let b = hash2(ii + vec2<i32>(1, 0));
    let c = hash2(ii + vec2<i32>(0, 1));
    let d = hash2(ii + vec2<i32>(1, 1));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}
fn vnoise_d_c(w: vec2<f32>, c0: vec2<f32>) -> vec3<f32> {
    let p = w + fract(c0);
    let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    let ii = vec2<i32>(i) + vec2<i32>(floor(c0));
    let a = hash2(ii);
    let b = hash2(ii + vec2<i32>(1, 0));
    let c = hash2(ii + vec2<i32>(0, 1));
    let d = hash2(ii + vec2<i32>(1, 1));
    let k1 = b - a;
    let k2 = c - a;
    let k4 = a - b - c + d;
    return vec3<f32>(a + k1 * u.x + k2 * u.y + k4 * u.x * u.y, du.x * (k1 + k4 * u.y), du.y * (k2 + k4 * u.x));
}
fn eroded_c(p0: vec2<f32>, c0: vec2<f32>, oct: i32) -> f32 {
    var p = p0;
    var c = c0;
    var a = 0.5;
    var s = 0.0;
    var ds = vec2<f32>(0.0);
    for (var i = 0; i < oct; i++) {
        let v = vnoise_d_c(p, c);
        ds += v.yz;
        s += a * v.x / (1.0 + dot(ds, ds));
        a *= 0.5;
        p = vec2<f32>(1.624 * p.x - 1.218 * p.y, 1.218 * p.x + 1.624 * p.y);
        c = vec2<f32>(1.624 * c.x - 1.218 * c.y, 1.218 * c.x + 1.624 * c.y) + vec2<f32>(17.1, 9.7);
    }
    return s / max(1.0 - 2.0 * a, 1.0e-6);
}
fn fbm_c(p0: vec2<f32>, c0: vec2<f32>, oct: i32) -> f32 {
    var p = p0;
    var c = c0;
    var a = 0.5;
    var s = 0.0;
    for (var i = 0; i < oct; i++) {
        s += a * vnoise_c(p, c);
        a *= 0.5;
        p *= 2.03;
        c = c * 2.03 + vec2<f32>(17.1, 9.7);
    }
    return s / max(1.0 - 2.0 * a, 1.0e-6);
}
fn ridged_c(p0: vec2<f32>, c0: vec2<f32>, oct: i32) -> f32 {
    var p = p0;
    var c = c0;
    var a = 0.5;
    var s = 0.0;
    var w = 1.0;
    for (var i = 0; i < oct; i++) {
        let v = 1.0 - abs(2.0 * vnoise_c(p, c) - 1.0);
        let r = v * v * w;
        s += a * r;
        w = clamp(r * 1.8, 0.0, 1.0);
        a *= 0.5;
        p *= 2.03;
        c = c * 2.03 + vec2<f32>(17.1, 9.7);
    }
    return s / max(1.0 - 2.0 * a, 1.0e-6);
}
// The world. Sea level is y = 0. Its shape was not made up by a formula but grown by worldsim/ (plates, weather, rivers, ice, life) and
// lies in maps: assets/world. What is smaller than their 64 m cells is added here. world.rs has the same functions on the CPU: keep them identical.
@group(0) @binding(210) var lw_h: texture_2d<u32>;         // 64 m: height; level of the lake that stands here (0: none)
@group(0) @binding(211) var lw_r: texture_2d<u32>;         // 64 m: the node of a river (water.rs): place in the cell 6 + 6 bits, way on 4, width 8, how far the water lies below the bank 7, a river is near 1
@group(0) @binding(212) var lw_m: texture_2d_array<u32>;   // 512 m: 0 trees, 1 small plants (4 bits each), 2 climate and rock
const LW_D: f32 = 64.0;
const LW_LOW: f32 = -1500.0;
const LW_STEP: f32 = 6500.0 / 65535.0;
const NO_LAKE: f32 = -1.0e9;
const BED: f32 = 26.0;         // metres from one ledge to the next
fn lw_cell(c: vec2<i32>) -> f32 { return LW_LOW + LW_STEP * f32(textureLoad(lw_h, c & vec2<i32>(4095), 0).r); }
fn lw_lake(c: vec2<i32>) -> f32 {
    let l = textureLoad(lw_h, c & vec2<i32>(4095), 0).g;
    return select(LW_LOW + LW_STEP * f32(l), NO_LAKE, l == 0u);
}
// the map's height and its slope, smooth through all its points
fn lw_base(p: vec2<f32>) -> vec3<f32> {
    let q = p / LW_D - 0.5;
    let i = floor(q);
    let f = q - i;
    let c = vec2<i32>(i);
    let x = vec4<f32>(((-0.5 * f.x + 1.0) * f.x - 0.5) * f.x, (1.5 * f.x - 2.5) * f.x * f.x + 1.0, ((-1.5 * f.x + 2.0) * f.x + 0.5) * f.x, (0.5 * f.x - 0.5) * f.x * f.x);
    let y = vec4<f32>(((-0.5 * f.y + 1.0) * f.y - 0.5) * f.y, (1.5 * f.y - 2.5) * f.y * f.y + 1.0, ((-1.5 * f.y + 2.0) * f.y + 0.5) * f.y, (0.5 * f.y - 0.5) * f.y * f.y);
    let dx = vec4<f32>((-1.5 * f.x + 2.0) * f.x - 0.5, (4.5 * f.x - 5.0) * f.x, (-4.5 * f.x + 4.0) * f.x + 0.5, (1.5 * f.x - 1.0) * f.x);
    let dy = vec4<f32>((-1.5 * f.y + 2.0) * f.y - 0.5, (4.5 * f.y - 5.0) * f.y, (-4.5 * f.y + 4.0) * f.y + 0.5, (1.5 * f.y - 1.0) * f.y);
    var o = vec3<f32>(0.0);
    for (var j = 0; j < 4; j++) {
        let r = vec4<f32>(lw_cell(c + vec2<i32>(-1, j - 1)), lw_cell(c + vec2<i32>(0, j - 1)), lw_cell(c + vec2<i32>(1, j - 1)), lw_cell(c + vec2<i32>(2, j - 1)));
        let a = dot(r, x);
        o += vec3<f32>(a * y[j], dot(r, dx) * y[j], a * dy[j]);
    }
    return vec3<f32>(o.x, o.yz / LW_D);
}
fn raw_land(p: vec2<f32>) -> f32 {
    let b = lw_base(p);
    let s = min(length(b.yz), 1.0);
    // by the sea and on its floor the ground is calm
    let near = 0.22 + 0.78 * smoothstep(2.0, 26.0, abs(b.x));
    var h = b.x;
    h += near * pv(P_HILLS) * ((fbm_c(p * 0.0031, vec2<f32>(11.0, 7.0), 3) - 0.47) * (8.0 + 26.0 * s) + (eroded_c(p * 0.0105, vec2<f32>(3.0, 29.0), 5) - 0.30) * (3.0 + 60.0 * s));
    let mm = smoothstep(0.16, 0.55, s) * min(pv(P_MOUNTAINS), 2.0);
    if (mm > 0.001) {
        // sharp ribs and gullies, the ribs bent by a slower noise so that they wander and fork
        let q = p + (vec2<f32>(vnoise_c(p * 0.0042, vec2<f32>(13.0, 71.0)), vnoise_c(p * 0.0042, vec2<f32>(57.0, 29.0))) - 0.5) * 130.0;
        h += mm * (ridged_c(q * 0.0058, vec2<f32>(5.0, 3.0), 5) - 0.36) * (26.0 + 62.0 * s);
        // ledges: hard and soft beds of rock in turn. The slope between two heights is gathered into one steep face, the rest is a
        // terrace. Few beds are hard enough to stand out; they are tilted, break off sideways, and whole mountainsides are left smooth
        let k = pv(P_CLIFFS) * smoothstep(0.25, 0.60, s) * smoothstep(0.30, 0.60, vnoise_c(p * 0.0021, vec2<f32>(77.0, 5.0))) * smoothstep(0.22, 0.62, vnoise_c(p * 0.0095, vec2<f32>(6.0, 45.0)));
        if (k > 0.0) {
            let u = h / BED + vnoise_c(p * 0.0030, vec2<f32>(3.0, 8.0)) * 3.4 + vnoise_c(p * 0.031, vec2<f32>(19.0, 2.0)) * 0.35;
            let f = fract(u);
            let hard = hash2(vec2<i32>(i32(floor(u)), 4127));
            h += k * BED * 0.92 * smoothstep(0.35, 0.80, hard) * (smoothstep(0.55, 0.95, f) - f);
        }
    }
    return h - pv(P_SEA_LEVEL);
}
// Where the land goes into the sea it is worn flat: a beach of some ten metres and a shelf of shallow water before it, with a bank
// behind. Rivers and lakes go through the same curve, so what was above the water stays above it
fn beach(h: f32) -> f32 { return h * mix(0.19, 1.0, smoothstep(0.0, 12.0, abs(h))); }
// What terrain_h found besides the height of the ground. terrain_g leaves these as they are: use it for slopes
var<private> water_y: f32 = 0.0;                       // height of the nearest water: there is water where the ground is lower
var<private> above_w: f32 = 1.0e4;                     // height above water, for shores: three times as steep beside lakes and rivers as by the sea
var<private> fresh: f32 = 0.0;                         // 1 beside lakes and rivers
var<private> riv_q: vec4<f32>;                         // in a river: the point in the middle of it, and the way it runs (w = 0: no river)
var<private> riv_fall: f32 = 0.0;                      // and how steeply it falls
// The rivers: every node hands its water on to the next. Between the middles of two such steps the river is one smooth bend, and where
// two meet they run together. x = metres to the bank (negative: in the water), y = level, z = half its width
var<private> rv_mid: vec2<f32>;
var<private> rv_way: vec2<f32>;
const LW_WAY: array<vec2<i32>, 9> = array<vec2<i32>, 9>(vec2<i32>(0, 0), vec2<i32>(1, 0), vec2<i32>(0, 1), vec2<i32>(-1, 0), vec2<i32>(0, -1), vec2<i32>(1, 1), vec2<i32>(-1, 1), vec2<i32>(-1, -1), vec2<i32>(1, -1));
fn lw_node(c: vec2<i32>) -> u32 { return textureLoad(lw_r, c & vec2<i32>(4095), 0).r; }
// place (from the corner of the cell c0), level, half the width
fn lw_spot(c: vec2<i32>, k: u32, c0: vec2<i32>) -> vec4<f32> {
    let q = vec2<f32>(c - c0) * LW_D + vec2<f32>(f32(k & 63u), f32((k >> 6u) & 63u)) + 0.5;
    if (((k >> 12u) & 15u) == 0u) {
        // the mouth: the level of the lake or the sea
        let l = lw_lake(c);
        return vec4<f32>(q, select(l, 0.0, l < -1.0e8), -1.0);
    }
    return vec4<f32>(q, lw_cell(c) - f32((k >> 24u) & 127u) * 0.06, 0.6 * exp(f32((k >> 16u) & 255u) / 255.0 * 5.0106353));
}
fn river_at(p: vec2<f32>) -> vec3<f32> {
    let c0 = vec2<i32>(floor(p / LW_D));
    var o = vec3<f32>(1.0e6, 0.0, 0.0);
    if ((lw_node(c0) >> 31u) == 0u) { return o; }
    let pl = p - vec2<f32>(c0) * LW_D;
    // it winds a little between its nodes
    let w = pl + (vec2<f32>(vnoise(p * 0.019 + vec2<f32>(5.0, 88.0)), vnoise(p * 0.019 + vec2<f32>(64.0, 12.0))) - 0.5) * 17.0;
    var sw = 0.0;
    var sy = 0.0;
    var sh = 0.0;
    // the lengths of these loops come from the frame's data (zero): a driver that knew them would write them out, 25 times over, into
    // every place that asks for the land, and work on that for minutes
    let o0 = i32(g.lake_o.x);
    for (var n = o0; n < 25; n++) {
        {
            let u = c0 + vec2<i32>(n % 5, n / 5) - 2;
            let ku = lw_node(u);
            let du = (ku >> 12u) & 15u;
            if (du == 0u) { continue; }
            let c = u + LW_WAY[du];
            let kc = lw_node(c);
            let dc = (kc >> 12u) & 15u;
            let a0 = lw_spot(u, ku, c0);
            var b = lw_spot(c, kc, c0);
            if (b.w < 0.0) { b.w = a0.w; }
            var e = b;
            if (dc != 0u) {
                let d = c + LW_WAY[dc];
                e = lw_spot(d, lw_node(d), c0);
                if (e.w < 0.0) { e.w = b.w; }
                e = (b + e) * 0.5;
            }
            let a = (a0 + b) * 0.5;
            // nearest point of the bend a, b, e
            let lo = min(a.xy, min(b.xy, e.xy)) - w;
            let hi = w - max(a.xy, max(b.xy, e.xy));
            let out = max(max(lo, hi), vec2<f32>(0.0));
            if (dot(out, out) > 14400.0) { continue; }
            let v1 = b.xy - a.xy;
            let v2 = a.xy - 2.0 * b.xy + e.xy;
            var t = 0.0;
            var best = 1.0e12;
            for (var k = o0; k <= 4; k++) {
                let x = f32(k) * 0.25;
                let q = a.xy + (2.0 * v1 + v2 * x) * x - w;
                let dd = dot(q, q);
                if (dd < best) { best = dd; t = x; }
            }
            for (var k = o0; k < 3; k++) {
                let q = a.xy + (2.0 * v1 + v2 * t) * t - w;
                let g1 = 2.0 * (v1 + v2 * t);
                t = clamp(t - dot(q, g1) / max(dot(g1, g1) + 2.0 * dot(q, v2), 0.25 * dot(g1, g1) + 1.0), 0.0, 1.0);
            }
            let m = a.xy + (2.0 * v1 + v2 * t) * t;
            let s = length(m - w);
            let y = mix(mix(a.z, b.z, t), mix(b.z, e.z, t), t);
            let hw = mix(mix(a.w, b.w, t), mix(b.w, e.w, t), t);
            let g = 1.0 / (max(s - hw, 0.0) + 0.6);
            let k = g * g * g;
            sw += k;
            sy += k * y;
            sh += k * hw;
            if (s - hw < o.x) {
                o.x = s - hw;
                rv_mid = p + (m - w);
                let g1 = v1 + v2 * t;
                let l = max(length(g1), 1.0e-3);
                rv_way = g1 / l;
                riv_fall = max(mix(a.z - b.z, b.z - e.z, t), 0.0) / l;
            }
        }
    }
    if (sw > 0.0) { return vec3<f32>(o.x, sy / sw, sh / sw); }
    return o;
}
// The land's small shapes: hummocks, hollows and low banks between one and ten metres across, stronger in some places than in others.
// above: height over the sea, or three times the height over a lake or river. They die out under water and at the edge of lakes and
// rivers; on a beach they stay low and make the waterline wander
// Far off they are smaller than a pixel: whoever looks from there says so in land_px (metres a pixel covers) and they fade
var<private> land_px: f32 = 0.0;
fn bumps(p: vec2<f32>, above: f32, by: f32) -> f32 {
    let bp = pv(P_BUMPS);
    if (land_px >= 3.5 || bp <= 0.0) { return 0.0; }
    let sea = mix(0.30 * smoothstep(-7.0, -2.0, above), 1.0, smoothstep(1.0, 5.0, above));
    let k = bp * mix(sea, smoothstep(1.5, 7.0, above), min(by * 4.0, 1.0)) * (1.0 - smoothstep(1.2, 3.5, land_px));
    if (k <= 0.0) { return 0.0; }
    let m = 0.35 + 1.05 * vnoise(p * 0.017 + vec2<f32>(31.0, 77.0));
    let a = vnoise(vec2<f32>(0.8 * p.x - 0.6 * p.y, 0.6 * p.x + 0.8 * p.y) * 0.113 + vec2<f32>(9.0, 4.0));
    let b = vnoise(vec2<f32>(0.96 * p.x + 0.28 * p.y, 0.96 * p.y - 0.28 * p.x) * 0.29 + vec2<f32>(3.0, 61.0));
    var c = 0.5;
    if (land_px <= 0.9) {
        c = vnoise(vec2<f32>(0.5 * p.x - 0.866 * p.y, 0.866 * p.x + 0.5 * p.y) * 0.81 + vec2<f32>(47.0, 8.0));
    }
    return k * m * ((a - 0.5) * 0.74 + (b - 0.5) * 0.40 + (c - 0.5) * 0.15);
}
fn terrain_h(p: vec2<f32>) -> f32 {
    var h = raw_land(p);
    water_y = 0.0;
    above_w = h;
    fresh = 0.0;
    riv_q = vec4<f32>(0.0);
    riv_fall = 0.0;
    var lk = NO_LAKE;
    if (h > -8.0) {
        let c = vec2<i32>(floor(p / LW_D - 0.5));
        lk = max(max(lw_lake(c), lw_lake(c + vec2<i32>(1, 0))), max(lw_lake(c + vec2<i32>(0, 1)), lw_lake(c + vec2<i32>(1, 1))));
        if (lk > 0.5) {
            // waves have worn its shore flat
            let a = h - lk;
            h = lk + a * mix(0.35, 1.0, smoothstep(0.0, 7.0, abs(a)));
            fresh = 1.0 - smoothstep(1.5, 14.0, h - lk);
            above_w = mix(h, (h - lk) * 3.0, fresh);
            if (h < lk + 1.5) { water_y = lk; }
        }
    }
    let rv = min(pv(P_RIVERS), 1.0);
    if (rv > 0.001 && h > -8.0) {
        let r = river_at(p);
        let hw = r.z;
        let reach = 26.0 + 1.3 * hw;
        if (r.x < reach) {
            let w = r.y;
            let k = smoothstep(2.0, reach, r.x);
            let u = 1.0 + r.x / max(hw, 0.3);
            let y = select(w + r.x * 0.09, w - min(0.28 + 0.085 * hw, 4.2) * (1.0 - u * u), r.x < 0.0);
            // through high ground it cuts a gorge 60 m deep; where the mountain stands higher the gorge runs out into it
            var cut = (h - y) * (1.0 - k) * rv;
            if (cut > 60.0) { cut = 60.0 + 40.0 * (1.0 - exp(-(cut - 60.0) / 40.0)); }
            if (h < max(lk, 0.0)) { cut = max(cut, 0.0); }        // its bed goes on a little under the lake or the sea
            h -= cut;
            let by = (1.0 - k) * rv * smoothstep(0.0, 3.0, w);
            fresh = max(fresh, by);
            above_w = mix(above_w, (h - w) * 3.0, by);
            if (w > 0.05 && r.x < 5.0 && w > lk - 0.05) {
                water_y = w;
                riv_q = vec4<f32>(rv_mid, rv_way);
            }
        }
    }
    if (abs(h) < 12.0) {
        h = beach(h + (vnoise(p * 0.031 + vec2<f32>(12.0, 50.0)) - 0.5) * 2.6 * (1.0 - smoothstep(0.0, 8.0, abs(h))) * (1.0 - fresh));       // the waterline wanders
        water_y = beach(water_y);
        above_w = mix(h, above_w, min(fresh * 4.0, 1.0));
    }
    let small = bumps(p, above_w, fresh);
    above_w += small;
    return h + small;
}
// After rain rivers and lakes stand higher than the map says (weather.rs). Only for what is seen: what grows is placed by the usual level.
// The sea does not rise, and a river coming down to it rises less and less, so that its surface has no step in it
fn flood() {
    if (water_y > 1.0) {
        let up = g.wx.y * smoothstep(1.0, 3.0, water_y);
        water_y += up;
        above_w -= 3.0 * up;
    }
}
// the same height, for slopes: what was found at the point itself stays
fn terrain_g(p: vec2<f32>) -> f32 {
    let a = water_y;
    let b = above_w;
    let c = fresh;
    let d = riv_q;
    let e = riv_fall;
    let h = terrain_h(p);
    water_y = a;
    above_w = b;
    fresh = c;
    riv_q = d;
    riv_fall = e;
    return h;
}
// the surface one can stand or float on
fn land_h(p: vec2<f32>) -> f32 {
    let h = terrain_h(p);
    return max(h, water_y);
}
// climate at a ground point: x = temperature (0 cold .. 1 hot, falls with height), y = moisture (0 desert .. 1 wet, a little more by the water).
// Everything that makes a biome (ground materials, tree density, species) reads this one function.
var<private> lw_cov: vec4<u32>;            // the trees that grow here, 4 bits each
var<private> lw_wood: f32 = 0.0;           // how much of the ground they cover
fn lw_air(p: vec2<f32>) -> vec4<f32> {     // temperature at the level of the sea, half the swing of the year, rain (mm), share of it in summer
    let q = p / 512.0 - 0.5;
    let i = floor(q);
    let f = q - i;
    let c = vec2<i32>(i);
    let m = vec2<i32>(511);
    let a = unpack4x8unorm(textureLoad(lw_m, c & m, 2, 0).r);
    let b = unpack4x8unorm(textureLoad(lw_m, (c + vec2<i32>(1, 0)) & m, 2, 0).r);
    let d = unpack4x8unorm(textureLoad(lw_m, (c + vec2<i32>(0, 1)) & m, 2, 0).r);
    let e = unpack4x8unorm(textureLoad(lw_m, (c + vec2<i32>(1, 1)) & m, 2, 0).r);
    let v = mix(mix(a, b, f.x), mix(d, e, f.x), f.y);
    return vec4<f32>(v.x * 80.0 - 40.0, v.y * 40.0, v.z * v.z * 5000.0, v.w);
}
const LAPSE: f32 = 0.0065;
var<private> lw_ln: vec2<f32>;             // tree line and snow line of the place that is looked at: set with lw_lines
// where it gets too cold for trees, and where snow stays all year
fn lw_lines(p: vec2<f32>) -> vec2<f32> {
    let a = lw_air(p);
    let stays = a.x + 0.5 * a.y - 0.5;
    // in winter it comes down to where the season freezes, three weeks behind the sun
    let now = a.x + a.y * cos((g.year.x - 222.0) * 0.0172142) - 1.0;
    return max(vec2<f32>((a.x + 0.9 * a.y - 9.0) / LAPSE + (pv(P_TREE_LINE) - 330.0), min(stays, now) / LAPSE + (pv(P_SNOW_LINE) - 620.0) - g.year.w), vec2<f32>(-500.0));
}
fn climate(p: vec2<f32>, y: f32) -> vec2<f32> {
    // the cells of the map are 512 m wide: their borders are frayed
    let w = p + (vec2<f32>(vnoise(p * 0.0019 + vec2<f32>(7.0, 133.0)), vnoise(p * 0.0019 + vec2<f32>(61.0, 21.0))) - 0.5) * 560.0;
    let a = lw_air(w);
    let k = w + (vec2<f32>(vnoise(p * 0.011 + vec2<f32>(17.0, 3.0)), vnoise(p * 0.011 + vec2<f32>(6.0, 41.0))) - 0.5) * 420.0;
    lw_cov = textureLoad(lw_m, vec2<i32>(floor(k / 512.0)) & vec2<i32>(511), 0, 0);
    let lo = lw_cov & vec4<u32>(0x0f0f0f0fu);
    let hi = (lw_cov >> vec4<u32>(4u)) & vec4<u32>(0x0f0f0f0fu);
    let s = ((lo + hi) * 0x01010101u) >> vec4<u32>(24u);
    lw_wood = min(f32(s.x + s.y + s.z + s.w) / 15.0, 1.0);
    let t = a.x - LAPSE * max(y, 0.0);
    let dry = clamp(420.0 * exp(0.052 * t), 120.0, 2200.0);        // what could dry up in a year
    let m = 1.0 - exp(-0.95 * a.z / dry) + 0.10 * (1.0 - smoothstep(0.0, 40.0, y));
    return clamp(vec2<f32>((t + 8.0) / 34.0 + pv(P_TEMPERATURE), m + pv(P_MOISTURE)), vec2<f32>(0.0), vec2<f32>(1.0));
}
// woods and clearings: wetter land carries more forest
// ---- one tree in 32 bits: variant 4, size 7, turn 12, tint 9
fn i_var(w: u32) -> u32 { return w & 15u; }
fn i_scale(w: u32) -> f32 { return 0.40 + f32((w >> 4u) & 127u) / 127.0 * 1.15; }
fn inst_word(variant: u32, h2: u32) -> u32 {
    return variant | ((h2 & 127u) << 4u) | (((h2 >> 8u) & 4095u) << 11u) | (((h2 >> 20u) & 511u) << 23u);
}
// how well a species does in a climate (x temperature, y moisture)
fn species_w(sp: f32, cl: vec2<f32>) -> f32 {
    if (sp < -0.5) { return 0.0; }
    if (sp > 99.0) {
        // a species of the library: as much as the life of the world (worldsim/src/life.rs) has put here. climate() has read it
        let i = u32(sp - 99.5);
        return f32((lw_cov[i >> 3u] >> ((i & 7u) * 4u)) & 15u) / 15.0;
    }
    let warm = smoothstep(0.30, 0.48, cl.x);
    let hot = smoothstep(0.50, 0.68, cl.x);
    let dryk = 1.0 - smoothstep(0.34, 0.50, cl.y);
    let s = i32(sp + 0.5);
    if (s == 0) { return warm * (1.0 - dryk); }                      // oak
    if (s == 1) { return warm * (1.0 - dryk) * 0.6; }                // beech
    if (s == 2) { return (1.0 - dryk) * (0.22 + 0.5 * (1.0 - warm)); }   // birch
    if (s == 3) { return (1.0 - warm) * (1.0 - dryk) * 1.3; }        // spruce
    if (s == 4) { return (1.0 - warm) * 0.6 + dryk * (1.0 - hot) * 0.5; }   // pine
    if (s == 5) { return dryk * hot * 1.3; }                         // acacia
    if (s == 6) { return 0.025 + dryk * 0.05; }                      // dead snag
    if (s == 8) { return smoothstep(0.22, 0.40, cl.x) * (1.0 - hot) * (1.0 - dryk) * 0.40; }   // maple
    return 0.07 + dryk * 0.45;                                       // shrub
}
// Which variant grows at a place: a weighted draw over the loaded variants by how their species like the climate.
// Species grow in stands (each has its own slow noise, so there are oak woods, birch groves and mixed ground between them),
// shrubs and birch pioneer the edges of a wood and the ground near the tree line, old woods keep their big trees inside.
//   interior: 0 at the rim of a wood or for a lone tree, 1 deep inside; high: 0 low down, 1 at the tree line
fn eco_w(i: u32, cl: vec2<f32>, tp: vec2<f32>, interior: f32, high: f32) -> f32 {
    let sp = g.vcol[i].w;
    var sw = species_w(sp, cl);
    if (sw <= 0.0) { return 0.0; }
    let s = i32(sp + 0.5);
    let stand = vnoise(tp * 0.0045 + vec2<f32>(f32(s) * 37.3, f32(s) * 11.9));
    sw *= 0.15 + 2.2 * smoothstep(0.35, 0.72, stand);
    if (s == 7) { sw *= 1.0 + 5.0 * (1.0 - interior) + 6.0 * high; }          // shrub
    else if (s == 2) { sw *= 1.0 + 1.5 * (1.0 - interior); }                   // birch
    else if (s == 6) { sw *= 1.0 + 1.5 * high; }                               // snag
    else if (s == 0 || s == 1 || s == 8) { sw *= (0.45 + 0.75 * interior) * (1.0 - 0.8 * high); }
    // trees that grew up in the wood stand inside it, young ones at its rim and in the open (the order of treegen's VARIANTS)
    if (i == 14u) { sw *= 1.7 * interior; }
    else if (i == 13u || i == 15u) { sw *= 1.3 - 0.95 * interior; }
    return sw;
}
// The same for the kinds that the life of the world has grown here (grove.rs): first the kind, as common as the map says, in stands; then
// the model whose age fits the size wanted, and the scale that makes up the rest. x: variant, y: scale code 0..1, z: height in metres
fn pick_kind(h: u32, cl: vec2<f32>, tp: vec2<f32>, size: f32) -> vec3<f32> {
    var ws: array<f32, 16>;
    var tot = 0.0;
    for (var i = 0u; i < 16u; i++) {
        ws[i] = 0.0;
        if (!v_is(i, VF_FIRST)) { continue; }
        let sw = species_w(g.vcol[i].w, cl);
        if (sw <= 0.0) { continue; }
        let sp = g.vcol[i].w;
        ws[i] = sw * (0.25 + 1.9 * smoothstep(0.35, 0.70, vnoise(tp * 0.0060 + vec2<f32>(sp * 37.3, sp * 11.9))));
        tot += ws[i];
    }
    var first = 0u;
    var x = f32(h & 0xffffu) / 65536.0 * tot;
    for (var i = 0u; i < 16u; i++) {
        if (ws[i] <= 0.0) { continue; }
        first = i;
        x -= ws[i];
        if (x <= 0.0) { break; }
    }
    let want = g.vfx[first].w * (0.09 + 0.91 * size);
    var best = first;
    var far = 1.0e9;
    for (var i = first; i < 16u; i++) {
        if (g.vcol[i].w != g.vcol[first].w) { break; }
        let d = abs(log(want / g.vfx[i].z));
        if (d < far) { far = d; best = i; }
    }
    let sc = clamp(want / g.vfx[best].z, 0.42, 1.40);
    return vec3<f32>(f32(best), (sc - 0.40) / 1.15, sc * g.vfx[best].z);
}
fn pick_variant(h: u32, cl: vec2<f32>, tp: vec2<f32>, interior: f32, high: f32) -> u32 {
    var tot = 0.0;
    var n = 0u;
    for (var i = 0u; i < 16u; i++) {
        tot += eco_w(i, cl, tp, interior, high);
        if (g.vcol[i].w > -0.5) { n = i + 1u; }
    }
    if (tot < 1.0e-4) { return h % max(n, 1u); }
    var x = f32(h & 0xffffu) / 65536.0 * tot;
    var last = 0u;
    for (var i = 0u; i < 16u; i++) {
        let sw = eco_w(i, cl, tp, interior, high);
        if (sw <= 0.0) { continue; }
        last = i;
        x -= sw;
        if (x <= 0.0) { return i; }
    }
    return last;
}
// the mean leaf colour of the forest that grows in a climate (what a crown-sized pixel of it looks like before lighting)
fn mean_leaf(cl: vec2<f32>) -> vec3<f32> {
    var tot = 0.0;
    var c = vec3<f32>(0.0);
    for (var i = 0u; i < 16u; i++) {
        let sw = species_w(g.vcol[i].w, cl) * select(1.0, 0.0, v_is(i, VF_WORLD) && !v_is(i, VF_FIRST));
        if (sw > 0.0) { lg_v = i; }
        c += g.vcol[i].rgb * sw;
        tot += sw;
    }
    if (tot < 1.0e-4) { return g.vcol[0].rgb; }
    return c / tot;
}
fn forest_mask(p: vec2<f32>, moist: f32) -> f32 {
    let n = fbm(p * 0.0014 + vec2<f32>(51.0, 13.0), 3);
    let lo = 0.78 - 0.62 * lw_wood + (0.5 - pv(P_FOREST_COVER)) * 0.5;       // climate() has read how much wood there is
    let m = smoothstep(lo, lo + 0.15, n) * smoothstep(0.0, 0.10, lw_wood);
    let fine = vnoise(p * 0.02);
    return m * (0.75 + 0.25 * fine);
}
// tree density at a ground point of height y and slope: the one rule the instances, the canopy maps and the far shading share.
// No trees in the desert, scattered ones on the dry savanna, full forest where it is wet enough.
fn tree_dens_c(p: vec2<f32>, y: f32, slope: f32, cl: vec2<f32>) -> f32 {
    let tl = lw_lines(p).x;
    let wet = smoothstep(0.17, 0.27, cl.y) * mix(0.22, 1.0, smoothstep(0.30, 0.50, cl.y));
    return forest_mask(p, cl.y) * wet * (1.0 - smoothstep(0.30, 0.55, slope)) * (1.0 - smoothstep(tl - 70.0, tl, y)) * step(1.8, above_w);
}
fn tree_dens(p: vec2<f32>, y: f32, slope: f32) -> f32 {
    return tree_dens_c(p, y, slope, climate(p, y));
}
// ---- the tree of one 6 m cell, the single rule the instances and the canopy maps share
fn cell_tree_pos(cx: i32, cz: i32, key: u32) -> vec2<f32> {
    let h0 = hash_u(key * 3u + 1u);
    return vec2<f32>((f32(cx) + 0.1 + 0.8 * f32(h0 & 0xffffu) / 65535.0) * CELL, (f32(cz) + 0.1 + 0.8 * f32(h0 >> 16u) / 65535.0) * CELL);
}
// A wood is a patchwork of stands of different age: where a storm or a fall opened the canopy everything starts again at once, so the
// trees of one patch are of an age. x = how old the patch is (0 just fallen, 1 old growth), y = a number of its own. The patches are
// about 50 m wide; `r` (per tree, 0..1) frays their borders.
fn stand(tp: vec2<f32>, r: vec2<f32>) -> vec2<f32> {
    let q = (tp + (r - 0.5) * 14.0) / 52.0 + 3.0 * vec2<f32>(vnoise(tp * 0.004 + vec2<f32>(7.0, 91.0)), vnoise(tp * 0.004 + vec2<f32>(63.0, 5.0)));
    let c = floor(q);
    var best = 1.0e9;
    var hb = 0u;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let cc = vec2<i32>(c) + vec2<i32>(i, j);
            let h = hash_u((u32(cc.x) * 0x9E3779B1u) ^ (u32(cc.y) * 0x85EBCA6Bu) ^ 0x51ED270Bu);
            let d = vec2<f32>(cc) + vec2<f32>(f32(h & 0xffffu), f32(h >> 16u)) / 65535.0 - q;
            let dd = dot(d, d);
            if (dd < best) { best = dd; hb = h; }
        }
    }
    let h2 = hash_u(hb + 17u);
    // the years go by (g.wx.z): each patch grows older until a storm takes it, and it starts again
    return vec2<f32>(fract(f32(h2 & 0xffffu) / 65536.0 + g.wx.z / STAND_LIFE), f32(h2 >> 16u) / 65535.0);
}
const STAND_LIFE: f32 = 260.0;
// What people built there (towns.rs: pack): how far the edge of the nearest street or path is, less than 0 on it and a little frayed (x), how
// far the wall of the nearest house (y), both only close by; whether that way is a street (z).
// A texel of the list: [from, to or the way a house runs, half a way's width * 256 | what a way is << 16 (or half a house), 0 way / 1 house].
// In each square the ways stand first. What a way is (towns.rs: dressing): bits 0-1 its surface (0 earth, 1 gravel, 2 cobbles, 3 setts and
// flags), 4 coal lies there, 8 straw, 16 only a patch of ground and no street, 64 the ground of the city, which has its own; of a street, bits 8..15 how well off those along it are
fn built_at(k: u32) -> vec4<u32> { return textureLoad(lw_m, vec2<i32>(i32(k & 511u), i32((k >> 9u) & 511u)), 3 + i32(k >> 18u), 0); }
fn built(xz: vec2<f32>) -> vec3<f32> {
    var o = vec3<f32>(1.0e3, 1.0e3, 0.0);
    let c = floor(xz * (1.0 / 512.0));
    let first = textureLoad(lw_m, vec2<i32>(c) & vec2<i32>(511), 2, 0).z;
    if (first == 0u) { return o; }
    let q = xz - c * 512.0;
    let k = min(u32(q.y * (1.0 / 32.0)), 15u) * 16u + min(u32(q.x * (1.0 / 32.0)), 15u);
    let four = built_at(first + (k >> 2u));
    let l = four[k & 3u];
    var fray = 1.0;
    for (var i = 0u; i < (l & 255u); i++) {
        let t = built_at((l >> 8u) + i);
        let a = unpack2x16snorm(t.x) * 1024.0;
        let b = unpack2x16snorm(t.y);
        if (t.w == 0u) {
            if ((t.z & (16u << 16u)) != 0u) { continue; }       // a patch of straw or coal is no way
            let d = b * 1024.0 - a;
            let w = f32(t.z & 0xffffu) * (1.0 / 256.0);
            let e = length(q - a - d * clamp(dot(q - a, d) / max(dot(d, d), 1.0e-6), 0.0, 1.0)) - w;
            if (e < o.x) {
                o.x = e;
                o.z = select(0.0, 1.0, w > 2.0);
                fray = select(1.0, 0.15, ((t.z >> 16u) & 3u) >= 2u);       // stone ends where it was laid
            }
        } else if (t.w == 1u) {
            let m = q - a;
            let e = abs(vec2<f32>(dot(m, b), dot(m, vec2<f32>(-b.y, b.x)))) - vec2<f32>(f32(t.z & 0xffffu), f32(t.z >> 16u)) * (1.0 / 256.0);
            o.y = min(o.y, length(max(e, vec2<f32>(0.0))) + min(max(e.x, e.y), 0.0));
        }
    }
    if (o.x < 6.0) { o.x += ((vnoise(xz * 0.55) - 0.5) * 0.7 + (vnoise(xz * 2.3 + 40.0) - 0.5) * 0.3) * fray; }
    return o;
}
// How the ground is worn by those who live by it, from the YARD patches (towns.rs: dressing) and the verges of the streets among them:
// x = how much of the grass is gone, y = how tall what is left stands (1 as in the open), z = how dry it looks (less than 0: greener, watered)
fn yard_ground(xz: vec2<f32>) -> vec3<f32> {
    var o = vec3<f32>(0.0, 1.0, 0.0);
    let c = floor(xz * (1.0 / 512.0));
    let first = textureLoad(lw_m, vec2<i32>(c) & vec2<i32>(511), 2, 0).z;
    if (first == 0u) { return o; }
    let q = xz - c * 512.0;
    let k = min(u32(q.y * (1.0 / 32.0)), 15u) * 16u + min(u32(q.x * (1.0 / 32.0)), 15u);
    let four = built_at(first + (k >> 2u));
    let l = four[k & 3u];
    var inside = 0.0;          // in somebody's yard
    var town = 0.0;            // within a few steps of one
    var level = 0.0;
    var door = 1.0e3;
    var way = 1.0e3;
    for (var i = 0u; i < (l & 255u); i++) {
        let t = built_at((l >> 8u) + i);
        if (t.w != 0u) { break; }
        let a = unpack2x16snorm(t.x) * 1024.0;
        let d = unpack2x16snorm(t.y) * 1024.0 - a;
        let what = t.z >> 16u;
        let half = f32(t.z & 0xffffu) * (1.0 / 256.0);
        let m = q - a;
        let e = length(m - d * clamp(dot(m, d) / max(dot(d, d), 1.0e-6), 0.0, 1.0)) - half;
        if ((what & 64u) != 0u) { continue; }
        if ((what & 32u) != 0u) {
            let here = 1.0 - smoothstep(-1.2, 0.6, e);
            if (here > inside) { inside = here; level = f32(what >> 8u) * (1.0 / 255.0); }
            town = max(town, 1.0 - smoothstep(2.0, 6.0, e));
            door = min(door, length(m));
        } else if ((what & 16u) == 0u && half > 1.5) {
            way = min(way, e);
        }
    }
    if (town <= 0.0) { return o; }
    let day = g.year.x;
    let summer = smoothstep(150.0, 210.0, day) * (1.0 - smoothstep(250.0, 290.0, day));
    let mud = max(1.0 - smoothstep(60.0, 130.0, day), smoothstep(280.0, 330.0, day));
    let n = 0.65 * vnoise(xz * 0.45 + 3.0) + 0.35 * vnoise(xz * 1.7 + 71.0);
    let broad = vnoise(xz * 0.17 + 19.0);
    if (inside > 0.0) {
        if (level > 0.62) {
            // the well off keep it mown and watered
            o = vec3<f32>(0.0, mix(1.0, 0.3, inside), -0.6 * inside);
        } else {
            let least = 0.44 + 0.4 * level - 0.09 * mud;
            o.x = smoothstep(least - 0.06, least + 0.18, n) * inside;
            o.y = mix(1.0, 0.45 + 0.5 * level, inside);
            o.z = ((0.62 - level) * 1.3 + summer * 0.6 * broad) * inside;
        }
        // before the door it is trodden bare
        let far = 0.9 + 1.4 * (1.0 - level);
        o.x = max(o.x, 1.0 - smoothstep(far * 0.3, far * 1.2, door + (n - 0.5) * 1.4));
    }
    // the edge of a street among houses: trodden and run over
    let verge = (1.0 - smoothstep(0.5, 2.2, way + (broad - 0.5) * 1.6)) * step(-0.2, way) * town;
    if (verge > 0.0) {
        o.x = max(o.x, verge * smoothstep(0.34 - 0.08 * mud, 0.62, n) * 0.9);
        o.y = min(o.y, mix(1.0, 0.45, verge));
        o.z = max(o.z, verge * (0.4 + 0.4 * summer));
    }
    return o;
}
// The ways at a place, for drawing the ground itself (town_ground in ground.wgsl): the nearest street or road, and what lies over it
struct Way {
    e: f32,          // how far its edge is, less than 0 on it (1000: none near)
    e2: f32,         // the same for the next one: both under 0 where two cross
    lat: f32,        // how far to one side of its middle
    along: f32,      // how far along it
    half: f32,       // half its width
    dir: vec2<f32>,  // which way it runs
    what: u32,       // as above
    trod: f32,       // how far the edge of the nearest worn way to a door is
    coal: f32,       // 0..1
    straw: f32,
}
fn way_at(xz: vec2<f32>) -> Way {
    var o = Way(1.0e3, 1.0e3, 0.0, 0.0, 1.0, vec2<f32>(1.0, 0.0), 0u, 1.0e3, 0.0, 0.0);
    let c = floor(xz * (1.0 / 512.0));
    let first = textureLoad(lw_m, vec2<i32>(c) & vec2<i32>(511), 2, 0).z;
    if (first == 0u) { return o; }
    let q = xz - c * 512.0;
    let k = min(u32(q.y * (1.0 / 32.0)), 15u) * 16u + min(u32(q.x * (1.0 / 32.0)), 15u);
    let four = built_at(first + (k >> 2u));
    let l = four[k & 3u];
    for (var i = 0u; i < (l & 255u); i++) {
        let t = built_at((l >> 8u) + i);
        if (t.w != 0u) { break; }
        let a = unpack2x16snorm(t.x) * 1024.0;
        let d = unpack2x16snorm(t.y) * 1024.0 - a;
        let what = t.z >> 16u;
        let half = f32(t.z & 0xffffu) * (1.0 / 256.0);
        let m = q - a;
        let e = length(m - d * clamp(dot(m, d) / max(dot(d, d), 1.0e-6), 0.0, 1.0)) - half;
        if ((what & 4u) != 0u) { o.coal = max(o.coal, 1.0 - smoothstep(-1.5, 3.0, e)); }
        if ((what & 8u) != 0u) { o.straw = max(o.straw, 1.0 - smoothstep(-1.2, 0.8, e)); }
        if ((what & (16u | 64u)) != 0u) { continue; }
        if (half < 1.0) { o.trod = min(o.trod, e); continue; }
        if (e < o.e) {
            o.e2 = o.e;
            o.e = e;
            // (one direction for both halves of a street, however its pieces run)
            var u = d / max(length(d), 1.0e-3);
            if (u.x < 0.0 || (u.x == 0.0 && u.y < 0.0)) { u = -u; }
            o.dir = u;
            o.lat = dot(m, vec2<f32>(-u.y, u.x));
            o.along = dot(xz - floor(xz * (1.0 / 1024.0)) * 1024.0, u);
            o.half = half;
            o.what = what;
        } else {
            o.e2 = min(o.e2, e);
        }
    }
    return o;
}
// what grows on a field, and what goes round it: country.rs has the same numbers
const CROP_PASTURE: u32 = 0u;
const CROP_WHEAT: u32 = 1u;
const CROP_PLOUGHED: u32 = 2u;
const CROP_GREENS: u32 = 3u;
const CROP_HAY: u32 = 4u;
const CROP_ORCHARD: u32 = 5u;
const CROP_GLADE: u32 = 6u;
const EDGE_HEDGE: u32 = 1u;
// the field here (country.rs): how far from its edge (less than 0 inside), what grows and what goes round it (crop + 8 * edge),
// and the place along and across it. 1000 where there is none
fn field_at(xz: vec2<f32>) -> vec4<f32> {
    var o = vec4<f32>(1.0e3, 0.0, 0.0, 0.0);
    let c = floor(xz * (1.0 / 512.0));
    let first = textureLoad(lw_m, vec2<i32>(c) & vec2<i32>(511), 2, 0).z;
    if (first == 0u) { return o; }
    let q = xz - c * 512.0;
    let k = min(u32(q.y * (1.0 / 32.0)), 15u) * 16u + min(u32(q.x * (1.0 / 32.0)), 15u);
    let four = built_at(first + (k >> 2u));
    let l = four[k & 3u];
    for (var i = 0u; i < (l & 255u); i++) {
        let t = built_at((l >> 8u) + i);
        if (t.w < 2u) { continue; }
        let m = q - unpack2x16snorm(t.x) * 1024.0;
        let b = unpack2x16snorm(t.y);
        let at = vec2<f32>(dot(m, b), dot(m, vec2<f32>(-b.y, b.x)));
        let e = abs(at) - vec2<f32>(f32(t.z & 0xffffu), f32(t.z >> 16u)) * (1.0 / 256.0);
        let far = length(max(e, vec2<f32>(0.0))) + min(max(e.x, e.y), 0.0);
        if (far < o.x) { o = vec4<f32>(far, f32(t.w - 2u), at); }
    }
    return o;
}
struct TreeC { ok: bool, y: f32, w: u32 }
fn cell_tree(tp: vec2<f32>, key: u32) -> TreeC {
    var o = TreeC(false, 0.0, 0u);
    let y = terrain_h(tp);
    if (above_w < 1.5) { return o; }
    let e = 3.0;
    let sx = terrain_g(tp + vec2<f32>(e, 0.0)) - y;
    let sz = terrain_g(tp + vec2<f32>(0.0, e)) - y;
    let slope = length(vec2<f32>(sx, sz)) / e;
    if (slope > 0.55) { return o; }
    let h1 = hash_u(key * 3u + 2u);
    let h2 = hash_u(key * 3u + 3u);
    let cm = climate(tp, y);
    let wood = tree_dens_c(tp, y, slope, cm);
    let tl = lw_lines(tp).x;
    let high = smoothstep(tl - 150.0, tl - 20.0, y);
    // woods thin out at their rim and near the tree line instead of stopping at a line; open country keeps a few lone trees and
    // clumps of scrub, more of them where it is wet
    let rim = smoothstep(0.0, 0.5, wood);
    let clump = smoothstep(0.62, 0.80, vnoise(tp * 0.013 + vec2<f32>(81.0, 23.0)));
    let lone = (0.004 + 0.05 * clump) * smoothstep(0.20, 0.45, cm.y) * (1.0 - smoothstep(0.30, 0.50, slope)) * (1.0 - smoothstep(tl - 40.0, tl + 30.0, y)) * step(1.8, above_w);
    let interior = smoothstep(0.35, 0.85, wood);
    // inside a wood the patch decides how many stand and how big: a fresh gap is nearly empty, a thicket of young trees is as dense as
    // the cells allow, and under old growth half the places are taken by a few big trees that shade out the rest
    let st = stand(tp, vec2<f32>(f32((h2 >> 7u) & 255u), f32((h2 >> 15u) & 255u)) / 255.0);
    let pa = st.x;
    let crowd = mix(mix(0.10, 1.0, smoothstep(0.07, 0.16, pa)), 0.50, smoothstep(0.35, 0.75, pa));
    var dens = max(wood * mix(0.45, 1.0, rim) * (1.0 - 0.55 * high) * mix(1.0, crowd, interior * pv(P_STANDS)), lone);
    // no wood on a field; along a hedge or a wall a tree stands here and there
    let fd = field_at(tp);
    if (fd.x < 0.8) { return o; }
    if (fd.x < 4.0) { dens = select(0.05, 0.22, (u32(fd.y) >> 3u) == EDGE_HEDGE); }
    if (f32(h1 & 0xffffu) / 65535.0 > dens) { return o; }
    // not on a street nor in a house; around houses fewer are left standing
    let bu = built(tp);
    if (bu.x < 1.3 || bu.y < 3.5 || f32((h2 >> 12u) & 255u) / 255.0 > mix(0.30, 1.0, smoothstep(5.0, 16.0, bu.y))) { return o; }
    // size: old trees inside a wood, young ones at its rim, stunted ones high up and where it is dry
    let age = f32(h2 & 127u) / 127.0;
    let vig = (1.0 - 0.45 * high) * mix(0.70, 1.0, smoothstep(0.25, 0.55, cm.y));
    let even = select(0.42 + 0.58 * age, 0.06 + 1.4 * age, age < 0.16);
    // the trees of a patch are of a size, with a spread; under old growth one in five is a young one waiting for a gap
    let grown = smoothstep(0.05, 0.80, pa);
    var patchy = 0.04 + 0.96 * grown * grown * (3.0 - 2.0 * grown) * (0.82 + 0.18 * age) + (age - 0.5) * 0.14;
    if (pa > 0.55 && age < 0.20) { patchy = 0.05 + age; }
    let size = clamp(mix(0.10 + 0.55 * age, mix(even, patchy, pv(P_STANDS)), interior) * vig, 0.0, 1.0);
    if (bu.y < 3.0 + 8.0 * size) { return o; }         // a crown needs to clear the roof
    var variant = 0u;
    var code = size;
    if (v_is(0u, VF_WORLD)) {
        let k = pick_kind(h1 >> 16u, cm, tp, size);
        variant = u32(k.x);
        code = k.y;
        // a crown needs its place: where the trees are tall, fewer of them stand
        let room = 0.21 * k.z;
        if (f32(hash_u(h2 + 5u) & 0xffffu) / 65535.0 > clamp(36.0 * 2.7 / (3.1416 * room * room), 0.30, 1.0)) { return o; }
    } else {
        variant = pick_variant(h1 >> 16u, cm, tp, interior, high);
    }
    o.ok = true;
    o.y = y;
    o.w = variant | (u32(code * 127.0) << 4u) | (((h2 >> 8u) & 4095u) << 11u) | (((h2 >> 20u) & 511u) << 23u);
    return o;
}

// ---------------------------------------------------------------- atmosphere
// Plane-parallel air over a flat infinite world: Rayleigh air, Mie haze and a low ground fog, each thinning exponentially with height.
// One function gives both the sky and the aerial perspective on geometry, so the far land fades into exactly the sky behind it.
const BETA_R: vec3<f32> = vec3<f32>(5.8e-6, 13.5e-6, 33.1e-6);
const H_R: f32 = 8000.0;
const BETA_M: f32 = 8.0e-6;
const BETA_F: f32 = 4.0e-4;
const SUN_E: f32 = 20.0;
fn phi(x: f32) -> f32 {
    return phi_l2(x);
}
fn phi_l2(x: f32) -> f32 {
    if (x < 1e-3) { return 1.0 - 0.5 * x; }
    return (1.0 - exp2(-x * 1.44269504)) / x;
}
// integral of exp(-y / h) along a segment of length l between heights ya and yb
fn dens_int_inv(ya: f32, yb: f32, l: f32, inv_h: f32) -> f32 {
    let lo = max(min(ya, yb), 0.0);
    return l * exp2(-lo * (inv_h * 1.44269504)) * phi_l2(abs(yb - ya) * inv_h);
}
fn dens_int(ya: f32, yb: f32, l: f32, h: f32) -> f32 {
    return dens_int_inv(ya, yb, l, 1.0 / h);
}
fn airmass(sy: f32) -> f32 {
    if (sy < 0.0) { return 38.0 * exp2(-sy * (30.0 * 1.44269504)); }
    let z = degrees(acos(clamp(sy, 0.0, 1.0)));
    return 1.0 / (sy + 0.50572 * pow(96.07995 - z, -1.6364));
}
// sunlight reaching height y
fn sun_trans(y: f32) -> vec3<f32> {
    let yy = max(y, 0.0);
    let am = g.atmo0.x;
    let od = g.atmo2.xyz * exp2(-yy * (1.44269504 / H_R)) + vec3<f32>(g.atmo0.y * exp2(-yy * (g.atmo0.z * 1.44269504)));
    // the ozone high above takes orange and green out of a low sun (params.rs has the same line)
    return exp2((-od * am - g.atmo1.xyz) * 1.44269504);
}
struct Atmo { ins: vec3<f32>, tr: vec3<f32> }
fn air_scatter(y0: f32, d: vec3<f32>, tmax: f32, n: i32) -> Atmo {
    var o: Atmo;
    o.tr = vec3<f32>(1.0);
    o.ins = vec3<f32>(0.0);
    if (tmax <= 0.0) { return o; }
    let cs = dot(d, g.sun.xyz);
    let pr = 0.0597 * (1.0 + cs * cs);
    let gm = 0.76;
    let g_den = 1.0 + gm * gm - 2.0 * gm * cs;
    let pm = (1.0 - gm * gm) / (4.0 * PI * g_den * sqrt(g_den));
    let pf = 0.6 * pm + 0.4 * 0.0796;   // fog: broader lobe
    let am = g.atmo0.x;
    let tr_m = g.atmo0.y;
    let inv_hm = g.atmo0.z;
    let inv_hf = g.atmo0.w;
    let ozone = g.atmo1.xyz;
    let e_sun = g.atmo1.w;
    let tr_r = g.atmo2.xyz;
    let air = g.atmo2.w;
    let haze = pv(P_HAZE);
    // morning haze: a low mist that stands over the ground while the sun is in the east, and is gone before noon
    let fog = pv(P_FOG) + 2.5 * min(pv(P_HOUR_COLOUR), 1.0) * smoothstep(0.1, 0.6, g.sun.x) * smoothstep(-0.02, 0.10, g.sun.y) * (1.0 - smoothstep(0.40, 0.62, g.sun.y));
    let inv_hr = 1.0 / H_R;
    let inv_n = 1.0 / f32(n);
    var t0 = 0.0;
    for (var i = 1; i <= n; i++) {
        let f = f32(i) * inv_n;
        let t1 = tmax * f * f;
        let l = t1 - t0;
        let ya = y0 + d.y * t0;
        let yb = y0 + d.y * t1;
        let sr = BETA_R * (air * dens_int_inv(ya, yb, l, inv_hr));
        let sm = BETA_M * haze * dens_int_inv(ya, yb, l, inv_hm);
        var sf = 0.0;
        if (fog > 0.0) { sf = BETA_F * fog * dens_int_inv(ya, yb, l, inv_hf); }
        let tau = sr + vec3<f32>(sm * 1.1 + sf);
        let ys = max(mix(ya, yb, 0.3), 0.0);
        let od = tr_r * exp2(-ys * (inv_hr * 1.44269504)) + vec3<f32>(tr_m * exp2(-ys * (inv_hm * 1.44269504)));
        let str = exp2((-od * am - ozone) * 1.44269504);
        let src = e_sun * str * (sr * pr + vec3<f32>(sm * pm + sf * pf)) + g.ms.rgb * (sr + vec3<f32>(sm + sf));
        let e = exp2(-tau * 1.44269504);
        let phi_t = select((vec3<f32>(1.0) - e) / max(tau, vec3<f32>(1.0e-6)), vec3<f32>(1.0) - 0.5 * tau, tau < vec3<f32>(1.0e-3));
        o.ins += o.tr * src * phi_t;
        o.tr *= e;
        t0 = t1;
    }
    return o;
}
// the clear sky in direction d (no sun disc, no clouds)
fn sky_air(d: vec3<f32>, n: i32) -> vec3<f32> {
    let dy = max(d.y, 0.0);
    let horiz = vec3<f32>(d.x, dy, d.z);
    let h2 = dot(horiz, horiz);
    let dd = select(vec3<f32>(0.0, 1.0, 0.0), horiz * inverseSqrt(max(h2, 1.0e-12)), h2 > 1.0e-12);
    let top = 60000.0;
    let y0 = min(max(g.cam_pos.y, 0.0), top - 100.0);
    let tmax = min((top - y0) / max(dd.y, 1e-5), 4.0e6);
    return air_scatter(y0, dd, tmax, n).ins;
}
// aerial perspective on a surface seen at distance `dist` in direction d
fn fogged(col: vec3<f32>, dist: f32, d: vec3<f32>) -> vec3<f32> {
    let y0 = max(g.cam_pos.y, 0.0);
    var l = dist;
    if (d.y < -1e-5) { l = min(l, y0 / -d.y); }
    if (l <= 0.001) { return col; }
    let a = air_scatter(y0, d, l, 2);
    return col * a.tr + a.ins;
}

// ---------------------------------------------------------------- true 3D volumetric clouds & deep cloud shadows
const CLOUD_BASE: f32 = 1400.0;
const CLOUD_TOP: f32 = 4200.0;
const CLOUD_H: f32 = 2800.0;
const CLOUD_Y: f32 = 2600.0;
@group(0) @binding(192) var cloud_shape_t: texture_3d<f32>;
@group(0) @binding(193) var cloud_detail_t: texture_3d<f32>;
@group(0) @binding(194) var cloud_smp: sampler;

fn c_remap(v: f32, lo: f32, hi: f32, nlo: f32, nhi: f32) -> f32 {
    return nlo + clamp((v - lo) / max(hi - lo, 1e-5), 0.0, 1.0) * (nhi - nlo);
}
fn c_hg(cs: f32, g_: f32) -> f32 {
    let g2 = g_ * g_;
    let hd = max(1.0 + g2 - 2.0 * g_ * cs, 1e-3);
    return (1.0 - g2) / (4.0 * PI * hd * sqrt(hd));
}
fn c_phase(cs: f32) -> f32 {
    // Dual-lobe Henyey-Greenstein: dazzling silver lining forward + bright soft back-scatter
    return mix(c_hg(cs, -0.22), c_hg(cs, 0.72), 0.68) * 1.35 + 0.08;
}
fn c_slab_hits(o: vec3<f32>, d: vec3<f32>) -> vec2<f32> {
    if (abs(d.y) < 1e-4) {
        if (o.y >= CLOUD_BASE && o.y <= CLOUD_TOP) { return vec2<f32>(0.0, 48000.0); }
        return vec2<f32>(1.0, 0.0);
    }
    let t0 = (CLOUD_BASE - o.y) / d.y;
    let t1 = (CLOUD_TOP - o.y) / d.y;
    return vec2<f32>(max(min(t0, t1), 0.0), max(t0, t1));
}
// Shared base cloud shape evaluation using precomputed height/drift/uvw (reads ONLY bindings 192 & 194).
struct CloudP {
    cov: f32,
    vol: f32,
    inv_sc: f32,
    drift: vec2<f32>,
    d_drift: vec3<f32>,
    k: f32,
}
fn cloud_params(cov: f32) -> CloudP {
    let inv_sc = 1.0 / max(pv(P_CLOUD_SCALE), 0.25);
    let drift = vec2<f32>(0.82, 0.57) * (g.clouds.x * 14.0);
    let d_drift = vec3<f32>(drift.x * 0.00024, g.clouds.x * 0.004, drift.y * 0.00024);
    let vol = pv(P_CLOUD_VOL);
    let k = vol * 1.45;
    return CloudP(cov, vol, inv_sc, drift, d_drift, k);
}
// Returns unscaled [0, 1] base cloud shape density; callers multiply by cp.k as needed.
fn cloud_density_shape_uvw(h: f32, qxz: vec2<f32>, uvw: vec3<f32>, cov: f32) -> f32 {
    let bot = smoothstep(0.0, 0.14, h);
    if (bot <= 0.20) { return 0.0; }
    let max_top = 1.0 - smoothstep(0.4992, 0.96, h);
    if (bot * max_top <= 0.20) { return 0.0; }
    // Macro weather coverage map: billowing cumulus banks separated by crisp blue-sky breaks
    let macro_n = vnoise(qxz * 0.000055 + vec2<f32>(4.7, 9.3)) * 0.65 + vnoise(qxz * 0.00014 + vec2<f32>(19.2, 2.1)) * 0.35;
    let weather = clamp(cov * 1.18 + (macro_n - 0.5) * 0.85, 0.0, 1.0);
    if (weather <= 0.04) { return 0.0; }
    // Vertical cumulus/stratocumulus anvil profile: flat base, towering rounded tops
    let top_h = mix(0.42, 0.96, weather);
    let top = 1.0 - smoothstep(top_h * 0.52, top_h, h);
    let h_prof = bot * top;
    // base_shape <= h_prof, so c_remap(base_shape, thresh, 1.0, 0.0, 1.0) == 0 whenever h_prof <= thresh
    let thresh = mix(0.76, 0.20, weather);
    if (h_prof <= thresh) { return 0.0; }

    let sh = textureSampleLevel(cloud_shape_t, cloud_smp, uvw, 0.0);
    let low_f = sh.g * 0.625 + sh.b * 0.25 + sh.a * 0.125;
    let base_shape = c_remap(sh.r, -(1.0 - low_f) * 0.55, 1.0, 0.0, 1.0) * h_prof;
    return max(c_remap(base_shape, thresh, 1.0, 0.0, 1.0), 0.0);
}
fn cloud_density_shape_p(p: vec3<f32>, cp: CloudP) -> f32 {
    let h = (p.y - CLOUD_BASE) * (1.0 / CLOUD_H);
    if (h <= 0.0 || h >= 1.0) { return 0.0; }
    let qxz = (p.xz + cp.drift) * cp.inv_sc;
    let uvw = vec3<f32>(qxz.x * 0.000105, h * 0.82 + 0.05, qxz.y * 0.000105);
    return cloud_density_shape_uvw(h, qxz, uvw, cp.cov) * cp.k;
}
// Volumetric 3D base cloud shape density inside [CLOUD_BASE, CLOUD_TOP] (reads ONLY bindings 192 & 194).
fn cloud_density_shape(p: vec3<f32>) -> f32 {
    let cov = pv(P_CLOUD_COVER);
    if (cov < 0.004 || pv(P_CLOUD_VOL) < 0.004) { return 0.0; }
    return cloud_density_shape_p(p, cloud_params(cov));
}
fn cloud_density_full_uvw(h: f32, qxz: vec2<f32>, uvw: vec3<f32>, cp: CloudP) -> f32 {
    let d_norm = cloud_density_shape_uvw(h, qxz, uvw, cp.cov);
    if (d_norm <= 0.001) { return 0.0; }
    let det = textureSampleLevel(cloud_detail_t, cloud_smp, uvw * 4.6 + cp.d_drift, 0.0).rgb;
    let det_f = det.r * 0.625 + det.g * 0.25 + det.b * 0.125;
    let erode = mix(det_f, 1.0 - det_f, clamp(h * 1.4, 0.0, 1.0));
    return max(c_remap(d_norm, erode * 0.34 * (1.0 - d_norm * 0.45), 1.0, 0.0, 1.0) * cp.k, 0.0);
}
// High-detail 3D cloud density with 32^3 Worley erosion (used ONLY by full fs_cloud raymarch).
fn cloud_density_full(p: vec3<f32>) -> f32 {
    let cov = pv(P_CLOUD_COVER);
    if (cov < 0.004 || pv(P_CLOUD_VOL) < 0.004) { return 0.0; }
    let h = (p.y - CLOUD_BASE) * (1.0 / CLOUD_H);
    if (h <= 0.0 || h >= 1.0) { return 0.0; }
    let cp = cloud_params(cov);
    let qxz = (p.xz + cp.drift) * cp.inv_sc;
    let uvw = vec3<f32>(qxz.x * 0.000105, h * 0.82 + 0.05, qxz.y * 0.000105);
    return cloud_density_full_uvw(h, qxz, uvw, cp);
}
// Optical-depth volumetric cloud shadow cast by the 3D cumulus deck onto terrain, trees, water, mist & characters
fn cloud_shadow(wp: vec3<f32>) -> f32 {
    let k = pv(P_CLOUD_SHADOW);
    let cov = pv(P_CLOUD_COVER);
    if (k < 0.004 || cov < 0.004 || pv(P_CLOUD_VOL) < 0.004 || wp.y >= CLOUD_TOP || g.sun.y <= -0.01) { return 1.0; }
    let s = normalize(vec3<f32>(g.sun.x, max(g.sun.y, 0.09), g.sun.z));
    let span = c_slab_hits(wp, s);
    if (span.y <= span.x) { return 1.0; }
    let tmax = min(span.y, span.x + 12000.0);
    let dt = (tmax - span.x) * 0.2;
    let tau_scale = dt * (0.00145 * 2.1);
    let cp = cloud_params(cov);
    var tau = 0.0;
    for (var i = 0; i < 5; i++) {
        let p = wp + s * (span.x + (f32(i) + 0.5) * dt);
        tau += cloud_density_shape_p(p, cp);
        if (tau * tau_scale >= 2.66) { break; }
    }
    let tr = max(exp2(-tau * (tau_scale * 1.44269504)), 0.07);
    return mix(1.0, tr, k);
}
// Analytic zero-3D-texture cloud shadow matching the macro cumulus weather field (prevents AMD RDNA 3 hangs in far.wgsl / finf.wgsl)
fn cloud_shadow_far(wp: vec3<f32>) -> f32 {
    let k = pv(P_CLOUD_SHADOW);
    let cov = pv(P_CLOUD_COVER);
    let vol = pv(P_CLOUD_VOL);
    if (k < 0.004 || cov < 0.004 || vol < 0.004 || wp.y >= CLOUD_TOP || g.sun.y <= -0.01) { return 1.0; }
    let s = normalize(vec3<f32>(g.sun.x, max(g.sun.y, 0.09), g.sun.z));
    let t = max((CLOUD_BASE + CLOUD_H * 0.35 - wp.y) / max(s.y, 0.09), 0.0);
    let p = wp + s * t;
    let inv_sc = 1.0 / max(pv(P_CLOUD_SCALE), 0.25);
    let drift = vec2<f32>(0.82, 0.57) * (g.clouds.x * 14.0);
    let qxz = (p.xz + drift) * inv_sc;
    let macro_n = vnoise(qxz * 0.000055 + vec2<f32>(4.7, 9.3)) * 0.65 + vnoise(qxz * 0.00014 + vec2<f32>(19.2, 2.1)) * 0.35;
    let weather = clamp(cov * 1.18 + (macro_n - 0.5) * 0.85, 0.0, 1.0);
    let dens = smoothstep(0.28, 0.82, weather) * vol;
    let tr = max(exp2(-dens * (1.9 * 1.44269504)), 0.14);
    return mix(1.0, tr, k);
}
// Light march toward the sun for self-shadowing + Beer-Powder multiple scattering
fn cloud_light_tr_p(p: vec3<f32>, sun: vec3<f32>, steps: i32, cp: CloudP) -> f32 {
    // Callers guarantee p inside [CLOUD_BASE, CLOUD_TOP] and sun.y >= 0.02
    let len = clamp((CLOUD_TOP - p.y) / max(sun.y, 1.0e-4), 220.0, 2200.0);
    let inv_steps = 1.0 / f32(steps);
    let dt = len * inv_steps;
    var tau = 0.0;
    for (var i = 0; i < steps; i++) {
        let f = (f32(i) + 0.5) * inv_steps;
        let q = p + sun * (len * f * f * 1.1 + dt * 0.15);
        tau += cloud_density_shape_p(q, cp);
    }
    tau *= dt * 0.00155;
    // Dual-octave Beer-Powder approximation for glowing bright silver cumulus cores & rich dark bases
    let b1 = exp2(-tau * (1.35 * 1.44269504));
    let b2 = exp2(-tau * (0.35 * 1.44269504)) * 0.55;
    let powder = 1.0 - 0.55 * exp2(-tau * (2.2 * 1.44269504));
    return max(b1, b2) * powder;
}
fn cloud_light_tr(p: vec3<f32>, sun: vec3<f32>, steps: i32) -> f32 {
    let cov = pv(P_CLOUD_COVER);
    if (cov < 0.004 || pv(P_CLOUD_VOL) < 0.004) { return 1.0; }
    return cloud_light_tr_p(p, sun, steps, cloud_params(cov));
}
struct Cloud { col: vec3<f32>, a: f32, t: f32 }
// Full 3D volumetric raymarch (used by fs_cloud in cloud.wgsl)
fn cloud_layer(o: vec3<f32>, d: vec3<f32>, px: vec2<f32>) -> Cloud {
    var c: Cloud;
    c.a = 0.0;
    c.t = 0.0;
    c.col = vec3<f32>(0.0);
    let cov = pv(P_CLOUD_COVER);
    if (cov < 0.004 || pv(P_CLOUD_VOL) < 0.004) { return c; }
    let span = c_slab_hits(o, d);
    let max_dist = 52000.0;
    let t0 = span.x;
    let t1 = min(span.y, max_dist);
    if (t1 <= t0 || t0 >= max_dist - 200.0) { return c; }
    let cp = cloud_params(cov);
    let steps = 38;
    let dt = (t1 - t0) * (1.0 / 38.0);
    let sig_dt_l2 = (-0.0028 * 1.44269504) * dt;
    let jit = ign(px + vec2<f32>(fract(g.cam_pos.w * 0.73) * 67.0, fract(g.cam_pos.w * 0.41) * 53.0));
    var t = t0 + jit * dt;
    let h0 = (o.y - CLOUD_BASE) * (1.0 / CLOUD_H);
    let dh_dt = d.y * (1.0 / CLOUD_H);
    let qxz0 = (o.xz + cp.drift) * cp.inv_sc;
    let d_qxz = d.xz * cp.inv_sc;
    let uvw0 = vec3<f32>(qxz0.x * 0.000105, h0 * 0.82 + 0.05, qxz0.y * 0.000105);
    let d_uvw = vec3<f32>(d_qxz.x * 0.000105, dh_dt * 0.82, d_qxz.y * 0.000105);
    // Defer sun_trans/phase setup until the ray actually hits cloud volume (skips clear sky pixels)
    var lit_init = false;
    var sun = vec3<f32>(0.0, 1.0, 0.0);
    var sun_ep = vec3<f32>(0.0);
    var sun_on = false;
    var sky_top = vec3<f32>(0.0);
    var gnd_bot = vec3<f32>(0.0);
    var tr = 1.0;
    var col = vec3<f32>(0.0);
    var t_sum = 0.0;
    var w_sum = 0.0;
    for (var i = 0; i < steps; i++) {
        if (tr < 0.015 || t > t1) { break; }
        let h = h0 + dh_dt * t;
        var dn = 0.0;
        if (h > 0.0 && h < 1.0) {
            dn = cloud_density_full_uvw(h, qxz0 + d_qxz * t, uvw0 + d_uvw * t, cp);
        }
        if (dn > 0.004) {
            if (!lit_init) {
                sun = normalize(vec3<f32>(g.sun.x, max(g.sun.y, 0.02), g.sun.z));
                let phase = c_phase(dot(d, g.sun.xyz));
                if (g.sun.y > -0.01) {
                    sun_ep = g.cloud_st.xyz * (g.atmo1.w * (1.15 * phase));
                    sun_on = max(sun_ep.r, max(sun_ep.g, sun_ep.b)) > 1.0e-4;
                }
                sky_top = g.amb_sky.rgb * 1.65;
                gnd_bot = g.amb_gnd.rgb * 1.35 + g.amb_sky.rgb * 0.24;
                lit_init = true;
            }
            var scat = mix(gnd_bot, sky_top, smoothstep(0.08, 0.85, h)) * (0.45 + 0.55 * h);
            if (sun_on) {
                let p = o + d * t;
                scat += sun_ep * cloud_light_tr_p(p, sun, 4, cp);
            }
            let step_tr = exp2(dn * sig_dt_l2);
            let w_step = tr * (1.0 - step_tr);
            col += scat * w_step;
            t_sum += t * w_step;
            w_sum += w_step;
            tr *= step_tr;
            t += dt;
        } else {
            t += dt * 1.5;
        }
    }
    let a = clamp(1.0 - tr, 0.0, 1.0);
    if (a <= 0.002) { return c; }
    c.col = col / max(a, 1e-4);
    c.t = select(t0, t_sum / max(w_sum, 1e-4), w_sum > 1e-4);
    c.a = a * (1.0 - smoothstep(max_dist * 0.65, max_dist, c.t));
    return c;
}
// Fast 8-step 3D volumetric raymarch (uses only cloud_shape_t binding 192) for RT reflections & Snell's Window
fn cloud_layer_fast(o: vec3<f32>, d: vec3<f32>) -> Cloud {
    var c: Cloud;
    c.a = 0.0;
    c.t = 0.0;
    c.col = vec3<f32>(0.0);
    let cov = pv(P_CLOUD_COVER);
    if (cov < 0.004 || pv(P_CLOUD_VOL) < 0.004 || d.y < 0.015) { return c; }
    let max_dist = 44000.0;
    if (o.y < CLOUD_BASE && (CLOUD_BASE - o.y) > max_dist * d.y) { return c; }
    let span = c_slab_hits(o, d);
    let t0 = span.x;
    let t1 = min(span.y, max_dist);
    if (t1 <= t0 || t0 >= max_dist - 200.0) { return c; }
    let cp = cloud_params(cov);
    let steps = 8;
    let dt = (t1 - t0) * 0.125;
    let sig_dt_l2 = (-0.0019 * 1.44269504) * dt;
    let h0 = (o.y - CLOUD_BASE) * (1.0 / CLOUD_H);
    let dh_dt = d.y * (1.0 / CLOUD_H);
    let qxz0 = (o.xz + cp.drift) * cp.inv_sc;
    let d_qxz = d.xz * cp.inv_sc;
    let uvw0 = vec3<f32>(qxz0.x * 0.000105, h0 * 0.82 + 0.05, qxz0.y * 0.000105);
    let d_uvw = vec3<f32>(d_qxz.x * 0.000105, dh_dt * 0.82, d_qxz.y * 0.000105);
    // Defer sun_trans/phase setup until first non-empty cloud voxel (fast blue-sky RT reflection miss)
    var lit_init = false;
    var sun = vec3<f32>(0.0, 1.0, 0.0);
    var sun_ep = vec3<f32>(0.0);
    var sun_on = false;
    var sky_top = vec3<f32>(0.0);
    var gnd_bot = vec3<f32>(0.0);
    var tr = 1.0;
    var col = vec3<f32>(0.0);
    var t_sum = 0.0;
    var w_sum = 0.0;
    for (var i = 0; i < steps; i++) {
        if (tr < 0.05) { break; }
        let t = t0 + (f32(i) + 0.5) * dt;
        let h = h0 + dh_dt * t;
        var dn = 0.0;
        if (h > 0.0 && h < 1.0) {
            dn = cloud_density_shape_uvw(h, qxz0 + d_qxz * t, uvw0 + d_uvw * t, cp.cov) * cp.k;
        }
        if (dn > 0.006) {
            if (!lit_init) {
                sun = normalize(vec3<f32>(g.sun.x, max(g.sun.y, 0.03), g.sun.z));
                let phase = c_phase(dot(d, g.sun.xyz));
                if (g.sun.y > -0.01) {
                    sun_ep = g.cloud_st.xyz * (g.atmo1.w * (0.62 * phase));
                    sun_on = max(sun_ep.r, max(sun_ep.g, sun_ep.b)) > 1.0e-4;
                }
                sky_top = g.amb_sky.rgb * 1.45;
                gnd_bot = g.amb_gnd.rgb * 2.0 + g.amb_sky.rgb * 0.30;
                lit_init = true;
            }
            let hc = clamp(h, 0.0, 1.0);
            var scat = mix(gnd_bot, sky_top, smoothstep(0.05, 0.85, hc)) * (0.55 + 0.45 * hc);
            if (sun_on) {
                scat += sun_ep * cloud_light_tr_p(o + d * t, sun, 2, cp);
            }
            let step_tr = exp2(dn * sig_dt_l2);
            let w_step = tr * (1.0 - step_tr);
            col += scat * w_step;
            t_sum += t * w_step;
            w_sum += w_step;
            tr *= step_tr;
        }
    }
    let a = clamp(1.0 - tr, 0.0, 1.0);
    if (a <= 0.003) { return c; }
    c.col = col / max(a, 1e-4);
    c.t = select(t0, t_sum / max(w_sum, 1e-4), w_sum > 1e-4);
    c.a = a * (1.0 - smoothstep(max_dist * 0.65, max_dist, c.t));
    return c;
}
// sky as a reflection sees it: physical air plus live 3D volumetric clouds
fn sky_reflect(d: vec3<f32>) -> vec3<f32> {
    var col = sky_air(d, 4);
    if (pv(P_CLOUD_COVER) >= 0.004 && pv(P_CLOUD_VOL) >= 0.004) {
        let o = vec3<f32>(g.cam_pos.x, min(g.cam_pos.y, 260.0), g.cam_pos.z);
        let c = cloud_layer_fast(o, normalize(vec3<f32>(d.x, max(d.y, 0.02), d.z)));
        if (c.a > 0.0) {
            let f = exp2(-c.t * ((BETA_R.g * pv(P_AIR) + BETA_M * pv(P_HAZE)) * (0.32 * 1.44269504)));
            col = mix(col, c.col, c.a * f);
        }
    }
    return col;
}


@group(0) @binding(8) var shadow_t: texture_depth_2d_array;
@group(0) @binding(9) var shadow_s: sampler_comparison;
const VOGEL_8: array<vec2<f32>, 8> = array<vec2<f32>, 8>(
    vec2<f32>(0.090594, 0.233008), vec2<f32>(-0.388319, -0.191594), vec2<f32>(0.536736, -0.156252), vec2<f32>(-0.343398, 0.565312),
    vec2<f32>(-0.145880, -0.735676), vec2<f32>(0.668312, 0.490774), vec2<f32>(-0.896114, 0.097361), vec2<f32>(0.639131, -0.727332),
);
const VOGEL_6: array<vec2<f32>, 6> = array<vec2<f32>, 6>(
    vec2<f32>(0.104609, 0.269054), vec2<f32>(-0.448392, -0.221233), vec2<f32>(0.619769, -0.180424),
    vec2<f32>(-0.396522, 0.652766), vec2<f32>(-0.168448, -0.849485), vec2<f32>(0.771700, 0.566697),
);
// sun visibility from the cascaded shadow maps. Cascades blend into the next one (and finally into `fb`)
// across their outer band, so there are no visible cascade borders.
// one tap, first cascade that contains the point, no blending: for trees only a few pixels big, where a seam cannot be seen
fn shadow_vis_cheap(q: vec3<f32>, fb: f32) -> f32 {
    if (g.sm_bias.w < 0.5 || g.sun.y <= -0.01) { return fb; }
    for (var c = 0u; c < 3u; c++) {
        let l = g.sm[c] * vec4<f32>(q, 1.0);
        if (max(abs(l.x), abs(l.y)) < 0.96 && l.z > 0.0 && l.z < 1.0) {
            let uv = vec2<f32>(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5);
            return textureSampleCompareLevel(shadow_t, shadow_s, uv, c, l.z - g.sm_bias[c]);
        }
    }
    return fb;
}
fn shadow_vis(q: vec3<f32>, fb: f32) -> f32 {
    if (g.sm_bias.w < 0.5 || g.sun.y <= -0.01) { return fb; }
    var acc = 0.0;
    var wrem = 1.0;
    let soft = pv(P_SHADOW_SOFT);
    for (var c = 0u; c < 3u; c++) {
        let l = g.sm[c] * vec4<f32>(q, 1.0);
        let e = 0.5 * (1.0 - max(abs(l.x), abs(l.y)));
        if (e > 0.02 && l.z > 0.0 && l.z < 1.0) {
            let uv = vec2<f32>(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5);
            let zref = l.z - g.sm_bias[c];
            // penumbra of constant world width: the kernel is sized in metres, so the three cascades give the same softness
            let t = clamp(0.045 * soft / g.sm_r[c], 0.5 / 2048.0, 3.0 / 2048.0) * 2.0;
            var s = 0.0;
            for (var k = 0; k < 8; k++) {
                s += textureSampleCompareLevel(shadow_t, shadow_s, uv + VOGEL_8[k] * t, c, zref);
            }
            let w = smoothstep(0.02, 0.16, e);
            acc += wrem * w * (s * 0.125);
            wrem *= 1.0 - w;
            if (wrem < 0.002) { return acc; }
        }
    }
    return acc + wrem * fb;
}
// Canopy receivers: crown-on-crown shadows exist only in the fine cascades, so with distance they are faded out to the same
// near-fully-lit value the coarse cascade and the far march give. This removes the dark disc / band at cascade borders.
fn canopy_lit(v: f32, dist: f32) -> f32 {
    let f = smoothstep(40.0, 260.0, dist);
    return mix(v, 1.0, f * 0.8);
}
// ---- close range: what lies on the ground (props.rs) has its own two sun maps (about 2 and 6 cm per texel; the cascades above start at 16 cm
// and leave out everything under knee height) and a map of the sky it hides from the ground around it
// (near.rs; layer 2 is for grass alone). All of them are asked with the way from the camera
struct NearSun { m: array<mat4x4<f32>, 3>, c: array<vec4<f32>, 3>, k: vec4<f32> }     // c: centre x z, half width of the sky map, of the sun map
@group(0) @binding(89) var nsm_t: texture_depth_2d_array;
@group(0) @binding(90) var<uniform> nsm: NearSun;
@group(0) @binding(91) var nao_t: texture_2d_array<f32>;
// the matrices count from the middle of their map (and from height 0). p: a place in the world, q: the way on from there
fn near_at(c: u32, p: vec3<f32>, q: vec3<f32>) -> vec4<f32> { return nsm.m[c] * vec4<f32>((p.x - nsm.c[c].x) + q.x, p.y + q.y, (p.z - nsm.c[c].y) + q.z, 1.0); }
fn near_range(l: u32) -> f32 { return (nsm.c[l].w * 1.6 + 10.0) * 2.0; }              // metres from depth 0 to 1
fn near_sun(q: vec3<f32>) -> f32 {
    if (nsm.k.x < 0.5 || g.sun.y <= -0.01) { return 1.0; }
    var acc = 0.0;
    var rest = 1.0;
    for (var c = 0u; c < 2u; c++) {
        let l = near_at(c, g.cam_pos.xyz, q);
        let e = 0.5 * (1.0 - max(abs(l.x), abs(l.y)));
        if (e <= 0.01 || l.z <= 0.0 || l.z >= 1.0) { continue; }
        let uv = vec2<f32>(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5);
        let tx = nsm.c[c].w * (2.0 / 2048.0);
        let zref = l.z - (tx * 1.3 + 0.010) / near_range(c);
        // the shadow is sharp where the thing touches the ground and softens with the height it falls from
        var zb = 0.0;
        var nb = 0.0;
        if (c == 0u) {
            let bl_r = 0.07 / tx;
            let uv_px = uv * 2048.0;
            for (var k = 0; k < 8; k++) {
                let tc = clamp(vec2<i32>(uv_px + VOGEL_8[k] * bl_r), vec2<i32>(0), vec2<i32>(2047));
                let z = textureLoad(nsm_t, tc, c, 0);
                if (z < zref) { zb += z; nb += 1.0; }
            }
        }
        let fall = select(0.0, (zref - zb / max(nb, 1.0)) * near_range(c), nb > 0.0);
        let r = clamp(fall * 0.045 * pv(P_SHADOW_SOFT) / tx, 0.9, 5.0) * (1.0 / 2048.0);
        var s = 0.0;
        // nothing in the way of eight rays around it: four looks are enough to be sure
        let looks = select(8, 4, c == 0u && nb == 0.0);
        for (var k = 0; k < looks; k++) {
            s += textureSampleCompareLevel(nsm_t, shadow_s, uv + VOGEL_8[k] * r, c, zref);
        }
        let w = smoothstep(0.01, 0.07, e);
        acc += rest * w * s / f32(looks);
        rest *= 1.0 - w;
        if (rest < 0.002) { break; }
    }
    return acc + rest;
}
// the shadow of grass blades, for the ground and what lies on it. The sward itself gets a softer one (near_sward)
var<private> near_e: f32 = 0.0;      // how far into the grass map the last look at it fell: 0 = outside
fn near_sward(q: vec3<f32>) -> f32 {        // for the blades themselves, from the vertex shader: only what stands well clear of the blade counts
    if (nsm.k.y < 0.5 || g.sun.y <= -0.01) { near_e = 0.0; return 1.0; }
    let l = near_at(2u, g.cam_pos.xyz, q);
    let e = 0.5 * (1.0 - max(abs(l.x), abs(l.y)));
    if (e <= 0.0 || l.z <= 0.0 || l.z >= 1.0) { near_e = 0.0; return 1.0; }
    near_e = smoothstep(0.0, 0.18, e);
    let uv = vec2<f32>(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5);
    return textureSampleCompareLevel(nsm_t, shadow_s, uv, 2u, l.z - 0.05 / near_range(2u));
}
fn near_grass(q: vec3<f32>) -> f32 {
    if (nsm.k.y < 0.5 || g.sun.y <= -0.01) { near_e = 0.0; return 1.0; }
    let l = near_at(2u, g.cam_pos.xyz, q);
    let e = 0.5 * (1.0 - max(abs(l.x), abs(l.y)));
    if (e <= 0.0 || l.z <= 0.0 || l.z >= 1.0) { near_e = 0.0; return 1.0; }
    let uv = vec2<f32>(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5);
    let r = 1.1 * max(pv(P_SHADOW_SOFT), 0.5) * (1.0 / 2048.0);
    let zref = l.z - 0.02 / near_range(2u);
    var s = 0.0;
    for (var k = 0; k < 6; k++) {
        s += textureSampleCompareLevel(nsm_t, shadow_s, uv + VOGEL_6[k] * r, 2u, zref);
    }
    near_e = smoothstep(0.0, 0.18, e);
    return mix(1.0, s * (1.0 / 6.0), 0.82 * near_e);         // blades let some light through
}
// one tap, for grass
fn near_sun1(q: vec3<f32>) -> f32 {
    if (nsm.k.x < 0.5 || g.sun.y <= -0.01) { return 1.0; }
    for (var c = 0u; c < 2u; c++) {
        let l = near_at(c, g.cam_pos.xyz, q);
        if (max(abs(l.x), abs(l.y)) < 0.98 && l.z > 0.0 && l.z < 1.0) {
            let uv = vec2<f32>(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5);
            return textureSampleCompareLevel(nsm_t, shadow_s, uv, c, l.z - 0.03 / near_range(c));
        }
    }
    return 1.0;
}
// the share of the sky left to a point on the ground
fn near_sky(xz: vec2<f32>) -> f32 {
    let cao = clamp(pv(P_CONTACT_AO), 0.0, 1.0);
    if (cao <= 0.0 || nsm.k.x < 0.5) { return 1.0; }
    var acc = 0.0;
    var rest = 1.0;
    for (var c = 0u; c < 2u; c++) {
        let q = (xz - nsm.c[c].xy) / nsm.c[c].z;
        let e = 1.0 - max(abs(q.x), abs(q.y));
        if (e <= 0.0) { continue; }
        let w = smoothstep(0.0, 0.12, e);
        acc += rest * w * textureSampleLevel(nao_t, gi_s, q * 0.5 + 0.5, c, 0.0).r;
        rest *= 1.0 - w;
        if (rest < 0.002) { break; }
    }
    // soft ground-contact AO beneath the character's feet (g.touch[0..2])
    var foot_ao = 1.0;
    for (var ti = 0u; ti < 2u; ti++) {
        let sp = g.touch[ti];
        if (sp.w > 0.01) {
            let dd = xz - sp.xz;
            let d2 = dot(dd, dd);
            if (d2 < 0.0784) {
                foot_ao = min(foot_ao, mix(0.48, 1.0, smoothstep(0.05, 0.28, sqrt(d2))));
            }
        }
    }
    return mix(1.0, (acc + rest) * foot_ao, cao);
}
fn shadow_k(v: f32) -> f32 { return mix(1.0, v, pv(P_SHADOW_STRENGTH)); }

const NEAR0: f32 = 26.0;   // closer than this a tree is the full mesh
const NEAR1: f32 = 34.0;   // farther than this it is the light mesh (dithered hand-over in between)
const THIN0: f32 = 78.0;   // farther out the light mesh gives way to the thin one
const THIN1: f32 = 96.0;
const MID0: f32 = 145.0;   // and from here on it hands over to the impostor
const MID1: f32 = 180.0;
const NEAR_CAP: u32 = 1024u;   // trees per mesh; slots 0-15 are the full meshes of the variants, 16-31 the light ones, 32-47 the thin ones

// ---------------------------------------------------------------- light
fn sun_col() -> vec3<f32> { return g.sun_rad.rgb; }
fn amb(n: vec3<f32>) -> vec3<f32> { return mix(g.amb_gnd.rgb, g.amb_sky.rgb, 0.5 + 0.5 * n.y); }
// sky light on a leaf: it passes through as well as bouncing off, so even an underside in the shade glows a little green
fn leaf_amb(n: vec3<f32>) -> vec3<f32> { return (amb(n) * 0.75 + g.amb_sky.rgb * vec3<f32>(1.00, 1.05, 0.76)) * 1.13; }
// ---- bounce light near the camera (gi.wgsl): what comes up from the ground and down from the crowns and the open sky at a point.
// Past the volume it is the plain model: open sky above, mean ground below.
const GI_N: i32 = 96;
const GI_H: i32 = 16;
const GI_C: f32 = 4.0;
const GI_V: f32 = 2.5;
@group(0) @binding(52) var gi_up: texture_3d<f32>;
@group(0) @binding(53) var gi_down: texture_3d<f32>;
@group(0) @binding(54) var gi_s: sampler;
struct Amb { up: vec3<f32>, down: vec3<f32>, w: f32 }      // w: how much of it came from the volume
// hy: height above the ground. The lookup leans out along the normal, so a surface sees the light in front of it, not inside it
fn gi_at(wp: vec3<f32>, hy: f32, n: vec3<f32>) -> Amb {
    var o = Amb(g.amb_gnd.rgb, g.amb_sky.rgb, 0.0);
    let q = abs(wp.xz - g.cam_pos.xz);
    let rt_p = clamp(pv(P_RT_GI), 0.0, 1.5);
    let w = (1.0 - smoothstep(105.0, 165.0, max(q.x, q.y))) * (1.0 - smoothstep(34.0, 39.0, hy)) * min(pv(P_BOUNCE) * 100.0, 1.0);
    let w_use = select(w, w * min(rt_p, 1.0), RT_PIPELINE);
    if (w_use <= 0.0) { return o; }
    let gain = select(pv(P_BOUNCE), pv(P_BOUNCE) * max(rt_p, 1.0), RT_PIPELINE);
    let inv_gi = vec3<f32>(1.0 / (f32(GI_N) * GI_C), 1.0 / (f32(GI_H) * GI_V), 1.0 / (f32(GI_N) * GI_C));
    let a = vec3<f32>(wp.x + n.x * 2.0, hy + n.y * 1.5, wp.z + n.z * 2.0) * inv_gi;
    let u = textureSampleLevel(gi_up, gi_s, a, 0.0).rgb;
    let d = textureSampleLevel(gi_down, gi_s, a, 0.0);
    o.up = mix(o.up, u * gain, w_use);
    let da = clamp(d.a, 0.0, 1.0);
    if (RT_PIPELINE) {
        // PHOTON WEAVE RT GI stores true raytraced sky + 3D cloud + multi-bounce radiance in d.rgb, and sky visibility in d.a
        let rt_sky = d.rgb * mix(0.65, 1.0, clamp(rt_p, 0.0, 1.5));
        let floor_max = g.amb_sky.rgb * 0.25;
        var down_rt = rt_sky;
        if (da > 1e-5 && any(rt_sky < floor_max)) {
            down_rt = max(rt_sky, floor_max * pow(da, 0.72));
        }
        // leaves are not walls, as they are for the rays: a tenth of the light comes down through a crown, greenish, and fills the shade
        let shut = 1.0 - da;
        let through = (g.amb_sky.rgb * 0.25 + g.sun_rad.rgb * (0.085 * max(g.sun.y, 0.0))) * vec3<f32>(0.92, 1.06, 0.66) * (shut * shut);
        o.down = mix(o.down, down_rt + through, w_use);
        o.up += through * vec3<f32>(0.30, 0.26, 0.18) * w_use;
    } else {
        // the deepest shade is opened up a little, the way an eye used to it sees it
        var da_p = 0.0;
        if (da > 1e-5) { da_p = pow(da, 0.65); }
        o.down = mix(o.down, g.amb_sky.rgb * da_p + d.rgb * pv(P_BOUNCE), w_use);
    }
    o.w = w_use;
    return o;
}
fn amb_of(a: Amb, n: vec3<f32>) -> vec3<f32> { return mix(a.up, a.down, 0.5 + 0.5 * n.y); }
fn leaf_amb_of(a: Amb, n: vec3<f32>) -> vec3<f32> { return (amb_of(a, n) * 0.75 + (a.down * 0.7 + a.up * 0.3) * vec3<f32>(1.00, 1.05, 0.76)) * 1.13; }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
// Leaf colour: per-tree variation, slow drifts of tone across the forest, and the live hue / saturation / brightness controls.
// Every representation of a tree (mesh, impostor, canopy march, far forest shading) runs its leaf albedo through this.
// Set these before leaf_grade(): the variant whose leaf it is (16: not known) and the height it stands at
var<private> lg_v: u32 = 16u;
var<private> lg_y: f32 = 0.0;
var<private> lg_far: bool = false;       // a whole crown is one colour: bare ones show their twigs
// is the leaf at this place of a crown (metres from its foot) already gone, when so many are left? They go in patches
fn leaf_gone(q: vec3<f32>, left: f32) -> bool {
    if (left >= 0.999) { return false; }
    return vnoise(q.xz * 1.9 + vec2<f32>(q.y * 1.3, 40.0 - q.y * 1.7)) * 0.7 + vnoise(q.zx * 5.3 + vec2<f32>(q.y * 4.1, q.y * 3.3)) * 0.3 > left * 1.1 - 0.05;
}
// The year of a tree: x how far its leaves have turned, y how many of them are on it. tint is the tree's own number, some are always
// early; higher up spring comes later and autumn sooner.
fn leaf_year(v: u32, tint: f32, y: f32) -> vec2<f32> {
    if (v > 15u) { return vec2<f32>(0.0, 1.0); }
    let c = g.vaut[v].w;
    if (c < 1.0) { return vec2<f32>(0.0, 1.0); }
    let late = (y - g.year.z) * 0.026 - g.year.y + (tint - 0.5) * 14.0;
    let out = c % 1000.0 + late;
    let fall = floor(c / 1000.0) - late;
    let d = g.year.x;
    return vec2<f32>(smoothstep(fall - 34.0, fall - 6.0, d), smoothstep(out - 3.0, out + 16.0, d) * (1.0 - smoothstep(fall - 8.0, fall + 20.0, d)));
}
fn leaf_grade(a: vec3<f32>, tint: f32, xz: vec2<f32>) -> vec3<f32> {
    if (lg_v > 15u) { return leaf_green(a, tint, xz); }
    var c: vec3<f32>;
    if (v_is(lg_v, VF_WORLD) && !v_is(lg_v, VF_GRADED)) {
        // the true colour of the kind: only its own small differences, and the hand on the settings
        let cv = pv(P_COLOUR_VAR);
        let pt = vnoise(xz * 0.0011 + vec2<f32>(13.0, 57.0)) * 0.65 + vnoise(xz * 0.0052 + vec2<f32>(5.0, 91.0)) * 0.35 - 0.5;
        c = a * mix(vec3<f32>(1.0), mix(vec3<f32>(0.84, 0.92, 0.86), vec3<f32>(1.12, 1.06, 0.90), tint), cv) * (vec3<f32>(1.0) + vec3<f32>(0.22, 0.10, -0.10) * pt * min(cv, 2.0));
        c = mix(vec3<f32>(luma(c)), c, pv(P_LEAF_SAT)) * pv(P_LEAF_BRIGHT);
    } else {
        c = leaf_green(a, tint, xz);
    }
    let yr = leaf_year(lg_v, tint, lg_y);
    if (yr.x > 0.0) {
        // each tree turns in its own way round the colour of its kind, yellow before red and brown at the end
        let au = g.vaut[lg_v].rgb * mix(vec3<f32>(0.80, 1.12, 0.9), vec3<f32>(1.15, 0.80, 1.0), fract(tint * 7.31));
        c = mix(c, au * (0.35 + 0.65 * clamp(luma(c) / 0.09, 0.3, 1.8)), yr.x * (0.75 + 0.25 * tint));
    }
    if (lg_far && yr.y < 1.0) { c = mix(vec3<f32>(0.088, 0.072, 0.060), c, yr.y); }
    return max(c, vec3<f32>(0.0));
}
fn leaf_green(a: vec3<f32>, tint: f32, xz: vec2<f32>) -> vec3<f32> {
    let cv = pv(P_COLOUR_VAR);
    var c = a * mix(vec3<f32>(1.0), mix(vec3<f32>(0.86, 0.98, 0.80), vec3<f32>(1.10, 1.04, 0.80), tint * tint), cv);
    let pt = vnoise(xz * 0.0011 + vec2<f32>(13.0, 57.0)) * 0.65 + vnoise(xz * 0.0052 + vec2<f32>(5.0, 91.0)) * 0.35 - 0.5;
    c *= mix(vec3<f32>(1.0), vec3<f32>(1.0) + vec3<f32>(0.55, 0.16, -0.30) * pt, min(cv, 2.0));
    // the models' leaves are almost pure green (about 0.03, 0.08, 0.005); measured foliage keeps over half as much red as green and
    // about a quarter as much blue
    c = vec3<f32>(c.r * 1.10 + c.g * 0.24, c.g, c.b * 0.60 + c.g * 0.20);
    let l = luma(c);
    let hue = pv(P_LEAF_HUE);
    if (hue > 0.0) {
        // autumn: trees turn one by one, yellow first, then orange and rust
        let k = clamp(hue * 2.2 - tint * 1.1 - pt * 0.5, 0.0, 1.0);
        let warm = mix(vec3<f32>(2.3, 1.55, 0.22), vec3<f32>(2.6, 0.62, 0.16), clamp(k * 1.4 - 0.5 + (tint - 0.5), 0.0, 1.0));
        c = mix(c, warm * l, k);
    } else {
        c = mix(c, vec3<f32>(0.55, 1.05, 0.80) * l * 0.85, -hue);
    }
    c = mix(vec3<f32>(luma(c)), c, pv(P_LEAF_SAT));
    // leaves and grass of one place grow in the same light and water: the crown leans towards the green of the meadow around it (the
    // lush end of grass_colour in ground.wgsl, with the same noise), keeping its own brightness and part of its own hue
    let gv = vnoise(xz * 0.0031 + vec2<f32>(19.0, 3.0));
    let gt = mix(vec3<f32>(0.056, 0.092, 0.024), vec3<f32>(0.092, 0.130, 0.034), gv);
    c = mix(c, gt * (luma(c) / luma(gt)), 0.62 * (1.0 - clamp(abs(hue) * 2.0, 0.0, 1.0)));
    return max(c, vec3<f32>(0.0)) * pv(P_LEAF_BRIGHT);
}
// Sunlight on a leaf seen from its side n (which faces the eye): bounced off when the sun is on that side, shining through, yellower,
// when it is behind
fn leaf_sun(n: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let d = dot(n, sun);
    return vec3<f32>(0.11 + 0.89 * max(d, 0.0)) + vec3<f32>(1.02, 0.95, 0.46) * (0.68 * max(-d, 0.0));
}
// light coming through a back-lit leaf (multiplies the sun colour)
fn albedo_glow() -> vec3<f32> { return vec3<f32>(0.13, 0.19, 0.05); }
// the far canopy surface: one shading for both march passes, tuned so its mean matches the impostors
fn canopy_shade(albedo: vec3<f32>, n: vec3<f32>, ao: f32, vis: f32) -> vec3<f32> {
    let ndl = max(dot(n, g.sun.xyz), 0.0);
    let direct = (0.20 + 0.80 * ndl) * 0.55 + ndl * 0.45;
    return albedo * ((sun_col() * direct * vis) * (0.55 + 0.45 * ao) + leaf_amb(n) * ao) * FAR_GAIN;
}
// The wind: gust fronts that roll over the land. Grass and trees read the same ones, so a wave in the meadow reaches the crowns behind it
fn gust_at(xz: vec2<f32>) -> f32 { let tm = g.cam_pos.w; return vnoise(xz * 0.045 + vec2<f32>(tm * 0.55, tm * 0.21)); }
// Cross-fades between two versions of a tree never leave a hole: over the first half of the band the new one fades in while the old one is
// still solid, over the second half the old one fades out behind it. This turns a fade into sample coverage, a quarter of a pixel at a
// time, dithered in between. (A sample mask would be the direct way, but AMD's Vulkan compiler crashes on a computed one.)
fn fade_in(a: f32, b: f32, x: f32) -> f32 { return smoothstep(a, 0.5 * (a + b), x); }
fn fade_out(a: f32, b: f32, x: f32) -> f32 { return 1.0 - smoothstep(0.5 * (a + b), b, x); }
fn fade_alpha(p: vec2<f32>, f: f32) -> f32 { return floor(f * 4.0 + ign(p) * 0.999) * 0.25; }
// interleaved gradient noise: the dither pattern for the mesh <-> impostor cross-fade
fn ign(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

@group(0) @binding(11) var<storage, read> hmap: array<f32>;   // window heightfield, 4096^2 toroidal
fn hmap_h(p: vec2<f32>) -> f32 {
    let hw = f32(HM / 2u) * TS;
    if (abs(p.x - g.win.x) >= hw - 2.0 * TS || abs(p.y - g.win.y) >= hw - 2.0 * TS) { return -1.0e4; }
    let u = p * (1.0 / TS);
    let fl = floor(u);
    let f = u - fl;
    let i = vec2<i32>(fl);
    let x0 = u32(i.x & 4095);
    let x1 = u32((i.x + 1) & 4095);
    let y0 = u32(i.y & 4095);
    let y1 = u32((i.y + 1) & 4095);
    let a = hmap[y0 * HM + x0];
    let b = hmap[y0 * HM + x1];
    let c = hmap[y1 * HM + x0];
    let d = hmap[y1 * HM + x1];
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
// soft sun visibility against the terrain: a ray towards the sun marched through the heightmap. The map has 4.5 m texels, so it starts
// two texels out and forgives a metre: closer than that the slope itself (n.l) does the shading, and the grid would show as stripes
fn hill_shadow(q: vec3<f32>) -> f32 {
    let sd = g.sun.xyz;
    if (sd.y <= -0.01) { return 0.0; }
    let ymax = g.sun_rad.w;
    var t = 9.0;
    var vis = 1.0;
    for (var i = 0; i < 19; i++) {
        let p = q + sd * t;
        if (p.y > ymax && sd.y >= 0.0) { break; }
        var hh = hmap_h(p.xz);
        if (hh < -9000.0) { hh = lw_base(p.xz).x; }   // past the edge of the window map: the large shape of the land
        let dh = p.y - hh;
        vis = min(vis, clamp(16.0 * (dh + 1.0) / t, 0.0, 1.0));
        if (vis <= 0.0) { break; }
        t *= 1.42;
    }
    return vis;
}

// the highest crown over p from the real trees of the surrounding cells: (top, tint + 2 * variant) or top = -1e4
fn real_top(p: vec2<f32>) -> vec2<f32> {
    let c0 = vec2<i32>(floor(p / CELL));
    var best = -1.0e4;
    var tint = 0.5;
    for (var dz = -2; dz <= 2; dz++) {
        for (var dx = -2; dx <= 2; dx++) {
            let cx = c0.x + dx;
            let cz = c0.y + dz;
            let k = cell_key(cx, cz);
            let tp = cell_tree_pos(cx, cz, k);
            if (dot(tp - p, tp - p) > 14.0 * 14.0) { continue; }   // no crown reaches this far
            let tc = cell_tree(tp, k);
            if (!tc.ok) { continue; }
            let y = tc.y;
            let w = tc.w;
            // the crown, exactly as cmap.wgsl derives it from an instance
            let sc = i_scale(w);
            let yaw = f32((w >> 11u) & 4095u) * (6.2831853 / 4096.0);
            let v = g.variants[i_var(w)];
            let s = sin(yaw);
            let c = cos(yaw);
            let cl = v.xyz * sc;
            let cc = vec3<f32>(tp.x, y - 0.4, tp.y) + vec3<f32>(c * cl.x + s * cl.z, cl.y, -s * cl.x + c * cl.z);
            let rh = v.w * sc * 0.82;
            let rv = v.w * sc * 0.74;
            let d2 = dot(p - cc.xz, p - cc.xz) / (rh * rh);
            if (d2 >= 1.0) { continue; }
            let top = cc.y + rv * sqrt(1.0 - d2);
            if (top > best) { best = top; tint = f32((w >> 23u) & 511u) / 511.0 * 0.999 + 2.0 * f32(i_var(w)); }
        }
    }
    return vec2<f32>(best, tint);
}

// hills (x) and clouds (y) between the sun and a point near the ground, from a map drawn once per frame (landlight.wgsl): one lookup
// instead of a walk over the land for every blade, stone and pixel
const LAND_N: f32 = 512.0;
@group(0) @binding(94) var land_t: texture_2d<f32>;
fn land_light_near(p: vec3<f32>) -> vec2<f32> { return textureSampleLevel(land_t, gi_s, (p.xz - floor(g.cam_pos.xz)) * (1.0 / LAND_N) + 0.5, 0.0).xy; }      // no farther than 250 m
fn land_light(p: vec3<f32>) -> vec2<f32> {
    let q = p.xz - floor(g.cam_pos.xz);
    if (max(abs(q.x), abs(q.y)) < LAND_N * 0.5 - 2.0) { return textureSampleLevel(land_t, gi_s, q * (1.0 / LAND_N) + 0.5, 0.0).xy; }
    return vec2<f32>(hill_shadow(p + vec3<f32>(0.0, 1.0, 0.0)), cloud_shadow(p));
}
