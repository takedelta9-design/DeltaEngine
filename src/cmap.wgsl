// Max-height pyramid, levels 1..7 (level 0 is written by cgen). The torus wraps cleanly: a parent's children are slots 2i, 2i+1.
@group(0) @binding(23) var<storage, read_write> fmip: array<f32>;   // level 0 = 4096^2 ... level 7 = 32^2
@group(0) @binding(24) var<uniform> mlev: vec4<u32>;               // x = level being built

const MOFF: array<u32, 8> = array<u32, 8>(0u, 16777216u, 20971520u, 22020096u, 22282240u, 22347776u, 22364160u, 22368256u);

@compute @workgroup_size(256)
fn cmip_up(@builtin(global_invocation_id) gid: vec3<u32>) {
    let l = mlev.x;                       // level to build from level l-1
    let sz = HM >> l;
    let i = gid.x + gid.y * 65535u * 256u;
    if (i >= sz * sz) { return; }
    let mask = sz - 1u;
    let ps = sz << 1u;
    let base = MOFF[l - 1u] + ((i & ~mask) << 2u) + ((i & mask) << 1u);
    let a = fmip[base];
    let b = fmip[base + 1u];
    let c = fmip[base + ps];
    let d = fmip[base + ps + 1u];
    fmip[MOFF[l] + i] = max(max(a, b), max(c, d));
}
