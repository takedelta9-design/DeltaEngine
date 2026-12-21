// Picks the small plants worth drawing: for the view a list per species in full shape and one of all impostors, for the sun maps two per species, full
// and simple shape. After floracom.wgsl.
@group(0) @binding(80) var<storage, read> fslots: array<vec4<u32>>;
@group(0) @binding(82) var<storage, read> finfo: array<Flora>;
@group(0) @binding(83) var<storage, read_write> flist: array<u32>;
@group(0) @binding(84) var<storage, read_write> fargs: array<atomic<u32>>;       // 5 per draw, after them 4 for the impostors
@group(0) @binding(85) var<storage, read_write> fimps: array<u32>;
@group(0) @binding(10) var<uniform> fsel: vec4<u32>;                             // x: number of species, y: sun map (2 = the view)
fn push(sp: u32, far: bool, slot: u32) {
    let k = atomicAdd(&fargs[(sp * 2u + u32(far)) * 5u + 1u], 1u);
    if (k < select(FNEAR, FFAR, far)) { flist[sp * (FNEAR + FFAR) + select(0u, FNEAR, far) + k] = slot; }
}
@compute @workgroup_size(256)
fn flcull(@builtin(global_invocation_id) gid: vec3<u32>) {
    let slot = gid.x;
    if (slot >= FSLOTS) { return; }
    let sc = bitcast<f32>(fslots[slot * 2u + 1u].x);
    if (sc <= 0.0) { return; }
    let a = fslots[slot * 2u];
    let p = bitcast<vec3<f32>>(a.xyz);
    let big = fl_big(slot);
    let lev = fl_lev(slot);
    let d = length(p - g.cam_pos.xyz);
    if (d < fl_start(lev, big) || d >= fl_start(lev + 1u, big)) { return; }
    let sp = a.w & 255u;
    let f = finfo[sp];
    let r = max(f.size.x, 0.5 * f.size.y) * sc;
    if (d > fl_reach(r, big, a.w >> 28u, bitcast<f32>(fslots[slot * 2u + 1u].y))) { return; }
    let all = (f.size.y + f.size.x * fl_wide(d, big)) * sc;
    let l = fl_near(r, big);
    for (var k = 0u; k < 4u; k++) { if (dot(g.planes[k].xyz, p) + g.planes[k].w < -all) { return; } }
    if (dot(p - g.cam_pos.xyz, g.cam_fwd.xyz) < -all) { return; }
    if (d < l * 1.35) { push(sp, false, slot); }
    if (d > l) {
        let k = atomicAdd(&fargs[fsel.x * 10u + 1u], 1u);
        if (k < FIMPS) { fimps[k] = slot; }
    }
}
@compute @workgroup_size(256)
fn flsun(@builtin(global_invocation_id) gid: vec3<u32>) {
    let slot = gid.x;
    if (slot >= FSLOTS || fl_lev(slot) > 0u) { return; }
    let sc = bitcast<f32>(fslots[slot * 2u + 1u].x);
    if (sc <= 0.0) { return; }
    let a = fslots[slot * 2u];
    let sp = a.w & 255u;
    let f = finfo[sp];
    let p = bitcast<vec3<f32>>(a.xyz);
    let big = fl_big(slot);
    let r = max(f.size.x, 0.5 * f.size.y) * sc;
    let l = near_at(fsel.y, p, vec3<f32>(0.0));
    if (max(abs(l.x), abs(l.y)) > 1.0 + 2.0 * r / nsm.c[fsel.y].w) { return; }
    let d = length(p - g.cam_pos.xyz);
    if (d > select(clamp(r * 170.0, 30.0, 62.0), clamp(r * 130.0, 110.0, 155.0), big) * 0.9) { return; }
    push(sp, !(fsel.y == 0u && d < clamp(r * 9.0, 3.5, 20.0) * 1.1), slot);
}
@compute @workgroup_size(64)
fn flclamp(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x == 0u) { atomicMin(&fargs[fsel.x * 10u + 1u], FIMPS); }
    if (gid.x < fsel.x * 2u) { atomicMin(&fargs[gid.x * 5u + 1u], select(FNEAR, FFAR, (gid.x & 1u) == 1u)); }
}
