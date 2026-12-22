// Decides which small plant stands in a cell, once, when the cell comes into reach. After ground.wgsl, treesnear.wgsl and floracom.wgsl.
@group(0) @binding(80) var<storage, read_write> fslots: array<vec4<u32>>;
@group(0) @binding(82) var<storage, read> finfo: array<Flora>;
@group(0) @binding(10) var<uniform> fsel: vec4<u32>;                             // x: number of species; y 3: nothing tall around z, w (the stage of a film)
const FL_KEEP: f32 = 0.70;                                                       // the share of small plants kept (water plants are all kept)
fn rnd(k: u32, i: u32) -> f32 { return f32(hash_u(k + i * 7919u) & 0xffffffu) / 16777216.0; }
// the same frayed cells of the map as for the trees (climate() in common.wgsl), the layer of the small plants
fn fl_cover(p: vec2<f32>) -> vec4<u32> {
    let w = p + (vec2<f32>(vnoise(p * 0.0019 + vec2<f32>(7.0, 133.0)), vnoise(p * 0.0019 + vec2<f32>(61.0, 21.0))) - 0.5) * 560.0;
    let k = w + (vec2<f32>(vnoise(p * 0.011 + vec2<f32>(17.0, 3.0)), vnoise(p * 0.011 + vec2<f32>(6.0, 41.0))) - 0.5) * 420.0;
    return textureLoad(lw_m, vec2<i32>(floor(k / 512.0)) & vec2<i32>(511), 1, 0);
}
@compute @workgroup_size(256)
fn flgen(@builtin(global_invocation_id) gid: vec3<u32>) {
    let slot = gid.x;
    if (slot >= FSLOTS) { return; }
    let big = fl_big(slot);
    let csz = select(FC0, FC1, big);
    let cell = fl_fine(fl_cell(slot), fl_lev(slot), big);
    let key = cell_key(cell.x, cell.y) ^ select(0x2f6b1d37u, 0x71c3a9e5u, big);
    let tag = hash_u(key ^ (u32(pv(P_GEN)) * 2654435761u)) | 1u;
    if (fslots[slot * 2u + 1u].w == tag) { return; }
    fslots[slot * 2u + 1u] = vec4<u32>(0u, 0u, 0u, tag);
    let xz = (vec2<f32>(cell) + vec2<f32>(rnd(key, 2u), rnd(key, 3u))) * csz;
    let bu = built(xz);                                         // streets, paths and houses
    if (min(bu.x, bu.y) < select(0.15, 0.9, big)) { return; }
    let fd = field_at(xz);                                      // fields (country.rs) are cleared
    if (fd.x < 0.0 && (u32(fd.y) & 7u) != CROP_PASTURE && (u32(fd.y) & 7u) != CROP_GLADE) { return; }
    let h = terrain_h(xz);
    var deep = -above_w;                                        // metres under the water, less than 0 above it
    if (fresh > 0.2) { deep = select(-above_w / 3.0, water_y - h, h < water_y); }
    let sweet = fresh > 0.2;
    let level = water_y;
    let still = max(max(lw_lake(vec2<i32>(floor(xz / LW_D - 0.5))), lw_lake(vec2<i32>(floor(xz / LW_D + 0.5)))), max(lw_lake(vec2<i32>(floor(xz / LW_D + vec2<f32>(0.5, -0.5)))), lw_lake(vec2<i32>(floor(xz / LW_D + vec2<f32>(-0.5, 0.5)))))) > -1.0e8;
    if (deep > select(-1.2, 2.2, sweet)) { return; }
    let e = 2.0;
    let gr = vec2<f32>(terrain_g(xz + vec2<f32>(e, 0.0)) - terrain_g(xz - vec2<f32>(e, 0.0)), terrain_g(xz + vec2<f32>(0.0, e)) - terrain_g(xz - vec2<f32>(0.0, e))) / (2.0 * e);
    let slope = length(gr);
    let cm = climate(xz, h);
    let cov = fl_cover(xz);
    let wood = smoothstep(0.10, 0.55, tree_dens_c(xz, h, slope, cm));
    trees_near(xz);
    let under = clamp(max(wood * 0.55, tree_litter), 0.0, 1.0);
    let trunk = length(xz - tree_foot.xy) - tree_foot.z;
    let calm = 1.0 - 0.92 * trail_w(xz);
    let bare = smoothstep(0.62, 0.80, vnoise(xz * 0.033 + vec2<f32>(204.0, 9.0)));      // the stony places of propsgen.wgsl
    let sl = lw_lines(xz).y;
    let snow = smoothstep(sl - 60.0, sl + 30.0, h);
    if (snow > 0.9) { return; }
    var w = array<f32, 32>();
    var sum = 0.0;
    for (var i = 0u; i < fsel.x; i++) {
        let f = finfo[i];
        if ((f.more.z > 0.5) != big) { continue; }
        var c = f32((cov[i >> 3u] >> ((i & 7u) * 4u)) & 15u) / 15.0;
        if (c <= 0.0) { continue; }
        let kind = u32(f.land.w);
        if (kind != 4u && kind != 6u) { c *= mix(c, 1.0, 0.15) * 1.1; }       // what only just lives here is rare
        // a kind keeps together, in patches of its own
        let si = f32(i) * 17.31;
        let n = vnoise(xz * 0.045 + vec2<f32>(si, 3.0 - si)) * 0.65 + vnoise(xz * 0.17 + vec2<f32>(si * 0.7, si)) * 0.35;
        var patch_ = 0.05 + 0.95 * smoothstep(0.44, 0.62, n);
        if (kind == 4u || kind == 6u) {
            if (!sweet || deep < f.land.y || deep > f.land.z) { continue; }
            if (kind == 6u && !still) { continue; }
            c = min(c * 3.5, 1.0);
            patch_ = smoothstep(0.40, 0.55, n);
        } else if (deep > -0.25) { continue; }
        // light: what needs the open stays out of the woods, what needs shade keeps to them
        let light = select(mix(1.0, 1.0 + f.size.w, under), mix(1.0 - f.size.w, 1.0, under), f.size.w > 0.0);
        let steep = 1.0 - smoothstep(0.7 * f.land.x, f.land.x, slope);
        // no more of them than fit beside and a little under one another
        let room = 3.14159 * f.size.x * f.size.x;
        let many = min(f.size.z, select(1.7, 2.6, kind == 4u || kind == 6u) / room);
        w[i] = c * patch_ * light * steep * many * csz * csz * mix(1.0, 0.35, bare);
        sum += w[i];
    }
    let roll = rnd(key, 1u) * max(sum, 0.96) / max(calm * (1.0 - snow), 1.0e-3);
    var x = roll;
    var got = 99u;
    for (var i = 0u; i < fsel.x; i++) {
        if (x < w[i]) { got = i; break; }
        x -= w[i];
    }
    if (got == 99u) { return; }
    let f = finfo[got];
    let kind = u32(f.land.w);
    if (kind != 4u && kind != 6u && rnd(key, 13u) >= FL_KEEP) { return; }   // fewer small plants; the reed belts of lakes stay closed
    let r1 = rnd(key, 5u);
    var sc = 0.72 + 0.52 * r1;
    if (kind == 0u && f.size.y > 2.0) { sc = 0.28 + 0.85 * r1; }           // shrubs of every age
    sc *= mix(1.0, 0.75, snow);
    if (fsel.y == 3u) {
        let d = length(xz - vec2<f32>(bitcast<f32>(fsel.z), bitcast<f32>(fsel.w)));
        if (d < 1.0 || (d < 9.0 && f.size.y * sc > 0.04 + 0.05 * d)) { return; }
    }
    if (trunk < min(f.size.x * sc * 0.35, 0.8) + 0.08) { return; }
    let y = select(h - 0.02 - min(slope, 1.0) * 0.12 * min(f.size.x * sc, 1.0), level + 0.005, kind == 6u);
    fslots[slot * 2u] = vec4<u32>(bitcast<u32>(xz.x), bitcast<u32>(y), bitcast<u32>(xz.y), got | (u32(rnd(key, 6u) * 4095.0) << 8u) | (u32(under * 255.0) << 20u) | (fl_rank(cell, big) << 28u));
    fslots[slot * 2u + 1u] = vec4<u32>(bitcast<u32>(sc), bitcast<u32>(rnd(key, 12u)), pack2x16snorm(clamp(gr, vec2<f32>(-1.0), vec2<f32>(1.0))), tag);
}
