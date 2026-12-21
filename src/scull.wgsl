@group(0) @binding(1) var<storage, read> inst: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read_write> list: array<u32>;
@group(0) @binding(3) var<storage, read_write> args: array<atomic<u32>, 4>;
@group(0) @binding(10) var<uniform> cidx: vec4<u32>;

var<workgroup> wg_cnt: atomic<u32>;
var<workgroup> wg_base: u32;

// trees whose footprint touches this shadow cascade
@compute @workgroup_size(256)
fn scull(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    if (lid.x == 0u) { atomicStore(&wg_cnt, 0u); }
    workgroupBarrier();
    let i = gid.x;
    var keep = false;
    var slot_off = 0u;
    if (i < g.info.x) {
        let ins = inst[i];
        let py = bitcast<f32>(ins.y);
        if (py >= -1.0e6) {
            let p = vec3<f32>(bitcast<f32>(ins.x), py, bitcast<f32>(ins.z));
            let w = ins.w;
            let sc = i_scale(w);
            let v = g.variants[i_var(w)];
            let c = p + vec3<f32>(0.0, v.y * sc, 0.0);
            let sm = g.sm[cidx.x];
            let l = sm * vec4<f32>(c, 1.0);
            let rad = (v.w * 1.04 + length(v.xz)) * sc;
            let m = rad * (1.0 / g.sm_r[cidx.x]);
            let m_z = rad * length(vec3<f32>(sm[0].z, sm[1].z, sm[2].z));
            if (abs(l.x) <= 1.0 + m && abs(l.y) <= 1.0 + m && l.z <= 1.0 + m_z) {
                keep = true;
                slot_off = atomicAdd(&wg_cnt, 1u);
            }
        }
    }
    workgroupBarrier();
    if (lid.x == 0u) {
        let cnt = atomicLoad(&wg_cnt);
        if (cnt > 0u) { wg_base = atomicAdd(&args[1], cnt); }
    }
    workgroupBarrier();
    if (keep) {
        list[wg_base + slot_off] = i;
    }
}
