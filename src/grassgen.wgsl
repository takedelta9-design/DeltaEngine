// Per-cell grass data, cached in buffers that wrap around: a slot is worked out again only when a new place moves into it (the camera moved)
// or a parameter changed. Terrain, climate and the rule of what grows are evaluated here, so the blade vertex shader only reads.
//   a: f32 ground height at each of the 4 blades     b: colour 11/11/10 bits, height of each blade 4 x 8 bits (0 = none stands here), tag, clump
//   c: f32 height of the sward, f32 blade area, dryness 8 flowers 8 bits, one bit for each blade that is a flower
@group(0) @binding(37) var<storage, read_write> gcell: array<vec4<u32>>;
@compute @workgroup_size(256)
fn ggen(@builtin(global_invocation_id) gid: vec3<u32>) {
    let slot = patch_slot(gid.x);
    if (slot >= GL * GN * GN) { return; }
    let level = grass_level(slot);
    let csz = grass_size(level);
    let cell = grass_cell(slot);
    let key = cell_key(cell.x, cell.y) * 32u + level * 4u;
    let tag = hash_u(key ^ (u32(pv(P_GEN)) * 2654435761u)) | 1u;
    if (gcell[slot * 3u + 1u].z == tag) { return; }
    let xz = (vec2<f32>(cell) + 0.5) * csz;
    let h0 = terrain_h(xz);
    var hs = vec4<f32>(h0);
    var talls = vec4<f32>(0.0);
    var pc = 0u;
    var tall = 0.0;
    var area = 0.0;
    var clump = 0u;
    var extra = 0u;
    var heads = 0u;
    let bu = built(xz);                                         // streets, paths and houses
    let off = min(bu.x, bu.y);
    if (above_w > 0.6 && off > -csz) {
        let gr = vec2<f32>(terrain_g(xz + vec2<f32>(0.5, 0.0)) - h0, terrain_g(xz + vec2<f32>(0.0, 0.5)) - h0) / 0.5;
        let cm = climate(xz, h0);
        let gc = grass_cover(xz, h0, length(gr), cm);
        // in a field (country.rs) it grows as what was sown there, or as it is grazed
        let fd = field_at(xz);
        let crop = select(9u, u32(fd.y) & 7u, fd.x < -0.3);
        if (gc.x > 0.01 && crop != CROP_PLOUGHED) {
            tall = sward_tall(xz, gc.y, 0.0);
            let yg = yard_ground(xz);                              // worn thin in yards and by the street
            tall *= yg.y;
            if (crop == CROP_PASTURE) { tall *= 0.45; }
            if (crop == CROP_ORCHARD) { tall *= 0.35; }
            if (crop == CROP_WHEAT) { tall = 0.75; }
            if (crop == CROP_GREENS) { tall = select(0.0, 0.3, fract(fd.w / 1.3) < 0.42); }
            if (crop == CROP_HAY) { tall *= 0.9; }
            // the verge along the outside of a field's edge: left to grow, and flowering
            let verge = fd.x > 0.2 && fd.x < 2.2 && (u32(fd.y) & 7u) != CROP_GLADE;
            if (verge) { tall *= 1.6; }
            let fp = min(csz * 0.5, 0.5);
            area = SW_A * SW_FILL * tall * sward_dens(sward_tuft(xz, fp), gc.x, fp) * (1.0 - yg.x) * smoothstep(-csz, csz, off);
            let fl = u32(min(sward_flowers(xz, gc.y) * select(1.0, 4.0, verge), 1.0) * 255.0);
            for (var b = 0u; b < 4u; b++) {
                let k = hash_u(key + b);
                let k2 = hash_u(k + 77u);
                let at = (vec2<f32>(cell) + vec2<f32>(f32(k & 1023u), f32((k >> 10u) & 1023u)) / 1023.0) * csz;
                if (off < 1.5 * csz) { let b2 = built(at); if (min(b2.x, b2.y) < 0.05) { continue; } }
                let tuft = sward_tuft(at, 0.0);
                if (f32((k >> 20u) & 1023u) / 1023.0 > sward_dens(tuft, gc.x, 0.0) * (1.0 - yard_ground(at).x)) { continue; }
                let r3 = f32(k2 & 1023u) / 1023.0;
                let r4 = f32((k2 >> 10u) & 1023u) / 1023.0;
                talls[b] = (0.40 + 0.45 * r3 + 0.45 * tuft + 0.35 * r4 * r4) / 1.7;
                if (sward_is_flower(hash_u(k + 177u), fl)) { heads |= 1u << b; }
                if (level < 2u) { hs[b] = h0 + dot(gr, at - xz); } else { hs[b] = terrain_g(at); }
            }
            var tone = sward_colour(xz, cm, gc.y, 0.0);
            if (crop == CROP_WHEAT) { tone = vec3<f32>(0.34, 0.23, 0.07) * (0.85 + 0.3 * vnoise(xz * 0.11)); heads = 0u; }
            if (crop == CROP_GREENS) { tone = vec3<f32>(0.06, 0.13, 0.04); heads = 0u; }
            if (crop == CROP_HAY) { tone = mix(tone, vec3<f32>(0.22, 0.20, 0.07), 0.45); }
            tone = mix(tone, tone * select(vec3<f32>(0.75, 0.95, 0.8), vec3<f32>(1.7, 1.25, 0.55), yg.z > 0.0), min(abs(yg.z), 1.0));
            pc = pack_col(tone);
            // the clump this cell belongs to: the nearest of scattered centres, about 0.4 m apart. Its blades lean and grow alike
            let cp = xz / 0.42;
            let ci = floor(cp);
            var best = 9.0;
            for (var i = 0; i < 9; i++) {
                let c = ci + vec2<f32>(f32(i % 3 - 1), f32(i / 3 - 1));
                let ck = hash_u(cell_key(i32(c.x), i32(c.y)) + 991u);
                let p = c + vec2<f32>(f32(ck & 255u), f32((ck >> 8u) & 255u)) / 255.0;
                let dd = dot(p - cp, p - cp);
                if (dd < best) { best = dd; clump = hash_u(ck + 5u); }
            }
            extra = u32(gc.y * 255.0) | (fl << 8u);
        }
    }
    gcell[slot * 3u] = bitcast<vec4<u32>>(hs);
    gcell[slot * 3u + 1u] = vec4<u32>(pc, pack4x8unorm(talls), tag, clump);
    gcell[slot * 3u + 2u] = vec4<u32>(bitcast<u32>(tall), bitcast<u32>(area), extra, heads);
}
fn pack_col(c0: vec3<f32>) -> u32 {
    let c = clamp(c0 * 2.0, vec3<f32>(0.0), vec3<f32>(1.0));
    return u32(c.r * 2047.0) | (u32(c.g * 2047.0) << 11u) | (u32(c.b * 1023.0) << 22u);
}
