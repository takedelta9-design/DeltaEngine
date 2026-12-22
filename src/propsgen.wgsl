// Decides what lies in a cell, once, when the cell comes into reach. After ground.wgsl, treesnear.wgsl and propscom.wgsl.
@group(0) @binding(80) var<storage, read_write> slots: array<vec4<u32>>;
@group(0) @binding(81) var<uniform> kinds: array<vec4<u32>, 16>;                // first mesh and number of meshes of each kind
@group(0) @binding(82) var<storage, read> pmesh: array<vec4<f32>>;              // radius, top, bottom, kind of each mesh
const PLANT_KEEP: f32 = 0.70;                                                    // the share of undergrowth plants kept among the debris
fn rnd(k: u32, i: u32) -> f32 { return f32(hash_u(k + i * 7919u) & 0xffffffu) / 16777216.0; }
@compute @workgroup_size(256)
fn pgen(@builtin(global_invocation_id) gid: vec3<u32>) {
    let slot = gid.x;
    if (slot >= PSLOTS) { return; }
    let big = slot >= PN0 * PN0;
    let csz = select(PC0, PC1, big);
    let cell = prop_cell(slot);
    let key = cell_key(cell.x, cell.y) ^ select(0u, 0x5bd1e995u, big);
    let tag = hash_u(key ^ (u32(pv(P_GEN)) * 2654435761u) ^ (u32(pv(P_DEBRIS) * 100.0) * 40503u)) | 1u;
    if (slots[slot * 2u + 1u].w == tag) { return; }
    slots[slot * 2u + 1u] = vec4<u32>(0u, 0u, 0u, tag);
    let much = pv(P_DEBRIS);
    let roll = rnd(key, 1u) / max(much, 1.0e-3);
    if (much <= 0.0 || roll > 0.85) { return; }
    let xz = (vec2<f32>(cell) + vec2<f32>(0.08 + 0.84 * rnd(key, 2u), 0.08 + 0.84 * rnd(key, 3u))) * csz;
    let bu = built(xz);                                         // streets, paths and houses
    if (min(bu.x, bu.y) < select(0.25, 1.9, big)) { return; }
    let fd = field_at(xz);                                      // fields (country.rs) are cleared
    if (fd.x < 0.0 && (u32(fd.y) & 7u) != CROP_PASTURE && (u32(fd.y) & 7u) != CROP_GLADE) { return; }
    let h = terrain_h(xz);
    // the shore of the sea: stones lie in the surf and before it, in groups; what the sea brought lies along the line the waves reach
    let coast = (1.0 - min(fresh * 4.0, 1.0)) * (1.0 - smoothstep(1.4, 2.6, above_w)) * smoothstep(-1.9, -1.3, above_w);
    if (above_w < select(-0.35, -1.9, coast > 0.0)) { return; }
    let reef = coast * smoothstep(0.50, 0.70, vnoise(xz * 0.024 + vec2<f32>(88.0, 13.0)) * 0.75 + vnoise(xz * 0.11 + vec2<f32>(3.0, 70.0)) * 0.25);
    let strand = coast * smoothstep(0.05, 0.35, above_w) * (1.0 - smoothstep(0.9, 1.6, above_w)) * (0.35 + 0.9 * vnoise(xz * 0.05 + vec2<f32>(41.0, 6.0)));
    let e = 3.0;
    let gr = vec2<f32>(terrain_g(xz + vec2<f32>(e, 0.0)) - terrain_g(xz - vec2<f32>(e, 0.0)), terrain_g(xz + vec2<f32>(0.0, e)) - terrain_g(xz - vec2<f32>(0.0, e))) / (2.0 * e);
    let slope = length(gr);
    if (slope > 1.1) { return; }
    let cm = climate(xz, h);
    let tl = lw_lines(xz).x;
    let wood = smoothstep(0.10, 0.55, tree_dens_c(xz, h, slope, cm));
    trees_near(xz);
    let under = max(wood * 0.6, tree_litter);
    let trunk = length(xz - tree_foot.xy) - tree_foot.z;
    let dry = 1.0 - smoothstep(0.24, 0.42, cm.y);
    let alp = smoothstep(tl - 90.0, tl + 70.0, h);
    let shore = 1.0 - smoothstep(0.8, 3.5, above_w);
    let steep = smoothstep(0.22, 0.5, slope);
    let damp = smoothstep(0.30, 0.50, cm.y) * (1.0 - alp);
    let gc = grass_cover(xz, h, slope, cm).x;
    let clump = vnoise(xz * 0.085 + vec2<f32>(17.0, 63.0));               // things of a kind keep together
    let stony = smoothstep(0.50, 0.78, vnoise(xz * 0.033 + vec2<f32>(204.0, 9.0)));
    let trodden = trail_w(xz);
    var w = array<f32, 11>();
    if (big) {
        let rocky = 0.012 + 0.10 * stony * (0.4 + dry) + 0.20 * steep + 0.16 * alp + 0.10 * shore * stony;
        w[2] = 0.17 * under * (1.0 - steep);
        w[3] = 0.10 * under * (1.0 - steep);
        w[5] = rocky * 0.8;
        w[6] = rocky * 0.6;
        w[7] = rocky * 0.35;
        w[2] += 0.16 * strand;
        w[3] += 0.03 * strand;
        w[5] += 0.16 * reef;
        w[6] += 0.18 * reef;
        w[7] += 0.20 * reef;
    } else {
        let calm = 1.0 - 0.8 * trodden;
        w[0] = 0.15 * under * calm;
        w[1] = 0.20 * under * calm + 0.006 * (1.0 - dry);
        w[4] = under * damp * smoothstep(0.36, 0.60, clump) * 0.60 * (1.0 - steep) * calm;
        w[6] = 0.014 + 0.05 * stony + 0.14 * steep + 0.16 * alp + 0.10 * shore * stony + 0.04 * dry * stony;
        w[8] = damp * smoothstep(0.50, 0.68, vnoise(xz * 0.061 + vec2<f32>(8.0, 91.0))) * (0.28 * (1.0 - under) * gc + 0.10 * under) * calm;
        w[9] = gc * (1.0 - under) * smoothstep(0.45, 0.70, vnoise(xz * 0.047 + vec2<f32>(71.0, 5.0))) * 0.32;
        w[10] = damp * (gc * 0.08 + under * 0.05) * calm;
        w[4] *= PLANT_KEEP; w[8] *= PLANT_KEEP; w[9] *= PLANT_KEEP; w[10] *= PLANT_KEEP;
        w[0] += 0.12 * strand;
        w[1] += 0.22 * strand;
        w[6] += coast * 0.05 + 0.50 * reef;
    }
    var kind = 99u;
    var x = roll;
    for (var k = 0u; k < 11u; k++) {
        if (x < w[k]) { kind = k; break; }
        x -= w[k];
    }
    if (kind > 10u) { return; }
    let m = kinds[kind].x + hash_u(key + 77u) % kinds[kind].y;
    let r1 = rnd(key, 5u);
    var sc = 0.75 + 0.55 * r1;
    if (kind == 6u) { sc = select(0.09 + 0.34 * r1 * r1, 0.45 + 0.8 * r1, big); }
    else if (kind == 5u) { sc = 0.5 + 1.1 * r1 * r1 + 0.7 * steep * r1; }
    else if (kind == 7u) { sc = 0.6 + 1.6 * r1 * r1; }
    else if (kind == 3u) { sc = 0.8 + 0.5 * r1; }
    else if (kind == 4u) { sc = 0.9 + 0.8 * r1; }
    if (kind >= 5u && kind <= 7u) { sc *= 1.0 + 0.35 * reef; }
    let yaw = rnd(key, 6u);
    let rad = pmesh[m].x * sc;
    // nothing grows out of a trunk; a log is tried along its whole length
    if (trunk < select(rad * 0.45 + 0.12, min(rad, 1.2) + 0.2, big)) { return; }
    if (kind == 2u) {
        let dir = vec2<f32>(cos(yaw * 6.2831853), -sin(yaw * 6.2831853)) * rad;
        for (var s = -1; s <= 1; s += 2) {
            let at = xz + dir * (0.75 * f32(s));
            trees_near(at);
            if (length(at - tree_foot.xy) - tree_foot.z < 0.55) { return; }
        }
    }
    // wood and stone lie on the slope, plants grow upwards
    let lean = select(1.0, 0.35, is_plant(kind));
    var tilt = normalize(vec3<f32>(-gr.x * lean, 1.0, -gr.y * lean)).xz;
    var y = h;
    if (kind >= 5u && kind <= 7u) {
        tilt += (vec2<f32>(rnd(key, 8u), rnd(key, 9u)) - 0.5) * 0.30;
        y -= pmesh[m].y * sc * (0.08 + 0.16 * rnd(key, 10u)) + rad * slope * 0.3;      // stones sit in the soil
    } else if (kind == 3u) { y -= 0.03; } else if (kind == 2u) { y -= 0.05; }
    let sl = lw_lines(xz).y;
    let snow = smoothstep(sl - 90.0, sl + 90.0, h);
    let moss = damp * (0.25 + 0.75 * under) * (1.0 - snow) * (1.0 - coast);
    slots[slot * 2u] = vec4<u32>(bitcast<u32>(xz.x), bitcast<u32>(y), bitcast<u32>(xz.y), m | (u32(yaw * 4095.0) << 8u) | (u32(under * 255.0) << 20u));
    slots[slot * 2u + 1u] = vec4<u32>(bitcast<u32>(sc), pack2x16snorm(tilt), pack4x8unorm(vec4<f32>(moss, dry, snow, rnd(key, 12u))), tag);
}
