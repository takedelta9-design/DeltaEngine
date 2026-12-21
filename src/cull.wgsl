@group(0) @binding(1) var<storage, read> inst: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read_write> visible: array<u32>;
@group(0) @binding(3) var<storage, read_write> args: array<atomic<u32>, 4>;
@group(0) @binding(7) var<storage, read_write> bins: array<atomic<u32>, 64>; // [0..32) histogram, [32..64) write cursors
@group(0) @binding(18) var<storage, read_write> near_list: array<u32>;         // 48 mesh slots x NEAR_CAP trees close enough for a real mesh
@group(0) @binding(19) var<storage, read_write> near_args: array<atomic<u32>, 384>; // 48 x indexed indirect args (8 u32 each)

@group(0) @binding(20) var<storage, read_write> hsv: array<f32>;                // terrain-shadow visibility per drawn tree, computed once here (not once per quad corner)

const NBINS: u32 = 32u;
const NOBIN: u32 = 0xffffffffu;
// the list holds the tree (24 bits) and how much sun reaches it past hills and clouds (8 bits), so the mesh need not ask per vertex
fn near_push(slot: u32, i: u32) {
    let k = atomicAdd(&near_args[slot * 8u + 1u], 1u);
    if (k < NEAR_CAP) { near_list[slot * NEAR_CAP + k] = i; }
}

var<workgroup> wg_bins: array<atomic<u32>, 32>;
var<workgroup> wg_base: array<u32, 32>;

// returns the distance bin (front to back) of a tree that passes the distance and frustum tests
fn bin_of(i: u32, push: bool) -> u32 {
    let ins = inst[i];
    let py = bitcast<f32>(ins.y);
    if (py < -1.0e6) { return NOBIN; }
    let p = vec3<f32>(bitcast<f32>(ins.x), py, bitcast<f32>(ins.z));
    let w = ins.w;
    let sc = i_scale(w);
    let v = g.variants[i_var(w)];
    let rad = (v.w + length(v.xz)) * sc;
    let c = p + vec3<f32>(0.0, v.y * sc, 0.0);
    let rel = c - g.cam_pos.xyz;
    let d2 = dot(rel, rel);
    let dmax = select(g.sun.w, min(g.far.y, g.sun.w), g.far.z > 0.5);
    if (d2 > dmax * dmax) { return NOBIN; }
    if (!push && d2 < MID0 * MID0) { return NOBIN; }
    if (g.info.y != 0u) {
        if (dot(rel, g.cam_fwd.xyz) < -rad) { return NOBIN; }
        for (var k = 0u; k < 4u; k++) {
            if (dot(g.planes[k].xyz, c) + g.planes[k].w < -rad) { return NOBIN; }
        }
    }
    let d = sqrt(d2);
    if (g.info.y != 0u && occluded(c, rad, d)) { return NOBIN; }
    if (push && d2 < MID1 * MID1) {
        let v_idx = i_var(w);
        var hs = 0.0;
        var cs = 0.0;
        if (g.sun.y > -0.01) {
            hs = hill_shadow(c + vec3<f32>(0.0, v.w * sc * 0.4, 0.0));
            if (hs > 0.002) { cs = cloud_shadow(c); }
        }
        let word = i | (u32(hs * cs * 255.0 + 0.5) << 24u);
        if (d2 < NEAR1 * NEAR1) { near_push(v_idx, word); }
        if (d2 > NEAR0 * NEAR0 && d2 < THIN1 * THIN1) { near_push(v_idx + 16u, word); }
        if (d2 > THIN0 * THIN0) { near_push(v_idx + 32u, word); }
    }
    if (d2 < MID0 * MID0) { return NOBIN; }
    return min(u32(sqrt(d / dmax) * f32(NBINS)), NBINS - 1u);
}

// Only the trees that can be drawn at all are looked at: the k-th cell of the square block around the camera that holds everything
// within the drawing distance (9.4 million cells in the world's window, 0.8 million within 2.7 km). Returns the cell's slot.
fn cull_slot(k: u32) -> u32 {
    let inv_cell = 1.0 / CELL;
    let dmax = select(g.sun.w, min(g.far.y, g.sun.w), g.far.z > 0.5);
    let b = min(GRID, u32(ceil(min(dmax, 1.0e5) * inv_cell)) * 2u + 2u);
    if (k >= b * b) { return NOBIN; }
    let c = vec2<i32>(floor(g.cam_pos.xz * inv_cell)) - vec2<i32>(i32(b / 2u)) + vec2<i32>(i32(k % b), i32(k / b));
    let n = i32(GRID);
    let s = ((c % vec2<i32>(n)) + vec2<i32>(n)) % vec2<i32>(n);
    return u32(s.y) * GRID + u32(s.x);
}

@compute @workgroup_size(256)
fn count(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    if (lid.x < NBINS) { atomicStore(&wg_bins[lid.x], 0u); }
    workgroupBarrier();
    let i = cull_slot(gid.x);
    if (i != NOBIN) {
        let b = bin_of(i, true);
        if (b != NOBIN) { atomicAdd(&wg_bins[b], 1u); }
    }
    workgroupBarrier();
    if (lid.x < NBINS) {
        let c = atomicLoad(&wg_bins[lid.x]);
        if (c > 0u) { atomicAdd(&bins[lid.x], c); }
    }
}

@compute @workgroup_size(1)
fn prefix() {
    var sum = 0u;
    for (var b = 0u; b < NBINS; b++) {
        atomicStore(&bins[NBINS + b], sum);
        sum += atomicLoad(&bins[b]);
    }
    atomicStore(&args[1], sum);
    for (var v = 0u; v < 48u; v++) {
        atomicStore(&near_args[v * 8u + 1u], min(atomicLoad(&near_args[v * 8u + 1u]), NEAR_CAP));
    }
}

@compute @workgroup_size(256)
fn scatter(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    if (lid.x < NBINS) { atomicStore(&wg_bins[lid.x], 0u); }
    workgroupBarrier();
    let i = cull_slot(gid.x);
    var b = NOBIN;
    var slot_off = 0u;
    if (i != NOBIN) {
        b = bin_of(i, false);
        if (b != NOBIN) { slot_off = atomicAdd(&wg_bins[b], 1u); }
    }
    workgroupBarrier();
    if (lid.x < NBINS) {
        let cnt = atomicLoad(&wg_bins[lid.x]);
        if (cnt > 0u) { wg_base[lid.x] = atomicAdd(&bins[NBINS + lid.x], cnt); }
    }
    workgroupBarrier();
    if (b != NOBIN) {
        let idx = wg_base[b] + slot_off;
        visible[idx] = i;
        var hv = 0.0;
        if (g.sun.y > -0.01) {
            let ins = inst[i];
            let p = vec3<f32>(bitcast<f32>(ins.x), bitcast<f32>(ins.y), bitcast<f32>(ins.z));
            let sc = i_scale(ins.w);
            let yaw = f32((ins.w >> 11u) & 4095u) * (6.2831853 / 4096.0);
            let v = g.variants[i_var(ins.w)];
            let s = sin(yaw);
            let c = cos(yaw);
            let cl = v.xyz * sc;
            let cw = p + vec3<f32>(c * cl.x + s * cl.z, cl.y, -s * cl.x + c * cl.z);
            let hs = hill_shadow(cw + vec3<f32>(0.0, v.w * sc * 0.4, 0.0));
            if (hs > 0.002) { hv = hs * cloud_shadow_far(cw); }
        }
        hsv[idx] = hv;
    }
}
