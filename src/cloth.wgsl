// Cloth in the character studio. Comes after human.wgsl in the same module, so it has the studio's lamps, shadow and noise.
// A woven cloth: threads cross over and under each other; each catches the light along its own run. From afar only the
// softness of it is left: no sharp shine, a pale edge where the fibres stand against the light.
struct CV {
    @builtin(position) clip: vec4<f32>,
    @location(0) p: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) b: vec3<f32>,     // the same point of the garment at rest: the weave is fixed to that
    @location(3) bn: vec3<f32>,
    @location(4) col: vec3<f32>,
    @location(5) panel: vec4<f32>,
    @location(6) @interpolate(flat) trim: vec4<f32>,
    @location(7) @interpolate(flat) motif: vec4<f32>,
    @location(8) @interpolate(flat) finish: vec4<f32>,
    @location(9) sq: vec3<f32>,    // how it is squeezed and pulled: xx yy zz, xy xz yz of the strain (tailoring.rs)
    @location(10) sr: vec3<f32>,
    @location(11) g: vec3<f32>,    // across and along the cloth as it was cut, metres; 1: a sleeve, laid along the arm
}
@vertex
fn vs_cloth(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) b: vec3<f32>, @location(3) bn: vec3<f32>, @location(4) col: vec3<f32>,
    @location(5) panel: vec4<f32>, @location(6) trim: vec4<f32>, @location(7) motif: vec4<f32>, @location(8) finish: vec4<f32>, @location(9) sq: vec3<f32>, @location(10) sr: vec3<f32>, @location(11) g: vec3<f32>) -> CV {
    return CV(u.vp * vec4<f32>(p, 1.0), p, n, b, bn, col, panel, trim, motif, finish, sq, sr, g);
}
@vertex
fn vs_cloth_sun(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>) -> @builtin(position) vec4<f32> {
    return u.sun * vec4<f32>(p - n * 0.0015, 1.0);
}
// a top without sleeves: metres to the edge of its armhole, less than nothing in the hole (tailoring.rs `lay`)
fn armhole(z: f32) -> f32 {
    return select(1.0, -10.0 - z, z < -5.0);
}
// height of a plain weave (0..1), and which way the thread on top runs (0 across, 1 along)
fn weave(q: vec2<f32>) -> vec2<f32> {
    let c = floor(q);
    let f = fract(q) - 0.5;
    let over = f32((i32(c.x) + i32(c.y)) & 1);
    let cx = cos(f.x * 3.14159265);
    let cy = cos(f.y * 3.14159265);
    // cos(2t) = 2*cos(t)^2 - 1 -> 0.55 + 0.45*cos(2t) = 0.10 + 0.90*cos(t)^2
    let top = mix(cy * (0.10 + 0.90 * cx * cx), cx * (0.10 + 0.90 * cy * cy), over);
    return vec2<f32>(top, over);
}
// Smooth periodic prints with a pixel footprint in units of the repeat.
fn ink(x:f32, width:f32, aa:f32) -> f32 {
    return 1.0-smoothstep(width-aa,width+aa,abs(x));
}
fn stripe(x:f32, width:f32, aa:f32) -> f32 {
    return ink(fract(x+0.5)-0.5,width,aa);
}
fn print_mask(kind:f32, uv:vec2<f32>, aa:f32) -> f32 {
    if (kind < 0.5) { return 0.0; }
    if (kind < 1.5) { return stripe(uv.y, 0.18, aa); }
    if (kind < 2.5) { return (stripe(uv.x, 0.18, aa) + stripe(uv.y, 0.18, aa)) * 0.5; }
    if (kind < 3.5) {
        let ax = stripe(uv.x, 0.18, aa);
        let ay = stripe(uv.y, 0.18, aa);
        let thin = max(stripe(uv.x + 0.31, 0.024, aa), stripe(uv.y + 0.31, 0.024, aa));
        return clamp(0.44 * (ax + ay) + 0.72 * thin, 0.0, 1.0);
    }
    let cell = abs(fract(uv) - 0.5);
    if (kind < 4.5) { return ink(length(cell), 0.15, aa); }
    let lozenge = cell.x + cell.y;
    return max(ink(lozenge, 0.39, aa), 0.67 * ink(lozenge - 0.5, 0.018, aa));
}
// Cloth hardly shortens: squeezed, it stands up in folds across the way it is squeezed, and as high as the length it has to get rid of.
// So the folds at an elbow, a knee or a bent waist come and go with the pose. Six directions that do not depend on any seam are each asked
// how much they are squeezed. Returns (height in metres, valley depth 0..1, dh/dx, dh/dy) analytically.
// cotton, linen, silk, denim, wool, leather: from fold to fold in metres, how sharp their backs are
const FOLD_L: array<f32, 6> = array<f32, 6>(0.030, 0.026, 0.021, 0.042, 0.052, 0.036);
const FOLD_S: array<f32, 6> = array<f32, 6>(1.3, 2.4, 1.0, 1.7, 1.0, 2.0);
const FOLD_AX: array<vec3<f32>, 6> = array<vec3<f32>, 6>(
    vec3<f32>(0.0, 0.5257, 0.8507),
    vec3<f32>(0.0, 0.8507, -0.5257),
    vec3<f32>(0.5257, 0.8507, 0.0),
    vec3<f32>(-0.5257, 0.8507, 0.0),
    vec3<f32>(0.8507, 0.0, 0.5257),
    vec3<f32>(0.8507, 0.0, -0.5257),
);
const CLOTH_THREAD: array<f32, 6> = array<f32, 6>(0.00055, 0.00085, 0.00031, 0.00087, 0.0018, 0.00045);
const CLOTH_DRINKS: array<f32, 6> = array<f32, 6>(1.0, 0.95, 0.80, 0.85, 0.75, 0.18);
const CLOTH_TURN: array<f32, 6> = array<f32, 6>(0.15, 0.12, 0.05, 0.08, 0.32, 0.0);
const CLOTH_FUZZ: array<f32, 6> = array<f32, 6>(0.26, 0.20, 0.44, 0.14, 0.64, 0.035);
const CLOTH_ROUGH: array<f32, 6> = array<f32, 6>(0.56, 0.62, 0.25, 0.51, 0.71, 0.29);
const CLOTH_SPEC: array<f32, 6> = array<f32, 6>(0.42, 0.35, 1.0, 0.52, 0.26, 1.14);
const CLOTH_GLEAM: array<f32, 6> = array<f32, 6>(0.0, 0.0, 0.50, 0.0, 0.0, 1.0);

fn folds3(b: vec3<f32>, bx: vec3<f32>, by: vec3<f32>, bn: vec3<f32>, sq: vec3<f32>, sr: vec3<f32>, material: u32) -> vec4<f32> {
    let len = FOLD_L[material];
    let inv_len = 6.2831853 / len;
    let sh = FOLD_S[material];
    let k_sum = len * 0.31830989;
    let all = sq.x + sq.y + sq.z;
    var sum = 0.0;
    var dip = 0.0;
    var dsum = vec2<f32>(0.0);
    var wt = 1.0e-6;
    for (var k = 0; k < 6; k++) {
        let ax = FOLD_AX[k];
        let t = ax - bn * dot(ax, bn);
        let tl = dot(t, t);
        if (tl < 0.12) { continue; }
        let d = t * inverseSqrt(tl);
        let along = dot(sq, d * d) + 2.0 * (sr.x * d.x * d.y + sr.y * d.x * d.z + sr.z * d.y * d.z);
        // what is pulled one way grows narrower the other
        let gone = max(0.30 * max(all - along, 0.0) - along - 0.018, 0.0);
        if (gone <= 0.0) { continue; }
        let w = gone * gone * gone * tl;
        let kf = f32(k);
        let bend = n3(b * 10.0 + kf * 7.3) * 5.0 + n3(b * 31.0 + kf * 3.1) * 1.5;
        let phase = dot(b, ax) * inv_len + bend;
        let wave = 0.5 + 0.5 * sin(phase);
        let ends = 0.30 + 0.70 * smoothstep(0.25, 0.65, n3(b * 17.0 + kf * 5.7));       // none of them runs all the way round
        var back = 0.0;
        var dback = 0.0;
        let cph = cos(phase);
        if (sh == 1.0) {
            back = wave;
            dback = 0.5 * cph;
        } else if (sh == 2.0) {
            back = wave * wave;
            dback = wave * cph;
        } else if (wave > 1.0e-5) {
            back = pow(wave, sh);
            dback = (back * (0.5 * sh) / wave) * cph;
        }
        let amp = w * ends * k_sum * sqrt(min(gone, 0.22));
        sum += amp * back;
        dsum += vec2<f32>(dot(bx, ax), dot(by, ax)) * (amp * dback * inv_len);
        dip += w * (1.0 - back) * ends * smoothstep(0.0, 0.10, gone);
        wt += w;
    }
    let inv_wt = 1.0 / wt;
    return vec4<f32>(sum, dip, dsum.x, dsum.y) * inv_wt;
}
struct Finish { alb:vec3<f32>, normal:vec3<f32>, gloss:f32, hardware:f32, cave:f32, warp:vec3<f32>, foot:f32 }
fn fabric(v:CV,n:vec3<f32>) -> Finish {
    let px = dpdx(v.p);
    let py = dpdy(v.p);
    let b3x = dpdx(v.b);
    let b3y = dpdy(v.b);
    let lpx = length(px);
    let lpy = length(py);
    let foot = max(lpx, lpy);
    let bn = v.bn * inverseSqrt(max(dot(v.bn, v.bn), 1.0e-12));
    // the weave lies in the cloth as it was cut: seen along whichever axis the cloth faces most
    let a = abs(bn);
    var q = v.b.xy;
    if (a.x > a.y && a.x > a.z) { q = v.b.zy; } else if (a.y > a.z) { q = v.b.xz; }
    let sleeve = v.g.z > 0.5;
    if (sleeve) { q = v.g.xy; }
    let gw = fwidth(v.g.xy);
    let bx = dpdx(q);
    let by = dpdy(q);
    let plain = v.finish.w < 0.0;
    let material = min(u32(max(v.trim.w, 0.0)), 5u);
    let thread = CLOTH_THREAD[material];
    var nb = n;
    var alb = v.col;
    var run = 0.5;
    var s = 0.0;
    var hardware = 0.0;
    var cave = 0.0;
    var relief = 0.0;
    if (!plain) {
        s = seen(thread, foot) * select(1.0, 0.0, material == 5u);
        if (s > 0.0) {
            let inv_th = 1.0 / thread;
            let h0 = weave(q * inv_th);
            let dh = vec2<f32>(weave((q + bx) * inv_th).x - h0.x, weave((q + by) * inv_th).x - h0.x) * (thread * 0.42 * s);
            let lim = 0.6 * vec2<f32>(lpx, lpy);
            nb = bump(n, px, py, clamp(dh, -lim, lim));
            alb *= mix(1.0, 0.62 + 0.38 * h0.x, s);     // between the threads it is dark
            run = h0.y;
        }
        // yarn is never quite even: faint streaks along both runs of thread, and a little of everything
        let s_streak = seen(0.0012, foot);
        var streak = 0.0;
        if (s_streak > 0.0) {
            streak = (n3(vec3<f32>(q.x * 2600.0, q.y * 45.0, 1.0)) + n3(vec3<f32>(q.x * 45.0, q.y * 2600.0, 5.0)) - 1.0) * s_streak;
        }
        alb *= 1.0 + 0.10 * streak + 0.07 * (n3(v.b * 90.0) - 0.5);
        // A projected print stays attached to the cut, even when the pose changes.
        // Warp the cross-grain at the sides to keep the repeat readable there.
        let aa = clamp(foot, 0.00015, 0.008);
        let front_panel = smoothstep(0.29, 0.64, v.panel.z);
        let pocket_size = v.finish.z;
        let pocket = front_panel * smoothstep(0.02, 0.12, pocket_size);
        let motif_vis = select(0.0, seen(v.motif.y, foot), v.motif.y > 1.0e-5);
        var mask = 0.0;
        if (v.motif.x >= 0.5 && v.motif.y > 1.0e-5 && (v.motif.z * motif_vis > 0.001 || pocket > 0.001)) {
            let inv_my = 1.0 / v.motif.y;
            // (where a sleeve is set in, the print of the one runs into that of the other within a thumb's breadth: blurred there)
            mask = print_mask(v.motif.x, v.g.xy * inv_my, clamp(0.7 * max(gw.x, gw.y) * inv_my, min(aa * inv_my, 0.22), 0.45));
        }
        let contrast = v.trim.rgb;
        alb = mix(alb, contrast, v.motif.z * mask * motif_vis);
        let edge = min(v.panel.x, armhole(v.g.z));
        let binding = v.motif.w * 0.042;
        var facing = 0.0;
        if (v.motif.w > 0.001) {
            facing = ink(edge, binding, aa) * smoothstep(0.0, 0.05, v.motif.w);
        }
        // (the seam at the side, from the armpit down)
        let side = ink(v.panel.z, 0.024, aa * 6.0) * smoothstep(0.17, 0.23, v.panel.w);
        var stitch = 0.0;
        if (v.finish.x > 0.001) {
            let threadline = ink(edge - binding - 0.0035, 0.00064, aa);
            let dash = stripe((v.b.x + v.b.y + v.b.z) * (1.0 / 0.005), 0.32, min(0.25, aa * 170.0));
            stitch = clamp(threadline + side, 0.0, 1.0) * v.finish.x * (0.38 + 0.62 * dash);
        }
        let trim_col = mix(alb * 0.52, contrast, 0.68);
        alb = mix(alb, trim_col, facing);
        alb = mix(alb, contrast * 1.35, stitch);
        let is_top = v.finish.w < 0.5;
        let h = v.panel.w;
        let x = abs(v.b.x);
        var placket = 0.0;
        if (v.finish.y >= 0.5 && front_panel > 0.0) {
            let length_mask = select(1.0 - smoothstep(0.12, 0.145, h), 1.0, is_top);
            let center = front_panel * length_mask;
            placket = ink(x, 0.015, aa) * center;
            let zip = step(1.5, v.finish.y);
            let teeth = ink(x, 0.003, aa) * (0.6 + 0.4 * stripe(h * (1.0 / 0.004), 0.27, min(aa * 220.0, 0.23)));
            let radius = length(vec2<f32>(x, (fract(h * (1.0 / 0.077)) - 0.5) * 0.077));
            hardware = mix(ink(radius, 0.006, aa), teeth, zip) * center;
            alb = mix(alb, v.col * 0.74, placket);
            alb = mix(alb, contrast, center * ink(x - 0.012, 0.0008, aa) * 0.75);
            alb = mix(alb, vec3<f32>(0.54, 0.43, 0.28), hardware);
        }
        // Patch pockets have their own grain, a turned welt and topstitching.
        var welt = 0.0;
        if (pocket > 0.001) {
            let pc = vec2<f32>(x - 0.086, h - select(0.113, 0.197, is_top));
            let box = abs(pc) - vec2<f32>(0.056, 0.063) * pocket_size;
            let outline = max(box.x, box.y + max(pc.y, 0.0) * abs(pc.x) * 3.5);
            welt = ink(outline, 0.0018, aa) * pocket;
            alb = mix(alb, v.col * (0.90 + 0.17 * mask), pocket * (1.0 - smoothstep(-aa, aa, outline)));
            alb = mix(alb, trim_col, welt * 0.85);
        }
        let seam = 0.0018 * facing + 0.0015 * placket + 0.002 * hardware + 0.00055 * stitch + 0.0018 * welt;
        // Narrow creases between the larger mesh folds follow the grain.
        // Bias them towards the side seams and let taut panels smooth out.
        var fine_fold = 0.0;
        let s_ff = select(0.0, seen(0.019, foot), v.panel.y > 0.001);
        if (s_ff > 0.0) {
            let rest_area = max(length(cross(b3x, b3y)), 1e-10);
            let ratio = length(cross(px, py)) / rest_area;
            let slack = clamp(1.0 + 3.4 * (1.0 - ratio), 0.15, 1.75);
            let side_weight = 1.0 - smoothstep(0.15, 0.97, abs(v.panel.z));
            let fb = select(v.b, vec3<f32>(v.g.xy, v.b.z), sleeve);
            let fold_axis = fb.y + 0.27 * abs(fb.x) - 0.14 * fb.z + 0.014 * sin(fb.z * 29.0 + fb.x * 14.0 + fb.y * 12.0);
            let gather = sin(126.0 * fold_axis + 2.6 * n3(v.b * 13.0));
            fine_fold = 0.0026 * v.panel.y * slack * smoothstep(0.0, 0.03, edge)
                * (0.17 + 0.83 * side_weight) * smoothstep(0.14, 0.98, gather) * s_ff
                * select(1.0, 0.20, v.finish.w > 1.5);
        }
        var mat_rel = 0.0;
        var twill = 0.0;
        var hide = 1.0;
        var ls = 0.0;
        if (material == 1u) {
            let s_g = seen(0.0018, foot);
            if (s_g > 0.0) { mat_rel = 0.00022 * n3(v.b * 650.0) * s_g; }
        } else if (material == 3u) {
            let s_t = seen(0.0021, foot);
            if (s_t > 0.0) {
                twill = sin((q.x - q.y) * 3050.0) * s_t;
                mat_rel = 0.000085 * twill;
            }
        } else if (material == 4u) {
            let s_r = seen(0.004, foot);
            if (s_r > 0.0) { mat_rel = 0.00029 * sin(q.x * 1580.0 + sin(q.y * 1050.0)) * s_r; }
        } else if (material == 5u) {
            // leather: small plates with creases between them
            ls = seen(0.0008, foot);
            if (ls > 0.0) {
                let plates = cells(v.b * 520.0);
                hide = smoothstep(0.02, 0.22, plates.y - plates.x);
                mat_rel = 0.00016 * hide * ls;
            }
        }
        relief = seam + fine_fold + mat_rel;
        // the folds the pose makes. Not at zips and buttons, which hold the cloth flat
        let fs = seen(0.011, foot) * (1.0 - 0.8 * placket) * (0.45 + 1.1 * v.panel.y);
        if (fs > 0.0) {
            let f4 = folds3(v.b, b3x, b3y, bn, v.sq, v.sr, material);
            let wide = 0.85 * vec2<f32>(lpx, lpy);
            nb = bump(nb, px, py, clamp(f4.zw * fs, -wide, wide));
            cave = clamp(f4.y * fs, 0.0, 1.0);
        }
        // what the yarn looks like from where one can no longer see threads
        if (material == 1u) {
            // linen: uneven yarn, thick places that run along both ways
            let s_slub = seen(0.0035, foot);
            if (s_slub > 0.0) {
                let slub = n3(vec3<f32>(q.x * 330.0, q.y * 11.0, 2.0)) * n3(vec3<f32>(q.x * 90.0, q.y * 23.0, 6.0)) + n3(vec3<f32>(q.x * 11.0, q.y * 330.0, 9.0)) * n3(vec3<f32>(q.x * 23.0, q.y * 90.0, 4.0)) - 0.5;
                alb *= 1.0 + 0.50 * slub * s_slub;
            }
        } else if (material == 3u) {
            // denim: dark warp over pale weft. The dye goes first where it is rubbed: on the backs of folds, along seams, in patches
            let rub = clamp(0.34 * smoothstep(0.35, 0.80, n3(v.b * 7.0) * 0.7 + n3(v.b * 23.0) * 0.3) + 0.40 * (1.0 - cave) * smoothstep(0.0, 0.03, -min(v.sq.y, min(v.sq.x, v.sq.z))) + 0.5 * stitch + 0.35 * ink(edge - binding, 0.006, aa), 0.0, 1.0);
            let pale = mix(vec3<f32>(lum(alb)), vec3<f32>(0.50, 0.53, 0.57), 0.35) + alb * 0.5;
            alb = mix(alb, pale, 0.07 + 0.34 * rub);
            alb *= 1.0 + 0.16 * twill * s;
        } else if (material == 4u) {
            // wool: fibres of several shades spun together
            let s_fl = seen(0.0023, foot);
            var fleck = n3(v.b * 150.0) - 0.5;
            if (s_fl > 0.0) { fleck += (n3(v.b * 430.0) - 0.5) * s_fl; }
            alb *= 1.0 + 0.34 * fleck;
        } else if (material == 5u) {
            alb *= mix(1.0, 0.62 + 0.38 * hide, ls) * (0.86 + 0.28 * n3(v.b * 19.0));
            alb = mix(alb, alb * 1.7 + 0.012, 0.5 * ink(edge, 0.004, aa) + 0.35 * (1.0 - cave) * smoothstep(0.03, 0.12, -min(v.sq.y, min(v.sq.x, v.sq.z))));
        }
        alb *= 1.0 - 0.19 * ink(edge - binding, 0.0016, aa) - 0.24 * side - 0.21 * welt;
    }
    // Keep screen-space derivatives in uniform control flow for strict Naga validation.
    let dr = vec2<f32>(dpdx(relief), dpdy(relief));
    if (!plain) {
        let lim = 0.45 * vec2<f32>(lpx, lpy);
        nb = bump(nb, px, py, clamp(dr, -lim, lim));
    }
    // which way the long threads run in the world: along the height of the cut
    let dq = bx.x * by.y - bx.y * by.x;
    let wr = (py * bx.x - px * by.x) * select(-1.0, 1.0, dq >= 0.0);
    let w2 = dot(wr, wr);
    let warp = select(vec3<f32>(0.0, 1.0, 0.0), wr * inverseSqrt(max(w2, 1.0e-30)), w2 > 1.0e-30);
    return Finish(alb, nb, run * s, hardware, cave, warp, foot);
}
// Bake the same fabric into an unlit sRGB atlas for DCC tools.
@vertex
fn vs_atlas(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) b: vec3<f32>, @location(3) bn: vec3<f32>, @location(4) col: vec3<f32>,
    @location(5) panel: vec4<f32>, @location(6) trim: vec4<f32>, @location(7) motif: vec4<f32>, @location(8) finish: vec4<f32>, @location(11) g: vec3<f32>) -> CV {
    return CV(vec4<f32>(p,1.0), b, bn, b, bn, col, panel, trim, motif, finish, vec3<f32>(0.0), vec3<f32>(0.0), g);
}
@fragment
fn fs_atlas(v:CV) -> @location(0) vec4<f32> {
    return vec4<f32>(fabric(v,normalize(v.bn)).alb,1.0);
}
// a shine that is narrow along t and wide across it: threads that lie side by side for a long way (satin)
fn ggx_thread(n: vec3<f32>, t0: vec3<f32>, w: vec3<f32>, l: vec3<f32>, at: f32, ab: f32, f0: f32) -> f32 {
    let nl = dot(n, l);
    let nv = max(dot(n, w), 0.04);
    if (nl <= 0.0) { return 0.0; }
    let tr = t0 - n * dot(t0, n);
    let t2 = dot(tr, tr);
    if (t2 <= 1.0e-12) { return 0.0; }
    let t = tr * inverseSqrt(t2);
    let b = cross(n, t);
    let hv = l + w;
    let hl2 = dot(hv, hv);
    if (hl2 <= 1.0e-6) { return 0.0; }
    let h = hv * inverseSqrt(hl2);
    let x = vec3<f32>(dot(h, t) * (1.0 / at), dot(h, b) * (1.0 / ab), dot(h, n));
    let q = dot(x, x);
    let d = 1.0 / (3.14159265 * at * ab * q * q);
    let lv = nl * length(vec3<f32>(at * dot(t, w), ab * dot(b, w), nv));
    let ll = nv * length(vec3<f32>(at * dot(t, l), ab * dot(b, l), nl));
    let omw = max(1.0 - max(dot(w, h), 0.0), 0.0);
    let omw2 = omw * omw;
    let f = f0 + (1.0 - f0) * (omw2 * omw2 * omw);
    return d * 0.5 / max(lv + ll, 1.0e-4) * f * nl;
}
@fragment
fn fs_cloth(v: CV, @builtin(front_facing) front: bool) -> Out {
    if (handed_over(v.clip.xy) || armhole(v.g.z) < 0.0) { discard; }
    let to_eye = u.eye.xyz - v.p;
    let d2 = dot(to_eye, to_eye);
    let inv_d = inverseSqrt(max(d2, 1.0e-12));
    let dist = d2 * inv_d;
    let w = to_eye * inv_d;
    var n = v.n * inverseSqrt(max(dot(v.n, v.n), 1.0e-12));
    if (dot(n, w) < 0.0) { n = -n; }
    let result = fabric(v, n);
    var alb = result.alb;
    let nb = result.normal;
    let hardware = result.hardware;
    let material = min(u32(max(v.trim.w, 0.0)), 5u);
    // the inside of a garment is seen in its own shade
    if (!front) { alb *= 0.72; }
    // water in the threads: dark and dull cloth goes darker still, its fibres lie down. Leather only gets a film
    let foot = result.foot;
    let sk = soaked(v.b, true);
    let drinks = CLOTH_DRINKS[material] * (1.0 - hardware);
    let wet = sk.y * drinks;
    if (wet > 0.001) {
        alb = mix(alb, alb * (0.20 + 0.36 * alb), smoothstep(0.0, 0.75, wet));
    }
    let cake = caked(sk.z, v.b, foot) * (1.0 - 0.6 * hardware);
    var earth = vec4<f32>(0.0);
    if (cake > 0.001) {
        earth = soil();
        alb = mix(alb, earth.rgb * (0.60 + 0.80 * n3(v.b * 61.0)) * mix(1.25, 0.60, earth.w), cake);
    }
    let l = lit(v.p, n, v.clip.xy);
    let nl = dot(nb, u.key.xyz);
    let key = key_c(v.p);
    // cloth is soft to light: it does not go black at once where it turns away
    let turn = CLOTH_TURN[material];
    var e = key * max(nl * (1.0 - turn) + turn, 0.0) * (l * (0.31830989 / (1.0 + turn)) * (1.0 - 0.30 * result.cave));
    let open = 1.0 - 0.50 * result.cave;       // down in a fold little of the sky is seen
    let soft_val = soft(v.p, nb);
    e += soft_val * open;
    // fibres standing up catch light along the edge of a fold
    let nv = max(dot(nb, w), 0.0);
    let omnv = max(1.0 - nv, 0.0);
    let omnv2 = omnv * omnv;
    let omnv4 = omnv2 * omnv2;
    let fuzz = omnv4 * CLOTH_FUZZ[material] * (1.0 - 0.85 * wet) * (1.0 - 0.7 * cake) * open;
    var sh = alb * fuzz * ((key * l * clamp(dot(n, u.key.xyz) * 0.5 + 0.5, 0.0, 1.0) + edge(v.p, n)) * 0.31830989 + soft_val);
    // a dull shine, a little stronger across the thread on top
    // (plates of leather too small to be seen one by one still spread its shine)
    let plates = select(0.0, 0.13 * (1.0 - seen(0.0008, foot)), material == 5u);
    let rough = mix(CLOTH_ROUGH[material] - 0.07 * result.gloss + plates, 0.19, hardware);
    let spec = CLOTH_SPEC[material];
    if (l > 0.001) {
        if (material == 2u) {
            // silk: long smooth threads, a band of light that runs across them, tinted by the dye
            let tint = mix(vec3<f32>(1.0), min(alb / max(lum(alb), 0.04), vec3<f32>(3.0)), 0.40);
            sh += (ggx_thread(nb, result.warp, w, u.key.xyz, 0.50, 0.19, 0.05) * 1.1 + ggx(nb, w, u.key.xyz, 0.55, 0.05) * 0.22) * key * l * tint;
        } else {
            sh += ggx(nb, w, u.key.xyz, rough, 0.04) * key * l * (spec + hardware);
        }
    }
    // smooth cloths also mirror what is round them
    let gleam = CLOTH_GLEAM[material] + hardware;
    let omnv5 = omnv4 * omnv;
    if (gleam > 0.0) {
        let fr = 0.045 + 0.70 * omnv5;
        sh += mirror(v.p, reflect(-w, nb), mix(0.42, 0.30, f32(material == 5u)) + 1.3 * plates) * fr * gleam * (1.0 - 2.0 * plates) * open;
    }
    if (sk.y + cake > 0.003) {
        sh *= 1.0 - 0.7 * cake;
        // the water on it and between its threads
        let film = sk.y * (1.0 - cake) * mix(1.0, 0.55, drinks) + cake * earth.w * 0.4;
        if (film > 0.002) {
            let fw = 0.020 + 0.60 * omnv5;
            var wet_spec = vec3<f32>(0.0);
            if (l > 0.001) {
                wet_spec = ggx(nb, w, u.key.xyz, mix(0.16, 0.34, drinks), 0.022) * key * l * 0.8;
            }
            sh += film * (wet_spec + mirror(v.p, reflect(-w, nb), 0.40) * fw * 0.8 * open);
        }
    }
    var o: Out;
    o.shine = vec4<f32>(sh + e * alb + far_rim(v.p, nb, w), 1.0);
    o.glow = vec4<f32>(0.0);       // a: nothing spreads under cloth
    o.alb = vec4<f32>(0.0, 0.0, 0.0, dist);
    return o;
}
