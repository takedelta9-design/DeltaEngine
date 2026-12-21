// Picks the things worth drawing this frame into one list per mesh and level of detail, and the casters of a shadow map. After propscom.wgsl.
@group(0) @binding(80) var<storage, read> slots: array<vec4<u32>>;
@group(0) @binding(82) var<storage, read> pmesh: array<vec4<f32>>;
@group(0) @binding(83) var<storage, read_write> plist: array<u32>;
@group(0) @binding(84) var<storage, read_write> pargs: array<atomic<u32>>;      // 5 per draw
@group(0) @binding(10) var<uniform> cidx: vec4<u32>;                             // x: cascade, y: number of draws, z: instances per draw, w: impostors at most
fn push(draw: u32, slot: u32) {
    let k = atomicAdd(&pargs[draw * 5u + 1u], 1u);
    if (k < cidx.z) { plist[draw * cidx.z + k] = slot; }
}
var<workgroup> wg_imp: atomic<u32>;
var<workgroup> wg_imp_base: u32;

@compute @workgroup_size(256)
fn pcull(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    if (lid.x == 0u) { atomicStore(&wg_imp, 0u); }
    workgroupBarrier();
    let slot = gid.x;
    var imp_off = 0u;
    var is_imp = false;
    if (slot < PALL) {
        let sc = bitcast<f32>(slots[slot * 2u + 1u].x);
        if (sc > 0.0) {
            let a = slots[slot * 2u];
            let m = a.w & 255u;
            let r = pmesh[m].x * sc;
            let p = bitcast<vec3<f32>>(a.xyz);
            let dp = p - g.cam_pos.xyz;
            let d2 = dot(dp, dp);
            let reach = prop_reach(r, slot >= PN0 * PN0);
            if (d2 <= reach * reach && dot(dp, g.cam_fwd.xyz) >= -r) {
                var inside = true;
                for (var k = 0u; k < 4u; k++) {
                    if (dot(g.planes[k].xyz, p) + g.planes[k].w < -r) { inside = false; break; }
                }
                if (inside) {
                    let d = sqrt(d2);
                    if (d <= 6.0 || !occluded(p + vec3<f32>(0.0, pmesh[m].y * sc * 0.5, 0.0), r * 1.1, d)) {
                        let l = prop_near(r);
                        if (d < l * 1.35) { push(m * 2u, slot); }
                        let l2 = prop_flat(r);
                        if (d > l && d < l2 * 1.25) { push(m * 2u + 1u, slot); }
                        if (d > l2) {
                            is_imp = true;
                            imp_off = atomicAdd(&wg_imp, 1u);
                        }
                    }
                }
            }
        }
    }
    workgroupBarrier();
    if (lid.x == 0u) {
        let cnt = atomicLoad(&wg_imp);
        if (cnt > 0u) { wg_imp_base = atomicAdd(&pargs[cidx.y * 5u + 1u], cnt); }
    }
    workgroupBarrier();
    if (is_imp) {
        let k = wg_imp_base + imp_off;
        if (k < cidx.w) { plist[cidx.y * cidx.z + k] = slot; }
    }
}
@compute @workgroup_size(256)
fn pscull(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (g.sun.y <= -0.01) { return; }
    let slot = gid.x;
    if (slot >= PALL) { return; }
    let sc = bitcast<f32>(slots[slot * 2u + 1u].x);
    if (sc <= 0.0) { return; }
    let a = slots[slot * 2u];
    let m = a.w & 255u;
    let r = pmesh[m].x * sc;
    if (is_plant(u32(pmesh[m].w)) || r < 0.16) { return; }
    let p = bitcast<vec3<f32>>(a.xyz);
    let dp = p - g.cam_pos.xyz;
    let max_d = select(100.0, 220.0, slot >= PN0 * PN0);
    if (dot(dp, dp) > max_d * max_d) { return; }
    let sm = g.sm[cidx.x];
    let l = sm * vec4<f32>(p, 1.0);
    let m_z = r * length(vec3<f32>(sm[0].z, sm[1].z, sm[2].z));
    if (max(abs(l.x), abs(l.y)) > 1.0 + r * (1.0 / g.sm_r[cidx.x]) || l.z > 1.0 + m_z) { return; }
    push(m, slot);
}
// everything that can shade the ground close by, plants too, for near sun map cidx.x
@compute @workgroup_size(256)
fn pnear(@builtin(global_invocation_id) gid: vec3<u32>) {
    let slot = gid.x;
    if (slot >= PALL) { return; }
    let sc = bitcast<f32>(slots[slot * 2u + 1u].x);
    if (sc <= 0.0) { return; }
    let a = slots[slot * 2u];
    let m = a.w & 255u;
    let r = pmesh[m].x * sc;
    let p = bitcast<vec3<f32>>(a.xyz);
    let dp = p - g.cam_pos.xyz;
    let d2 = dot(dp, dp);
    let max_d = prop_reach(r, slot >= PN0 * PN0) * 0.9;
    if (d2 > max_d * max_d) { return; }
    let l = near_at(cidx.x, p, vec3<f32>(0.0));
    if (max(abs(l.x), abs(l.y)) > 1.0 + r * (1.0 / nsm.c[cidx.x].w)) { return; }
    let pn = prop_near(r) * 1.2;
    push(m * 2u + select(1u, 0u, cidx.x == 0u && d2 < pn * pn), slot);
}
// what lies on the shore around the camera (shore.rs): stones and stems stand in the way of the water, and are seen through it
@group(0) @binding(169) var<uniform> shu: array<vec4<f32>, 3>;
@compute @workgroup_size(256)
fn pshore(@builtin(global_invocation_id) gid: vec3<u32>) {
    let slot = gid.x;
    if (slot >= PSLOTS) { return; }
    let sc = bitcast<f32>(slots[slot * 2u + 1u].x);
    if (sc <= 0.0) { return; }
    let a = slots[slot * 2u];
    let m = a.w & 255u;
    let r = pmesh[m].x * sc;
    let p = bitcast<vec3<f32>>(a.xyz);
    let o = abs(p.xz - shu[0].xy);
    if (is_plant(u32(pmesh[m].w)) || r < 0.07 || max(o.x, o.y) > shu[0].z + r || p.y > 2.2 || p.y + 2.0 * r < -4.0) { return; }
    let dp = p - g.cam_pos.xyz;
    let pn = prop_near(r) * 1.1;
    push(m * 2u + select(1u, 0u, dot(dp, dp) < pn * pn), slot);
}
@compute @workgroup_size(64)
fn pclamp(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x < cidx.y) { atomicMin(&pargs[gid.x * 5u + 1u], cidx.z); }
    if (gid.x == cidx.y && cidx.w > 0u) { atomicMin(&pargs[gid.x * 5u + 1u], cidx.w); }
}
