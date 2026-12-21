// Instance streaming. The instance buffer is a torus of GRID x GRID cell slots: slot = global cell mod GRID. When the window centre
// moves only the slots whose global cell changed are rewritten (a thin strip), so trees appear ahead of the camera and vanish behind
// it one row at a time. An empty cell is written as an instance parked far below the world (the cull passes drop it by distance).
@group(0) @binding(1) var<storage, read_write> inst: array<vec4<u32>>;

fn pmod(a: i32, n: i32) -> i32 { return ((a % n) + n) % n; }

@compute @workgroup_size(16, 16)
fn gen(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= GRID || gid.y >= GRID) { return; }
    let k = gid.y * GRID + gid.x;
    let n = i32(GRID);
    let half_n = n >> 1u;
    let inv_cell = 1.0 / CELL;
    let s = vec2<i32>(gid.xy);
    let o = vec2<i32>(round(g.win.xy * inv_cell)) - vec2<i32>(half_n);
    let cg = o + vec2<i32>(pmod(s.x - o.x, n), pmod(s.y - o.y, n));
    if (g.win.z < 1.0e8) {
        let oo = vec2<i32>(round(g.win.zw * inv_cell)) - vec2<i32>(half_n);
        let cgo = oo + vec2<i32>(pmod(s.x - oo.x, n), pmod(s.y - oo.y, n));
        if (cgo.x == cg.x && cgo.y == cg.y) { return; }   // this slot already holds this cell
    }
    let empty = vec4<u32>(0u, bitcast<u32>(-1.0e7), 0u, 0u);
    let key = cell_key(cg.x, cg.y);
    let p = cell_tree_pos(cg.x, cg.y, key);
    let tc = cell_tree(p, key);
    if (!tc.ok) { inst[k] = empty; return; }
    inst[k] = vec4<u32>(bitcast<u32>(p.x), bitcast<u32>(tc.y - 0.4), bitcast<u32>(p.y), tc.w);
}
