// What the trees around a point do to the ground: litter, needles, the foot of the nearest trunk. Used after ground.wgsl.
@group(0) @binding(1) var<storage, read> inst: array<vec4<u32>>;       // one tree slot per 6 m cell, a torus (gen.wgsl)
fn trees_near(xz: vec2<f32>) {
    tree_litter = 0.0;
    tree_needles = 0.0;
    tree_foot = vec3<f32>(1.0e9, 1.0e9, 0.0);
    let c = vec2<i32>(floor(xz * (1.0 / CELL)));
    let n = i32(GRID);
    var best = 1.0e9;
    var needles = 0.0;
    let qx0 = u32((((c.x - 1) % n) + n) % n);
    let qx1 = u32(((c.x % n) + n) % n);
    let qx2 = u32((((c.x + 1) % n) + n) % n);
    for (var y = -1; y <= 1; y++) {
        let qy = (((c.y + y) % n) + n) % n;
        let row = u32(qy) * GRID;
        for (var x = 0; x < 3; x++) {
            let qx = select(select(qx0, qx1, x == 1), qx2, x == 2);
            let t = inst[row + qx];
            if (bitcast<f32>(t.y) < -1.0e6) { continue; }
            let at = vec2<f32>(bitcast<f32>(t.x), bitcast<f32>(t.z));
            let dv = xz - at;
            let d2 = dot(dv, dv);
            if (d2 > 144.0) { continue; }
            let v = i_var(t.w);
            if (v_is(v, VF_DEAD)) { continue; }       // a dead tree drops nothing
            let dxz = sqrt(d2);
            let sc = i_scale(t.w);
            let r = g.variants[v].w * sc;
            let l = 1.0 - smoothstep(0.35, 0.95, dxz / r);
            tree_litter = max(tree_litter, l);
            if (v_is(v, VF_NEEDLES)) { needles = max(needles, l); }
            let rad = g.vfx[v].x * sc;
            if (dxz - rad < best && !v_is(v, VF_SHRUB)) { best = dxz - rad; tree_foot = vec3<f32>(at, rad); }
        }
    }
    if (tree_litter > 0.0) { tree_needles = needles / max(tree_litter, 1.0e-3); }
}
