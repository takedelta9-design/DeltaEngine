// One sward. Grass has a single amount at every place: so many square metres of blade per square metre of ground. Each bit of it is either
// drawn as a blade (grass.wgsl) or counted in a haze of grass over the ground (sward_haze, called by shade_ground), never both and never
// neither. Light passing randomly placed blades falls off as exp(-density x path), and exp(-a) exp(-b) = exp(-(a + b)): however the amount is
// split, the same part of the ground stays hidden. So there is no distance at which one kind of grass ends and another begins.
//
// Blades stand on GL nested square grids around the camera, cells from 1/16 m up, each grid twice as coarse as the one before. Every grid
// reaches from your feet to its own range, so they overlap instead of meeting, and a blade is the same blade for as long as it is there.
const GN: u32 = 320u;             // cells per side of a grid
const GL: u32 = 7u;               // grids
const SW_HALF: f32 = 0.0035;      // half width of a blade at its foot, on average
const SW_FILL: f32 = 1.2;         // the haze always holds this much more than the blades at your feet: shoots too small to draw
const SW_A: f32 = 4.91;           // blade area per m2 of ground and metre of sward: 1365 blades per m2, 4.9 mm wide on average
// slots run from the coarsest grid to the finest: from high up the fine ones are left out (main.rs)
fn grass_level(slot: u32) -> u32 { return GL - 1u - slot / (GN * GN); }
fn grass_size(level: u32) -> f32 { return 0.0625 * f32(1u << level); }
fn grass_range(level: u32) -> f32 { return grass_size(level) * (f32(GN) * 0.5 - 4.0) * 0.97; }
// the world cell a slot holds while the camera is where it is
fn grass_cell_at(slot: u32, level: u32, csz: f32) -> vec2<i32> {
    let n = i32(GN);
    let inv_csz = 1.0 / csz;
    let sl = slot - (GL - 1u - level) * (GN * GN);
    let gy = sl / GN;
    let gx = sl - gy * GN;
    let base = vec2<i32>(floor(g.cam_pos.xz * inv_csz)) - vec2<i32>(n / 2);
    let dd = vec2<i32>(i32(gx), i32(gy)) - base;
    return base + vec2<i32>(((dd.x % n) + n) % n, ((dd.y % n) + n) % n);
}
fn grass_cell(slot: u32) -> vec2<i32> {
    let level = grass_level(slot);
    return grass_cell_at(slot, level, grass_size(level));
}
// each blade thins away at a distance of its own; r = 0..1. sward_drawn knows the average of this (fitted)
fn blade_left(level: u32, r: f32, dist: f32) -> f32 {
    let e = grass_range(level) * (0.50 + 0.45 * r);
    return 1.0 - smoothstep(0.75 * e, e, dist);
}
// no blade is drawn thinner than about a pixel
fn blade_least(dist: f32) -> f32 { return dist * (g.cam_up.w / g.cam_fwd.w) * 0.9; }
// and those left standing farther out are a little broader, so more of the sward is blades and less of it haze
fn blade_wide(dist: f32) -> f32 { return 1.0 + 0.6 * smoothstep(4.0, 14.0, dist); }
// how much of the blades' area is drawn at a distance; 1 = all of it
fn sward_drawn(dist: f32) -> f32 {
    if (dist >= grass_range(GL - 1u) * 0.90) { return 0.0; }
    var f = 0.99993896;
    if (dist > grass_range(0u) * 0.36) {
        f = 0.0;
        var w = 0.75;
        var inv_r = 1.0 / grass_range(0u);
        for (var l = 0u; l < GL; l++) {
            f += w * (1.0 - smoothstep(0.36, 0.90, dist * inv_r));
            inv_r *= 0.5;
            w *= 0.25;
        }
    }
    return f * max(blade_wide(dist), blade_least(dist) * (1.0 / SW_HALF)) * min(pv(P_GRASS_DETAIL), 1.0);
}
fn sward_left(dist: f32) -> f32 { return max(1.0 - sward_drawn(dist) * (1.0 / SW_FILL), 0.0); }

// ---- what grows where
fn shore_w(h0: f32, ptch: f32) -> f32 { return 1.0 - smoothstep(0.8, 2.1, h0 + (ptch - 0.5) * 0.9); }
fn trail_w(xz: vec2<f32>) -> f32 { return 1.0 - smoothstep(0.004, 0.011, abs(fbm(xz * 0.0031 + vec2<f32>(3.0, 91.0), 3) - 0.5)); }
// x = how much of the ground grass covers, y = how dry it is. A cheaper restatement of the grass weight shade_ground computes: wet open land,
// the drier savanna in tufts, alpine turf up to a little above the trees. fp = pixel footprint for the noise
fn grass_cover(xz: vec2<f32>, h0: f32, slope_t: f32, cm: vec2<f32>) -> vec2<f32> { return grass_cover_f(xz, h0, slope_t, cm, 0.0); }
fn grass_cover_pre(xz: vec2<f32>, h0: f32, slope_t: f32, cm: vec2<f32>, fp: f32, big: f32, pat2: f32, ptch: f32, dens0: f32) -> vec2<f32> {
    let tl = lw_lines(xz).x;
    let mo = cm.y + (big - 0.5) * 0.05;
    let arid = 1.0 - smoothstep(0.19, 0.33, mo);
    let semi = (1.0 - arid) * (1.0 - smoothstep(0.36, 0.52, mo));
    let humid = max(1.0 - arid - semi, 0.0);
    let alp = smoothstep(tl - 90.0, tl + 70.0, h0 + (big - 0.5) * 90.0);
    let dry = clamp(pv(P_DRYNESS) + semi * 0.85 + alp * 0.35 + (big - 0.5) * 0.30 + (0.50 - cm.y) * 0.5, 0.0, 1.0);
    let slope_k = 1.0 - smoothstep(0.10, 0.30, slope_t);
    if (slope_k <= 0.0) { return vec2<f32>(0.0, dry); }
    var c = semi * 0.45 * smoothstep(0.30, 0.60, pat2);
    if (humid > 0.0 && alp < 1.0) {
        let open = 1.0 - smoothstep(0.28, 0.72, dens0);
        let soil = smoothstep(0.62, 0.86, pat2);
        c += humid * mix(0.2, 1.0, open) * (1.0 - 0.8 * soil);
    }
    c = c * (1.0 - alp) + alp * 0.6 * smoothstep(0.35, 0.65, pat2) * (1.0 - smoothstep(tl + 60.0, tl + 260.0, h0));
    c *= slope_k;
    // nothing grows where the ground shader has put beach or a trodden path (the same two rules)
    if (c > 0.0 && above_w < 5.0) {
        let dryland = 1.0 - shore_w(above_w, ptch);
        c *= smoothstep(0.45, 0.95, dryland);
    }
    if (c > 0.0 && big > 0.35 && fp < 3.0) {
        c *= 1.0 - 0.85 * trail_w(xz) * smoothstep(0.35, 0.6, big) * (1.0 - smoothstep(0.6, 3.0, fp));
    }
    return vec2<f32>(clamp(c, 0.0, 1.0), dry);
}
fn grass_cover_f(xz: vec2<f32>, h0: f32, slope_t: f32, cm: vec2<f32>, fp: f32) -> vec2<f32> {
    let big = vn(xz + vec2<f32>(6130.0, 970.0), 0.0031, fp);
    let pat2 = vn(xz + vec2<f32>(2100.0, 470.0), 0.019, fp);
    let ptch = vn(xz, 0.045, fp) * 0.65 + vn(xz, 0.33, fp) * 0.35;
    return grass_cover_pre(xz, h0, slope_t, cm, fp, big, pat2, ptch, tree_dens_c(xz, h0, 0.0, cm));
}
// blades gather in tufts; where cover is thin only the tufts are left, with bare ground between them
fn sward_tuft(xz: vec2<f32>, fp: f32) -> f32 { return vn(xz, 2.1, fp) * 0.65 + vn(xz + vec2<f32>(73.0, 5.0), 0.55, fp) * 0.35; }
// the share of blades that stand at a place; what the noise loses to the pixel's size comes back as a softer threshold
fn sward_dens(tuft: f32, cover: f32, fp: f32) -> f32 {
    let lost = 0.20 * smoothstep(0.08, 0.30, fp) + 0.08 * smoothstep(0.4, 1.0, fp);
    let c = tuft * 0.85 + 0.11;
    return smoothstep(c - 0.11 - lost, c + 0.11 + lost, cover) * smoothstep(0.0, 0.08, cover) * pv(P_GRASS_DENSITY);
}
// height of the tallest blades
fn sward_tall(xz: vec2<f32>, dry: f32, fp: f32) -> f32 {
    return 1.35 * pv(P_GRASS_HEIGHT) * (0.55 + 0.5 * vn(xz, 0.11, fp) + 0.5 * vn(xz + vec2<f32>(385.0, 692.0), 0.013, fp)) * mix(1.0, 0.7, dry);
}
// its colour, with the drifts of tone the bare ground around it has
fn sward_colour_pre(xz: vec2<f32>, cm: vec2<f32>, dry: f32, fp: f32, big: f32, pat2: f32, drift: f32) -> vec3<f32> {
    // thin and dry places are yellower, lush ones deeper green
    let hue = clamp((vn(xz + vec2<f32>(812.0, 64.0), 0.027, fp) - 0.5) * 1.4 + (drift - 1.0) * 1.2, -0.6, 0.6);
    return grass_colour(xz, cm, dry, fp) * (0.84 + 0.20 * big + 0.12 * pat2) * drift * (vec3<f32>(1.0) + vec3<f32>(0.42, 0.10, -0.05) * hue);
}
fn sward_colour(xz: vec2<f32>, cm: vec2<f32>, dry: f32, fp: f32) -> vec3<f32> {
    let big = vn(xz + vec2<f32>(6130.0, 970.0), 0.0031, fp);
    let pat2 = vn(xz + vec2<f32>(2100.0, 470.0), 0.019, fp);
    return sward_colour_pre(xz, cm, dry, fp, big, pat2, soft_drift(xz, fp));
}

// the share of blades that have dried, and their colour
fn sward_straw(dry: f32) -> f32 { return 0.035 + 0.25 * dry; }
const STRAW: vec3<f32> = vec3<f32>(0.25, 0.215, 0.110);

// ---- light, the same for a blade and for the haze
// blade area seen per area of blade: upright blades show their edge from above and their face from the side. mu = cosine to the vertical
fn sward_g(mu: f32) -> f32 { return 0.30 + 0.34 * sqrt(max(1.0 - mu * mu, 0.0)); }
// the light of a piece of grass at the share u of the sward's height. area: blade area per m2 of ground; face: x light on the side that is
// seen, y light coming through from the other side, both 0..1; sun_: what else leaves of the sun; map: x shade from a shadow map, y its weight
fn sward_light(alb0: vec3<f32>, u: f32, area: f32, d: vec3<f32>, face: vec2<f32>, sun_: f32, map: vec2<f32>, amb: vec3<f32>) -> vec3<f32> {
    let sun = g.sun.xyz;
    let over = area * (1.0 - u) * (1.0 - u);                          // blade area above this height
    let alb = alb0 * mix(vec3<f32>(0.80, 0.82, 0.72), vec3<f32>(1.35, 1.28, 0.95), u);
    let sky = 0.14 + 0.86 * exp2(-over * (0.62 * 1.44269504));
    if (sun_ <= 0.001 || sun.y <= -0.01) {
        return alb * (amb * sky);
    }
    let mus = max(sun.y, 0.06);
    let ts = over * sward_g(mus) / mus;
    let muv = max(abs(d.y), 0.06);
    let tv = over * sward_g(muv) / muv;
    // seen along the sunbeams, whatever is in view is also in the sun (the bright spot around your own shadow): the two paths share gaps
    let x = sqrt(max(2.0 - 2.0 * dot(-d, sun), 1.0e-5)) * (1.0 / 0.22);
    let both = (1.0 - exp2(-x * 1.44269504)) / x;
    var s = exp2(-max(ts - sqrt(ts * tv) * both, 0.0) * 1.44269504);
    s = mix(s, map.x, map.y);
    s = s * 0.86 + 0.14 * exp2(-ts * (0.35 * 1.44269504));                            // light scattered from blade to blade reaches further down
    return alb * (sun_col() * ((vec3<f32>(1.0) * face.x + vec3<f32>(1.05, 1.15, 0.48) * face.y) * (1.35 * s * sun_)) + amb * sky);
}
// the same two faces averaged over blades turned every way
fn sward_faces(d: vec3<f32>) -> vec2<f32> {
    let c = clamp(dot(-d, g.sun.xyz), -1.0, 1.0);
    let b = acos(c);
    let s = sqrt(max(1.0 - c * c, 0.0));
    return vec2<f32>(s + (PI - b) * c, s - b * c) * (0.6667 / PI);
}
// a gust lays the blades over and they shine lighter: bands that run over the meadow (drift synced with gust_at in common.wgsl)
fn sward_gust(xz: vec2<f32>, fp: f32) -> f32 {
    let tm = g.cam_pos.w;
    return 1.0 + (vn(xz + vec2<f32>(tm * (0.55 / 0.045), tm * (0.21 / 0.045)), 0.045, fp) - 0.5) * 0.45 * min(pv(P_WIND), 1.5);
}
// where wildflowers grow
fn sward_flowers(xz: vec2<f32>, dry: f32) -> f32 { return smoothstep(0.56, 0.80, vnoise(xz * 0.012 + vec2<f32>(10.9, 0.9))) * (1.0 - dry); }
// which blades carry a flower; key3 = the blade's third hash, amount = the cell's flowers as stored (8 bits). grass.wgsl draws them and
// grassgen.wgsl lists those whose petals are drawn close by: both must pick the same ones
fn sward_is_flower(key3: u32, amount: u32) -> bool { return f32(key3 >> 20u) * (1.0 / 4095.0) < 0.045 * (f32(amount) * (1.0 / 255.0)); }
struct Haze { col: vec3<f32>, t: f32, sun: f32, sky: f32 }            // its light, and what it leaves of the view, the sun and the sky at the ground
// the undrawn grass between the eye and the ground at wp
fn sward_haze(lp: vec3<f32>, d: vec3<f32>, ng: vec3<f32>, dist: f32, fp: f32, cover: f32, tall: f32, alb: vec3<f32>, sun_: f32, amb: vec3<f32>, seed: f32) -> Haze {
    let wp = abs_l(lp);
    let mu = clamp(-dot(d, ng), 0.02, 1.0);
    let left = sward_left(dist);
    let gv = sward_g(mu) / mu;
    let sun = g.sun.xyz;
    let sun_lit = sun_ > 0.001 && sun.y > -0.01;
    let draw_haze = left > 0.001;
    let mus = max(sun.y, 0.06);
    let gm_mus = sward_g(mus) / mus;
    var face = vec2<f32>(0.0);
    var gust = 1.0;
    var sun_face_c = vec3<f32>(0.0);
    var k_sh = 0.0;
    if (draw_haze) {
        if (sun_lit) {
            face = sward_faces(d);
            sun_face_c = sun_col() * ((vec3<f32>(1.0) * face.x + vec3<f32>(1.05, 1.15, 0.48) * face.y) * (1.35 * sun_));
            let muv = max(abs(d.y), 0.06);
            let gm_muv = sward_g(muv) / muv;
            let x = sqrt(max(2.0 - 2.0 * dot(-d, sun), 1.0e-5)) * (1.0 / 0.22);
            let both = (1.0 - exp2(-x * 1.44269504)) / x;
            k_sh = max(gm_mus - sqrt(gm_mus * gm_muv) * both, 0.0);
        }
        gust = sward_gust(wp.xz, fp);
    }
    let back = d.xz * (tall / mu);                                    // from the ground to the top of the sward along the ray
    let fs = max(fp, min(length(back) * 0.07, 0.22));                 // a slice is seen at a slant: it stands for a piece of this length
    var o = Haze(vec3<f32>(0.0), 1.0, 1.0, 1.0);
    // strands only where cover is thin: in a full meadow nobody sees them, and the ground under it would have to be shaded through the gaps
    let thin = 1.0 - smoothstep(0.55, 0.90, cover);
    let far_tuft = fs >= 1.0;
    let a_far = select(0.0, SW_A * SW_FILL * tall * sward_dens(0.5, cover, fs), far_tuft);
    let strand_on = thin > 0.0 && fp < 0.046;
    var sum = 0.0;
    var u1 = 1.0;
    for (var i = 0; i < 4; i++) {
        let u0 = max(0.72 - 0.24 * f32(i), 0.0);
        let um = 0.5 * (u0 + u1);
        let way = back * mix(u0, u1, seed);
        let q = wp.xz - way;                     // anywhere in the slice, another place in every pixel: no stripes
        var tuft = 0.5;
        var a = a_far;
        if (!far_tuft) {
            tuft = sward_tuft(q, fs);
            a = SW_A * SW_FILL * tall * sward_dens(tuft, cover, fs);
        }
        sum += a * (u1 - u0);
        if (draw_haze && o.t > 0.001) {
            // where the tuft noise is low the blades are short (grassgen.wgsl); close by the haze is made of strands
            let hf = 0.50 + 0.5 * tuft;
            let v0 = 1.0 - min(u0 / hf, 1.0);
            let v1 = 1.0 - min(u1 / hf, 1.0);
            var strand = 1.0;
            if (strand_on) { strand = mix(1.0, clamp((vl(lp.xz - way, 31.0, fp) + vl(lp.xz - way, 12.0, fp) - 1.0) * 2.4 + 0.5, 0.0, 1.0) * 2.0, thin); }
            let w = o.t * (1.0 - exp2(-a * strand * left * gv * (v0 * v0 - v1 * v1) * 1.44269504));
            if (w > 0.001) {
                let over = a * (1.0 - um) * (1.0 - um);
                let alb_u = alb * ((0.87 + 0.36 * tuft) * mix(vec3<f32>(0.80, 0.82, 0.72), vec3<f32>(1.35, 1.28, 0.95), um));
                let sky_u = 0.14 + 0.86 * exp2(-over * (0.62 * 1.44269504));
                var lit_u = amb * sky_u;
                if (sun_lit) {
                    let s_u = exp2(-over * k_sh * 1.44269504) * 0.86 + 0.14 * exp2(-over * gm_mus * (0.35 * 1.44269504));
                    lit_u += sun_face_c * s_u;
                }
                o.col += (w * gust) * (alb_u * lit_u);
                o.t -= w;
            }
        }
        u1 = u0;
    }
    if (sun_lit) {
        let sum_g = sum * gm_mus;
        o.sun = exp2(-sum_g * 1.44269504) * 0.86 + 0.14 * exp2(-sum_g * (0.35 * 1.44269504));
    }
    o.sky = 0.14 + 0.86 * exp2(-sum * (0.62 * 1.44269504));
    return o;
}
