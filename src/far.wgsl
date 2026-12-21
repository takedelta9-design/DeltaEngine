// Far field: a VoxelSpace-style march of the baked canopy heightfield, for everything beyond the impostor range.
// Fullscreen pass. Writes the canopy where a ray hits it, leaves terrain/sky alone otherwise. Its depth is pushed back by one crown so
// the impostors of the same trees (drawn afterwards, centre-plane depth) are never hidden by their own canopy.
@group(0) @binding(21) var<storage, read> chh: array<u32>;
@group(0) @binding(23) var<storage, read> fmip: array<f32>;
@group(0) @binding(22) var<storage, read> ccl: array<u32>;
struct SV { @builtin(position) pos: vec4<f32>, @location(0) ndc: vec2<f32> }
@vertex
fn vs_far(@builtin(vertex_index) vi: u32) -> SV {
    var o: SV;
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0;
    // the triangle stands where this pass begins, so whatever is nearer hides it before a single ray is followed
    let edge = sqrt(1.0 + g.cam_right.w * g.cam_right.w + g.cam_up.w * g.cam_up.w);
    o.pos = vec4<f32>(p, min(0.1 * edge / max(g.far.x * g.far.z * 0.95, 1.0e-3), 1.0), 1.0);
    o.ndc = p;
    return o;
}

fn cell_of(xz: vec2<f32>) -> u32 {
    let gi = vec2<i32>(floor(xz * (1.0 / TS) + 0.5));
    return u32(gi.y & 4095) * HM + u32(gi.x & 4095);
}
const MOFF: array<u32, 8> = array<u32, 8>(0u, 16777216u, 20971520u, 22020096u, 22282240u, 22347776u, 22364160u, 22368256u);
// max height of terrain+canopy in the cell of mip level l that contains xz (toroidal)
fn field_l(xz: vec2<f32>, l: u32, off: u32) -> f32 {
    let gi = vec2<i32>(floor(xz * (1.0 / TS) + 0.5));
    let sz = i32(HM >> l);
    let x = (gi.x >> l) & (sz - 1);
    let y = (gi.y >> l) & (sz - 1);
    return fmip[off + u32(y * sz + x)];
}
fn field(xz: vec2<f32>) -> f32 { return field_l(xz, 0u, 0u); }

struct FO { @location(0) color: vec4<f32>, @builtin(frag_depth) depth: f32 }

@fragment
@early_depth_test(less_equal)
fn fs_far(in: SV) -> FO {
    var out: FO;
    out.color = vec4<f32>(0.0);
    out.depth = 0.0;
    let d = normalize(g.cam_fwd.xyz + g.cam_right.xyz * ((in.ndc.x - g.jit.x) * g.cam_right.w) + g.cam_up.xyz * ((in.ndc.y - g.jit.y) * g.cam_up.w));
    let o = g.cam_pos.xyz;
    let hw = f32(GRID) * CELL * 0.5 - 640.0;   // keep off the window edge: coarse pyramid cells there straddle fresh and stale texels
    let ymax = min(lw_lines(g.cam_pos.xz).x + 350.0, g.sun_rad.w + 40.0);   // no crown stands higher than this
    let inv = 1.0 / select(d, select(vec3<f32>(-1e-6), vec3<f32>(1e-6), d >= vec3<f32>(0.0)), abs(d) < vec3<f32>(1e-6));
    let wc = vec3<f32>(g.win.x, 0.0, g.win.y);
    let ta = (wc + vec3<f32>(-hw, 0.0, -hw) - o) * inv;
    let tb = (wc + vec3<f32>(hw, ymax, hw) - o) * inv;
    let tmn = min(ta, tb);
    let tmx = max(ta, tb);
    var t = max(max(max(tmn.x, tmn.y), tmn.z), g.far.x * g.far.z);
    var t_end = min(min(min(tmx.x, tmx.y), tmx.z), g.sun.w);
    // the field never goes below y = 0, so a ray heading down is finished when it reaches it
    if (d.y < -1e-4) { t_end = min(t_end, -o.y / d.y + 20.0); }
    if (t >= t_end) { discard; }
    // The ray walks the pyramid of highest points: over a cell it cannot touch it steps to the cell's far side and looks at wider cells
    // next, under a cell's top it looks at the four cells inside, down to cells no wider than a pixel. A few dozen steps where the walk
    // at even steps took hundreds.
    var hit = false;
    let inv_ts = 1.0 / TS;
    let du = d.xz * inv_ts;
    let inv_u = 1.0 / select(du, select(vec2<f32>(-1.0e-6), vec2<f32>(1.0e-6), du >= vec2<f32>(0.0)), abs(du) < vec2<f32>(1.0e-6));
    let lmin_k = 0.0012 * inv_ts;
    var l = 6u;
    var cur_off = MOFF[l];
    var size = f32(1u << l);
    var inv_size = f32(1u << (7u - l)) * (1.0 / 128.0);
    var sz = i32(HM >> l);
    var mask = sz - 1;
    var ph = vec3<f32>(0.0);
    var gi_hit = vec2<i32>(0);
    var k = 0u;
    for (var i = 0; i < 300; i++) {
        if (t >= t_end) { break; }
        let p = o + d * t;
        let u = p.xz * inv_ts + 0.5;
        let c = floor(u * inv_size + sign(du) * 1.0e-4);
        let gi = vec2<i32>(c);
        let h = fmip[cur_off + u32((gi.y & mask) * sz + (gi.x & mask))];
        let lmin = u32(clamp(log2(max(t * lmin_k, 1.0)), 0.0, 3.0));
        if (p.y <= h && l > lmin) {
            l -= 1u; cur_off = MOFF[l]; size *= 0.5; inv_size *= 2.0; sz <<= 1u; mask = sz - 1;
            continue;
        }
        let ex = ((c + step(vec2<f32>(0.0), du)) * size - u) * inv_u;
        let te = min(t + max(min(ex.x, ex.y), 0.02 * size * TS), t_end);
        let y1 = p.y + d.y * (te - t);
        if (min(p.y, y1) > h) {
            t = te;
            if (l < 7u && (i & 1) == 1) { l += 1u; cur_off = MOFF[l]; size *= 2.0; inv_size *= 0.5; sz >>= 1u; mask = sz - 1; }
            continue;
        }
        if (l > lmin) { l -= 1u; cur_off = MOFF[l]; size *= 0.5; inv_size *= 2.0; sz <<= 1u; mask = sz - 1; continue; }
        // in a finest cell (or coarse lmin) and under its top somewhere: at once, or where the ray comes down to it
        var ht = t;
        if (p.y > h) { ht = min(t + (p.y - h) / max(-d.y, 1.0e-5), te); }
        let pk = o + d * ht;
        let gik = vec2<i32>(floor(pk.xz * inv_ts + 0.5));
        let ck = u32(gik.y & 4095) * HM + u32(gik.x & 4095);
        let chk = chh[ck];
        let hm_ck = hmap[ck];
        // where the ray lands on bare ground the terrain mesh already drew it; verify pk.y <= cy so coarse lmin hits never float
        if (chk != 0u) {
            let cy = f32(chk) * (1.0 / 64.0) - 64.0;
            if (cy >= hm_ck + 1.0 && pk.y <= cy) {
                t = ht;
                ph = pk;
                gi_hit = gik;
                k = ck;
                hit = true;
                break;
            }
        }
        if (l > 0u) {
            l -= 1u; cur_off = MOFF[l]; size *= 0.5; inv_size *= 2.0; sz <<= 1u; mask = sz - 1;
            continue;
        }
        // Only terminate on bare ground when clearly below the analytic ground plane; otherwise advance past the grazed cell
        if (chk == 0u && pk.y <= hm_ck - 2.0) { break; }
        t = te;
    }
    if (!hit) { discard; }
    let hm_ground = hmap[k];
    // Depth is pushed back by up to a crown so the impostors of the same trees (centre-plane depth) are not hidden by their own canopy.
    // It must stay well inside the gap to the ground along the ray, or the terrain (drawn first) would cover short trees seen from above.
    let gap = (ph.y - hm_ground) / max(-d.y, 0.08);
    let push = clamp(0.45 * gap, 0.5, 14.0);
    // crown-on-crown shadows from the cascades fade out with distance (the far cascades cannot resolve them), hills and clouds stay
    let hs = hill_shadow(ph + vec3<f32>(0.0, 2.0, 0.0));
    // single crowns are sub-pixel far out: fade to the mean forest colour, the same one the far march and the far ground use
    let wm = smoothstep(3500.0, 7500.0, t);
    var col = vec3<f32>(0.0);
    cached_cl = -1.0;
    if (wm < 1.0) {
        let gx = u32(gi_hit.x & 4095);
        let gy = u32(gi_hit.y & 4095);
        let gx0 = u32((gi_hit.x - 1) & 4095);
        let gx1 = u32((gi_hit.x + 1) & 4095);
        let gy0 = u32((gi_hit.y - 1) & 4095);
        let gy1 = u32((gi_hit.y + 1) & 4095);
        let n = normalize(vec3<f32>(fmip[gy * HM + gx0] - fmip[gy * HM + gx1], 2.0 * TS, fmip[gy0 * HM + gx] - fmip[gy1 * HM + gx]));
        let cc = ccl[k];
        lg_v = (cc >> 8u) & 15u;
        lg_y = ph.y;
        lg_far = true;
        let albedo = leaf_grade(g.vcol[(cc >> 8u) & 15u].rgb, f32(cc & 255u) * (1.0 / 255.0), ph.xz);
        var vis = 0.0;
        if (hs > 0.002 && g.sun.y > -0.01) {
            let cf = cloud_shadow_far(ph);
            cached_cl = cf;
            vis = hs * cf;
        }
        // cavity: how far the surface sits below its surroundings at crown scale. Gaps between crowns go dark, crown tops stay bright
        let cx0 = u32((gi_hit.x - 2) & 4095);
        let cx1 = u32((gi_hit.x + 2) & 4095);
        let cy0 = u32((gi_hit.y - 2) & 4095);
        let cy1 = u32((gi_hit.y + 2) & 4095);
        let around = 0.25 * (fmip[gy * HM + cx1] + fmip[gy * HM + cx0] + fmip[cy1 * HM + gx] + fmip[cy0 * HM + gx]);
        let ao = clamp(FAR_AO - (around - ph.y) * 0.10, 0.30, 1.0);
        col = canopy_shade(albedo, n, ao, vis);
    }
    if (wm > 0.0) { col = mix(col, shade_ground(vec3<f32>(ph.x - g.org.x, hm_ground, ph.z - g.org.y), d, max(t, 7001.0), 1.0, hs), wm); }
    col = fogged(col, t, d);
    if (g.far.w > 0.5 && g.far.w < 1.5) { col = mix(col, vec3<f32>(1.0, 0.0, 1.0), 0.5); }
    out.color = vec4<f32>(col, 1.0);
    let clip = to_clip(d * (t + push));
    out.depth = clip.z / clip.w;
    return out;
}
