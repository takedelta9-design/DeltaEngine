// Infinite far field, second pass: everything beyond the generated window, marched per pixel through the clipmap (see inf.wgsl).
// It draws the land and the water as far as the eye reaches (SEE) and the canopy of the real trees out to ~19 km. The window box itself belongs to the
// terrain mesh, the impostors and the map pass (far.wgsl); depth testing keeps whichever surface is nearer in the overlap.
const IN: u32 = 1024u;
// How far the eye reaches over the land, whatever the height it looks from. The world closes on itself: from half its width on (4096 cells),
// the same land would be seen a second time behind itself
const SEE: f32 = LW_D * 4096.0 * 0.488;
@group(0) @binding(26) var<storage, read> imeta: array<vec4<f32>, 14>;
@group(0) @binding(27) var<storage, read> iout: array<vec4<f32>>;

struct SV { @builtin(position) pos: vec4<f32>, @location(0) ndc: vec2<f32> }
@vertex
fn vs_inf(@builtin(vertex_index) vi: u32) -> SV {
    var o: SV;
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0;
    // the triangle stands where this pass begins, so whatever is nearer hides it before a single ray is followed
    let edge = sqrt(1.0 + g.cam_right.w * g.cam_right.w + g.cam_up.w * g.cam_up.w);
    o.pos = vec4<f32>(p, 0.1 * edge / (f32(GRID) * CELL * 0.5 - 1500.0 - 200.0), 1.0);
    o.ndc = p;
    return o;
}
fn covers(l: u32, xz: vec2<f32>, want: f32) -> bool {
    let m = imeta[l];
    return m.z >= want && max(abs(xz.x - m.x), abs(xz.y - m.y)) < 0.46 * f32(IN) * m.z;
}
fn inf_pick_from(xz: vec2<f32>, want: f32, start_l: u32) -> u32 {
    for (var l = start_l; l < 7u; l++) {
        if (covers(l, xz, want)) { return l; }
    }
    return 7u;
}
// smallest level whose texel is at least `want` wide and that covers xz; 7 = none
fn inf_pick(xz: vec2<f32>, want: f32) -> u32 { return inf_pick_from(xz, want, 0u); }
fn inf_at(xz: vec2<f32>, l: u32) -> vec4<f32> {
    if (l >= 7u) { return vec4<f32>(-1.0e4); }
    let u = vec2<i32>(floor(xz * (1.0 / imeta[l].z)));
    let s = vec2<u32>(u & vec2<i32>(1023));
    return iout[l * IN * IN + s.y * IN + s.x];
}
// ground height, bilinear in level l
fn inf_h(xz: vec2<f32>, l: u32) -> f32 {
    if (l >= 7u) { return -1.0e4; }
    let q = xz * (1.0 / imeta[l].z) - 0.5;
    let fl = floor(q);
    let f = q - fl;
    let i = vec2<i32>(fl);
    let x0 = u32(i.x & 1023);
    let x1 = u32((i.x + 1) & 1023);
    let y0 = u32(i.y & 1023);
    let y1 = u32((i.y + 1) & 1023);
    let b = l * IN * IN;
    return mix(mix(iout[b + y0 * IN + x0].y, iout[b + y0 * IN + x1].y, f.x), mix(iout[b + y1 * IN + x0].y, iout[b + y1 * IN + x1].y, f.x), f.y);
}
fn want_fine(t: f32) -> f32 { return clamp(t * 0.0013, 4.5, 3280.5); }
// is the ray point q (at distance t) under the surface? x = 1 if so, y = 1 if what it is under is a tree crown
fn under(q: vec3<f32>, t: f32) -> vec2<f32> {
    let lf = inf_pick(q.xz, want_fine(t));
    if (lf >= 7u) { return vec2<f32>(0.0); }
    if (lf <= 2u) {
        let v = inf_at(q.xz, lf);
        if (v.x > q.y) { return vec2<f32>(1.0, select(0.0, 1.0, v.x - v.y > 1.5)); }
        return vec2<f32>(0.0);
    }
    return vec2<f32>(select(0.0, 1.0, inf_h(q.xz, lf) > q.y), 0.0);
}
// soft sun visibility against the hills, from the clipmap
fn hill_shadow_clip(q: vec3<f32>, t_cam: f32) -> f32 {
    let sd = g.sun.xyz;
    if (sd.y <= -0.01) { return 0.0; }
    let want_q = want_fine(t_cam);
    let ymax = g.sun_rad.w;
    var l_want = 0u;
    var t = 30.0;
    var vis = 1.0;
    for (var i = 0; i < 16; i++) {
        let p = q + sd * t;
        if (p.y > ymax) { break; }
        let want = max(t * 0.06, want_q);
        while (l_want < 7u && imeta[l_want].z < want) { l_want += 1u; }
        if (l_want >= 7u) { break; }
        let l = inf_pick_from(p.xz, want, l_want);
        if (l < 7u) {
            let dh = p.y - inf_h(p.xz, l);
            vis = min(vis, clamp(dh * (16.0 / t), 0.0, 1.0));
            if (vis <= 0.001) { return 0.0; }
        }
        t *= 1.5;
    }
    return vis;
}

struct FO { @location(0) color: vec4<f32>, @builtin(frag_depth) depth: f32 }

@fragment
@early_depth_test(less_equal)
fn fs_inf(in: SV) -> FO {
    var out: FO;
    out.color = vec4<f32>(0.0);
    out.depth = 0.0;
    let d = normalize(g.cam_fwd.xyz + g.cam_right.xyz * ((in.ndc.x - g.jit.x) * g.cam_right.w) + g.cam_up.xyz * ((in.ndc.y - g.jit.y) * g.cam_up.w));
    let o = g.cam_pos.xyz;
    let hw = f32(GRID) * CELL * 0.5 - 1500.0;   // this pass starts well inside the mesh / map pass box so no sliver is left
    let ymax = g.sun_rad.w;                     // nothing in the world is higher than this
    let inv = 1.0 / select(d, select(vec3<f32>(-1e-6), vec3<f32>(1e-6), d >= vec3<f32>(0.0)), abs(d) < vec3<f32>(1e-6));
    var t_lo = 0.0;
    let along = max(length(d.xz), 1.0e-3);      // metres over the land for each along the ray
    var t_hi = min(g.sun.w, SEE / along);
    var floor_hit = false;   // the ray ends on the y = 0 plane (sea level), which is always a surface
    if (d.y < -1e-5) {
        let tg = -o.y / d.y;
        if (tg < t_hi) { t_hi = tg; floor_hit = true; }
    }
    if (d.y > 1e-5) { t_hi = min(t_hi, (ymax - o.y) / d.y); }
    if (o.y > ymax) {
        if (d.y >= -1e-5) { discard; }
        t_lo = (ymax - o.y) / d.y;
    }
    // the camera is inside the window box: start where the ray leaves it
    let bx0 = (g.win.xy - vec2<f32>(hw) - o.xz) * inv.xz;
    let bx1 = (g.win.xy + vec2<f32>(hw) - o.xz) * inv.xz;
    let bmax = min(max(bx0.x, bx1.x), max(bx0.y, bx1.y));
    let t_start = max(t_lo, max(bmax, 40.0));
    if (t_start >= t_hi) { discard; }
    var t = t_start;
    var tp = t;
    var hit = false;
    var crown = false;
    var t_prev = t;   // last point known to be above the surface
    var lc_want = 0u;
    for (var i = 0; i < 400; i++) {
        if (t >= t_hi) { break; }
        let p = o + d * t;
        let step = max(12.0, t * 0.04);
        let want = min(step * 3.0, 3280.5);
        while (lc_want < 7u && imeta[lc_want].z < want) { lc_want += 1u; }
        let lc = inf_pick_from(p.xz, want, lc_want);
        if (lc < 7u && inf_at(p.xz, lc).x > p.y) {
            // something in this coarse cell reaches above the ray: walk it at the resolution of a pixel
            var tf = max(tp, t_prev);
            let tstop = min(t + step, t_hi);
            if (tf <= tstop) {
                let ds = max(6.0, (tstop - tf) * 0.025);
                for (var j = 0; j < 44; j++) {
                    let u = under(o + d * tf, tf);
                    if (u.x > 0.5) { hit = true; crown = u.y > 0.5; t = tf; break; }
                    t_prev = tf;
                    tf += ds;
                    if (tf > tstop) { break; }
                }
                if (hit) { break; }
            }
        }
        tp = t;
        t += step;
    }
    if (hit) {
        var lo = min(t_prev, t);
        var hi = t;
        for (var i = 0; i < 7; i++) {
            let mid = 0.5 * (lo + hi);
            if (under(o + d * mid, mid).x > 0.5) { hi = mid; } else { lo = mid; }
        }
        t = hi;
    } else if (floor_hit) {
        t = t_hi;
    } else {
        discard;
    }
    var ph = o + d * t;
    let lv = inf_pick(ph.xz, want_fine(t));
    var col: vec3<f32>;
    var push = 0.0;
    if (hit && crown) {
        // ---------------- canopy of the real trees
        if (lv >= 7u) { discard; }
        let hwa = f32(GRID) * CELL * 0.5 - 640.0;
        if (max(abs(ph.x - g.win.x), abs(ph.z - g.win.y)) < hwa) { discard; }   // the map pass owns everything inside its box
        let v = inf_at(ph.xz, lv);
        let gap = (ph.y - v.y) / max(-d.y, 0.08);
        push = clamp(0.45 * gap, 0.5, 14.0);
        let hs = hill_shadow_clip(ph + vec3<f32>(0.0, 2.0, 0.0), t);
        // single crowns are always sub-pixel past t_start (~7680 m): shade mean forest colour directly
        col = shade_ground(vec3<f32>(ph.x - g.org.x, v.y, ph.z - g.org.y), d, max(t, 7001.0), 1.0, hs);
        if (g.far.w > 0.5 && g.far.w < 1.5) { col = mix(col, vec3<f32>(0.0, 1.0, 1.0), 0.5); }
    } else {
        // ---------------- land and water: settle on the analytic terrain so shores and ridgelines are exact
        land_px = t * 0.0011;
        var h0_finf = terrain_h(ph.xz);
        let f = ph.y - max(h0_finf, water_y);
        var found = true;
        var wp = vec3<f32>(ph.x, max(h0_finf, water_y), ph.z);
        if (abs(f) > 1.0e-3) {
            let s = max(imeta[min(lv, 6u)].z * 0.75, 4.0);
            var ta = t;
            var tb = t;
            let dir = select(-1.0, 1.0, f > 0.0);   // above the true ground: go on; inside it: back up
            found = false;
            for (var i = 0; i < 3; i++) {
                ta = tb;
                tb = ta + dir * s;
                let q = o + d * tb;
                let f2 = q.y - land_h(q.xz);
                if (f2 * f <= 0.0) { found = true; break; }
            }
            if (found) {
                for (var i = 0; i < 4; i++) {
                    let mid = 0.5 * (ta + tb);
                    let q = o + d * mid;
                    let fm = q.y - land_h(q.xz);
                    if (fm * f > 0.0) { ta = mid; } else { tb = mid; }
                }
                t = max(0.5 * (ta + tb), t_start);
            }
            if (floor_hit) { t = min(t, t_hi); }
            ph = o + d * t;
            h0_finf = terrain_h(ph.xz);
            wp = vec3<f32>(ph.x, max(h0_finf, water_y), ph.z);
        }
        let wy_f = water_y;
        let aw_f = above_w;
        let fr_f = fresh;
        let rq_f = riv_q;
        let hs = hill_shadow_clip(wp + vec3<f32>(0.0, 2.0, 0.0), t);
        water_y = wy_f;
        above_w = aw_f;
        fresh = fr_f;
        riv_q = rq_f;
        bake_h0 = h0_finf;
        col = shade_ground(vec3<f32>(wp.x - g.org.x, wp.y, wp.z - g.org.y), d, t, 1.0, hs);
        if (g.far.w > 0.5 && g.far.w < 1.5) { col = mix(col, select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.3, 1.0), hit), 0.5); if (!found) { col.g += 0.6; } }
    }
    col = fogged(col, t, d);
    // where sight ends the land has gone over into just the sky that stands behind it (fs_sky), so that its end is not seen
    let gone = smoothstep(0.7 * SEE, 0.98 * SEE, t * along);
    if (gone > 0.0) { col = mix(col, sky_air(d, 12), gone); }
    out.color = vec4<f32>(col, 1.0);
    let clip = to_clip(d * (t + push));
    out.depth = clip.z / clip.w;
    return out;
}
