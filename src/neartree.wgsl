// Finds the trees whose stems can throw a shadow into close range sun map cidx.x: a walk over the 48 x 48 tree cells around it.
@group(0) @binding(1) var<storage, read> inst: array<vec4<u32>>;
@group(0) @binding(10) var<uniform> cidx: vec4<u32>;
@group(0) @binding(83) var<storage, read_write> found: array<u32>;
@group(0) @binding(84) var<storage, read_write> pargs: array<atomic<u32>>;      // 5 per variant
const TREES: u32 = 256u;
@compute @workgroup_size(8, 8)
fn ntree(@builtin(global_invocation_id) gid: vec3<u32>) {
    let k = cidx.x;
    let n = i32(GRID);
    // trees stand on the sunny side of their shadows
    let mid = nsm.c[k].xy + g.sun.xz * (8.0 / max(g.sun.y, 0.25));
    let c = vec2<i32>(floor(mid * (1.0 / CELL))) + vec2<i32>(gid.xy) - 24;
    let q = ((c % n) + n) % n;
    let id = u32(q.y) * GRID + u32(q.x);
    let t = inst[id];
    let py = bitcast<f32>(t.y);
    if (py < -1.0e6) { return; }
    let p = vec3<f32>(bitcast<f32>(t.x), py, bitcast<f32>(t.z));
    let v = i_var(t.w);
    let idx = v * 5u + 1u;
    if (atomicLoad(&pargs[idx]) >= TREES) { return; }
    let sc = i_scale(t.w);
    let b = g.variants[v];
    let l = near_at(k, p, vec3<f32>(0.0, b.y * sc, 0.0));
    if (max(abs(l.x), abs(l.y)) > 1.0 + b.w * (sc * (1.0 / nsm.c[k].w)) || l.z > 1.5) { return; }
    let at = atomicAdd(&pargs[idx], 1u);
    if (at < TREES) { found[v * TREES + at] = id; } else { atomicSub(&pargs[idx], 1u); }
}
