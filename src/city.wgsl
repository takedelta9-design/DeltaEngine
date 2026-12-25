// What everything of a city has in common (downtown.rs): where it lies, what it is made of (surfaces.rs), the light of its lamps, how much of the sky the
// buildings round a place leave over, and how a surface of it is lit. After common.wgsl, before streets.wgsl, kit.wgsl and facade.wgsl.
struct Town {
    org: vec4<f32>,          // where its middle lies in the world, and the height that heights in it count from
    grid: vec4<f32>,         // the squares of the lamps: where they begin, how wide one is, how many side by side
    sky: vec4<f32>,          // the map of the open sky: where it begins, 1 / how wide it is
    now: vec4<f32>,          // what o'clock it is, what year, the house that is opened to be seen into from above, counted from 1, and the seconds the lights of the crossings go by
}
@group(0) @binding(300) var<uniform> town: Town;
struct Lamp { at: vec4<f32>, col: vec4<f32>, way: vec4<f32> }      // place, how far it reaches | colour, how strong | the way it shines, how narrow
@group(0) @binding(301) var<storage, read> lamps: array<Lamp>;
@group(0) @binding(302) var<storage, read> lamp_cells: array<u32>; // for each square where its list begins (and one more), then the lists
@group(0) @binding(303) var s_col: texture_2d_array<f32>;
@group(0) @binding(304) var s_nrm: texture_2d_array<f32>;
@group(0) @binding(305) var s_smp: sampler;
struct Means { m: array<vec4<f32>, 24> }                          // mean tone, metres across
@group(0) @binding(306) var<uniform> s_tab: Means;
@group(0) @binding(307) var sky_map: texture_2d<f32>;              // how open the sky is over the ground there, how high it is built round about, how high the ground lies
@group(0) @binding(308) var names_t: texture_2d<f32>;              // names of streets and shops, eight in a row
@group(0) @binding(309) var<uniform> town_casc: vec4<u32>;         // which map of the sun
@group(0) @binding(310) var<uniform> town_sun: mat4x4<f32>;        // a map of the sun at close range, from places counted from the camera
const S_ASPHALT: u32 = 0u;
const S_SLABS: u32 = 1u;
const S_SETTS: u32 = 2u;
const S_CONCRETE: u32 = 3u;
const S_BRICK: u32 = 4u;
const S_RENDER: u32 = 5u;
const S_ASHLAR: u32 = 6u;
const S_METAL: u32 = 7u;
const S_GRAVEL: u32 = 8u;
const S_TILES: u32 = 9u;
const S_SLATE: u32 = 10u;
const S_LAWN: u32 = 11u;
const S_LEAVES: u32 = 12u;
const S_WOOD: u32 = 13u;
const S_FELT: u32 = 14u;
const S_CARPET: u32 = 15u;
const S_PARQUET: u32 = 16u;
const S_BATH: u32 = 17u;
const S_TERRAZZO: u32 = 18u;
const S_SHEET: u32 = 19u;
const S_RUBBLE: u32 = 20u;
const S_THATCH: u32 = 21u;
const S_COBBLES: u32 = 22u;
const S_EARTH: u32 = 23u;

// a place of the city, counted from the camera; the world closes on itself
fn town_rel(p: vec3<f32>) -> vec3<f32> {
    var d = town.org.xyz - g.cam_pos.xyz;
    d -= vec3<f32>(1.0, 0.0, 1.0) * round(d * (1.0 / 262144.0)) * 262144.0;
    return d + p;
}
// Seen from above: a place between the camera and the player is open in a narrow circle, and nothing hangs before the lens (cut_k in common.wgsl)
fn city_cut(rel: vec3<f32>, pix: vec2<f32>) -> bool {
    let l = length(g.cut.xyz);
    let d = g.cut.xyz / l;
    let along = dot(rel, d);
    let off = length(rel - d * along) * l / max(along, 0.1);
    let keep = 1.0 - 0.94 * (1.0 - smoothstep(l - 1.2, l - 0.5, along)) * (1.0 - smoothstep(1.7, 3.1, off)) * smoothstep(0.2, 0.6, rel.y - g.cut2.x);
    return ign(pix) >= min(keep, smoothstep(2.0, 5.0, along) + 0.001);
}
fn turned(p: vec3<f32>, cs: vec2<f32>) -> vec3<f32> { return vec3<f32>(cs.x * p.x - cs.y * p.z, p.y, cs.y * p.x + cs.x * p.z); }
fn dice(p: vec2<f32>) -> f32 { return hash2(vec2<i32>(floor(p))); }
fn die_u(x: u32, n: u32) -> f32 { return f32(hash_u(x ^ (n * 0x9e3779b9u)) >> 8u) * (1.0 / 16777216.0); }

// ---- lines and edges that stay clean however far away: a pixel is `px` wide there
fn inside_of(x: f32, lo: f32, hi: f32, px: f32) -> f32 {
    return clamp((x - lo) / px + 0.5, 0.0, 1.0) * clamp((hi - x) / px + 0.5, 0.0, 1.0) * min((hi - lo) / px, 1.0);
}
// `on` metres of every `step_`; farther away than that can be told apart: the mean
fn dashes(x: f32, step_: f32, on: f32, px: f32) -> f32 {
    let t = (fract(x / step_) - 0.5) * step_;
    let l = clamp((on * 0.5 - abs(t)) / px + 0.5, 0.0, 1.0);
    return mix(on / step_, l, clamp(1.6 - 2.2 * px / step_, 0.0, 1.0));
}
fn boxed(p: vec2<f32>, half: vec2<f32>, px: f32) -> f32 {
    let d = half - abs(p);
    return clamp(min(d.x, d.y) / px + 0.5, 0.0, 1.0) * min(min(half.x, half.y) * 2.0 / px, 1.0);
}

// ---- what things are made of
struct Stuff { tone: vec3<f32>, h: f32, slope: vec2<f32>, rough: f32, ao: f32 }
// at: metres to the right and up on the face; dx, dy: how that changes from pixel to pixel
fn stuff(m: u32, at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> Stuff {
    let t = s_tab.m[m];
    let k = vec2<f32>(1.0, -1.0) / t.w;
    let a = textureSampleGrad(s_col, s_smp, at * k, i32(m), dx * k, dy * k);
    let b = textureSampleGrad(s_nrm, s_smp, at * k, i32(m), dx * k, dy * k);
    return Stuff(min(a.rgb / max(t.rgb, vec3<f32>(0.02)), vec3<f32>(3.0)), a.a, b.rg * 2.0 - 1.0, b.b, b.a);
}
// the way a surface looks with that slope on it. right, up: along the face; n: out of it
fn sloped(right: vec3<f32>, up: vec3<f32>, n: vec3<f32>, s: vec2<f32>) -> vec3<f32> {
    return normalize(right * s.x + up * s.y + n * sqrt(max(1.0 - dot(s, s), 0.1)));
}

// ---- light
// how much of the sky is left at a place of the city, from the streets up to over the roofs; and how high it is over the street
fn open_sky(p: vec3<f32>) -> vec2<f32> {
    let m = textureSampleLevel(sky_map, gi_s, (p.xz - town.sky.xy) * town.sky.zw, 0.0).rgb;
    let up = p.y - m.b;
    return vec2<f32>(mix(m.r, 1.0, smoothstep(0.0, 1.0, up / max(m.g, 4.0))), up);
}
// how far the lamps are lit: they come on as the sun goes down
fn lit_up() -> f32 { return 1.0 - smoothstep(0.01, 0.09, g.sun.y); }
// light of its time: a flame up to about 1900, then a lamp. 1: only flames; and how bright a room is with it
fn flames() -> f32 { return 1.0 - smoothstep(1886.0, 1926.0, town.now.y); }
fn bright() -> f32 { return mix(0.26, 1.0, smoothstep(1825.0, 1930.0, town.now.y)); }
// what the lamps give at p to a surface that looks n
fn lamp_light(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    if (g.sun.y >= 0.09) { return vec3<f32>(0.0); }
    // what all lamps and windows together throw from wall to wall and back from the haze: between two lamps it is never quite dark
    let glow = (0.75 + 0.25 * n.y) * (1.0 - smoothstep(20.0, 130.0, open_sky(p).y)) * mix(vec3<f32>(0.030, 0.017, 0.007), vec3<f32>(0.105, 0.078, 0.052), smoothstep(1880.0, 1965.0, town.now.y));
    let c = floor((p.xz - town.grid.xy) / town.grid.z);
    let w = u32(town.grid.w);
    if (c.x < 0.0 || c.y < 0.0 || c.x >= town.grid.w || c.y >= town.grid.w) { return vec3<f32>(0.0); }
    let k = u32(c.y) * w + u32(c.x);
    var sum = glow;
    let end = lamp_cells[k + 1u];
    for (var i = lamp_cells[k]; i < end; i++) {
        let l = lamps[lamp_cells[i]];
        let to = l.at.xyz - p;
        let d2 = dot(to, to);
        let r2 = l.at.w * l.at.w;
        if (d2 >= r2) { continue; }
        let d = to * inverseSqrt(max(d2, 0.01));
        let fall = (1.0 - d2 / r2) * (1.0 - d2 / r2) / (1.0 + d2 * 0.040);
        let shape = mix(0.05, 1.0, smoothstep(l.way.w - 0.10, l.way.w + 0.60, dot(-d, l.way.xyz)));
        sum += l.col.rgb * (l.col.w * fall * shape * (0.12 + 0.88 * max(dot(n, d), 0.0)));
    }
    return sum * (lit_up() / g.amb_sky.w);
}
// What a smooth surface shows of the world that way: the sky, the row of houses round about, the street
fn mirrored(p: vec3<f32>, r: vec3<f32>, open: f32) -> vec3<f32> {
    let up = r.y / max(length(r.xz), 1.0e-3);
    let sky = sky_air(normalize(vec3<f32>(r.x, max(r.y, 0.02), r.z)), 3);
    let level = g.amb_sky.rgb * 0.8 + g.amb_gnd.rgb * 0.2;
    let ground = 0.13 * (level + sun_col() * (max(g.sun.y, 0.0) * 0.5 * open));
    // the roofs over there: no two houses as high as one another
    let a = atan2(r.z, r.x) * 7.0;
    let rise = (1.0 - open) * 1.9 * (0.55 + 0.75 * dice(vec2<f32>(a + p.x * 0.05, 3.0)) + 0.2 * dice(vec2<f32>(a * 2.7 + p.z * 0.05, 9.0)));
    let lit = max(dot(normalize(vec2<f32>(r.x, r.z)), -normalize(g.sun.xz + vec2<f32>(1.0e-4, 0.0))), 0.0) * max(1.0 - g.sun.y, 0.0);
    let storeys = 0.75 + 0.25 * step(0.4, fract(up * 9.0));
    let wall = vec3<f32>(0.24, 0.215, 0.19) * storeys * (level * 0.55 + sun_col() * (lit * 0.45)) + vec3<f32>(1.0, 0.70, 0.40) * (lit_up() * 0.10 / g.amb_sky.w * step(0.62, dice(vec2<f32>(a * 9.0, up * 14.0))));
    let over = smoothstep(rise - 0.02, rise + 0.04, up);
    return mix(mix(ground, wall, smoothstep(-0.06, 0.02, up)), sky, over);
}
struct Skin {
    alb: vec3<f32>,
    n: vec3<f32>,
    rough: f32,
    ao: f32,
    coat: f32,               // how much of a mirror lies over it: 1 glass, lacquer
    metal: f32,
    glow: vec3<f32>,         // light of its own, as the picture shows it
}
fn plain(alb: vec3<f32>, n: vec3<f32>, rough: f32) -> Skin { return Skin(alb, n, rough, 1.0, 0.0, 0.0, vec3<f32>(0.0)); }
// face: the way the flat face looks; hills: how much of the sun gets past the land and the clouds
fn city_light(s: Skin, rel: vec3<f32>, p: vec3<f32>, face: vec3<f32>, hills: f32, px: vec2<f32>) -> vec3<f32> {
    let wp = world_of(rel);
    let dist = max(length(rel), 1.0e-4);
    let d = rel / dist;
    let sun = g.sun.xyz;
    let wet = pv(P_WETNESS) * (0.35 + 0.65 * max(face.y, 0.0));
    let rough = clamp(mix(s.rough, 0.25, wet * 0.8), 0.05, 1.0);
    let alb = s.alb * mix(1.0, 0.6, wet * (1.0 - s.coat));
    let ndl = max(dot(s.n, sun), 0.0);
    var vis = 0.0;
    if (hills > 0.002 && sun.y > -0.01 && ndl > 0.0 && dot(face, sun) > 0.0) {
        vis = shadow_k(sun_vis(wp + face * (0.05 + dist * 0.0006), px)) * hills;
    }
    let round_ = open_sky(p + face * 1.5);
    let open = round_.x;
    var gi = gi_at(wp, max(round_.y, 0.1) + 0.3, s.n);
    // (streets are grey, not green: so is what they throw back)
    gi.up = luma(gi.up) * vec3<f32>(0.90, 0.86, 0.80);
    // (where the rays have looked round already, the map does not take away a second time)
    // (between houses half of what comes down has been on their walls first: it is not as blue as the sky)
    gi.down = mix(gi.down, luma(gi.down) * vec3<f32>(1.03, 0.98, 0.92), 0.25 + 0.40 * (1.0 - open));
    let sky_left = mix(mix(0.42, 1.0, open), 1.0, gi.w);
    let bounced = g.amb_gnd.rgb * ((1.0 - open) * 0.35 * (1.0 - gi.w));
    let around = amb_of(gi, s.n) * (s.ao * sky_left) + bounced * s.ao;
    var col = alb * (1.0 - s.metal) * (sun_col() * (ndl * vis * mix(1.0, s.ao, 0.5)) + around + lamp_light(p, s.n) * mix(1.0, s.ao, 0.5));
    // the sun itself in it
    let h = normalize(sun - d);
    let nh = max(dot(s.n, h), 0.0);
    let nv = max(-dot(s.n, d), 0.03);
    let a2 = rough * rough * rough * rough;
    let den = nh * nh * (a2 - 1.0) + 1.0;
    let f0 = mix(vec3<f32>(0.04), alb, s.metal);
    let vh = pow(1.0 - max(dot(h, sun), 0.0), 5.0);
    let spec = a2 / (den * den) * 0.25 / max(ndl * 0.8 + 0.2, 0.05) / max(nv * 0.8 + 0.2, 0.05);
    col += sun_col() * (f0 + (1.0 - f0) * vh) * min(spec * ndl * vis, 8.0) * mix(1.0, 0.35, s.metal);
    // and the world round about, where it is smooth enough to show it
    let shine = max(max(s.coat, s.metal), wet * smoothstep(0.35, 0.9, s.n.y));
    if (shine > 0.01) {
        let fr = f0 + (1.0 - f0) * pow(1.0 - nv, 5.0) * (1.0 - 0.7 * rough);
        let r = reflect(d, s.n);
        col = col * (1.0 - fr * s.coat) + mirrored(p, r, open) * fr * (shine * mix(1.0, s.ao, 0.6));
        // lamps lie on wet asphalt and lacquer as long streaks
        if (g.sun.y < 0.09) { col += lamp_light(p + r * 3.0, normalize(r + s.n)) * fr * shine * 0.5; }
    }
    return fogged(col, dist, d) + s.glow / g.amb_sky.w;
}
fn hills_at(rel: vec3<f32>) -> f32 {
    if (g.sun.y <= -0.01) { return 0.0; }
    let l = land_light(world_of(rel) + vec3<f32>(0.0, 2.0, 0.0));
    return l.x * l.y;
}
// one of the names: at runs over the plate from 0 to 1, down and to the right
fn name_at(k: u32, at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(names_t));
    let cell = vec2<f32>(size.x / 8.0, 56.0);
    let o = vec2<f32>(f32(k % 8u), f32(k / 8u)) * cell;
    let q = o + clamp(at, vec2<f32>(0.0), vec2<f32>(1.0)) * cell;
    return textureSampleGrad(names_t, s_smp, q / size, dx * cell / size, dy * cell / size).r;
}
