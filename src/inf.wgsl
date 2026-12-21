// Infinite far field. The world is procedural, so beyond the generated window the land is a clipmap of analytic data:
// 7 levels of 1024^2 texels (4.5 m, x3 per level), each a torus that follows the camera in steps of 64 texels. Only the texels that
// entered a level's window are regenerated.
// Each texel holds (top, ground, tint, _):
//   levels 0-2: the REAL trees (same per-cell generator as gen.wgsl), so the forest outside the window is the same forest.
//   levels 3-6: bare terrain. `top` is the highest ground in the texel plus a margin, so the march can skip empty space safely.
const IN: u32 = 1024u;
@group(0) @binding(26) var<storage, read> imeta: array<vec4<f32>, 14>;   // [l]: xy = window centre, z = texel, w = 0 clean / 1 strip / 2 all; [7 + l]: xy = previous centre
@group(0) @binding(27) var<storage, read_write> iout: array<vec4<f32>>;

@compute @workgroup_size(8, 8, 1)
fn ginf(@builtin(global_invocation_id) gid: vec3<u32>) {
    let l = gid.z;
    let m = imeta[l];
    if (m.w < 0.5) { return; }   // this level did not move
    let ts = m.z;
    let inv_ts = 1.0 / ts;
    let s = vec2<i32>(gid.xy);
    let o = vec2<i32>(round(m.xy * inv_ts)) - vec2<i32>(512);
    let gi = o + ((s - o) & vec2<i32>(1023));
    if (m.w < 1.5) {
        let oo = vec2<i32>(round(imeta[7u + l].xy * inv_ts)) - vec2<i32>(512);
        let go = oo + ((s - oo) & vec2<i32>(1023));
        if (go.x == gi.x && go.y == gi.y) { return; }   // this slot already holds this texel
    }
    let p = (vec2<f32>(gi) + vec2<f32>(0.5)) * ts;
    var r: vec4<f32>;
    if (l <= 2u) {
        let h = land_h(p);
        let tl_hi = pv(P_TREE_LINE) + 50.0;
        let ocean_lo = select(-25.0, -12.0, l == 0u);
        var best = vec2<f32>(-1.0e4, 0.5);
        if (h >= ocean_lo && h <= tl_hi) {
            best = real_top(p);
            if (l > 0u) {
                let o2 = 0.36 * ts;
                for (var i = 0; i < 4; i++) {
                    let sgn = vec2<f32>(select(-1.0, 1.0, (i & 1) == 1), select(-1.0, 1.0, (i & 2) == 2));
                    let rt = real_top(p + sgn * o2);
                    if (rt.x > best.x) { best = rt; }
                }
            }
        }
        r = vec4<f32>(max(h, best.x), h, fract(best.y * 0.5) * 2.0, floor(best.y * 0.5));
    } else {
        land_px = 4.0;
        let ns = select(3, 8, l >= 5u);
        let inv_ns1 = 1.0 / f32(ns - 1);
        let h = land_h(p);
        var top = max(0.0, h);
        for (var j = 0; j < ns; j++) {
            for (var i = 0; i < ns; i++) {
                if (ns == 3 && i == 1 && j == 1) { continue; }
                let q = p + (vec2<f32>(f32(i), f32(j)) * inv_ns1 - 0.5) * ts;
                top = max(top, land_h(q));
            }
        }
        var margin = 10.0;
        if (l == 4u) { margin = 30.0; }
        if (l == 5u) { margin = 60.0; }
        if (l == 6u) { margin = 60.0 + 160.0 * min(pv(P_MOUNTAINS), 1.5); }
        r = vec4<f32>(top + margin, h, 0.5, 0.0);
    }
    iout[(l << 20u) | (gid.y << 10u) | gid.x] = r;
}
