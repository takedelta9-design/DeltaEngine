// Catmull-Clark on the GPU: every new point is a short weighted sum of points of the coarser level. The tables never change, so a moving body
// costs two of these passes and one for the normals.
@group(0) @binding(0) var<storage, read> src: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read> first: array<u32>;
@group(0) @binding(2) var<storage, read> ent: array<vec2<u32>>;
@group(0) @binding(3) var<storage, read_write> dst: array<vec4<f32>>;

var<workgroup> sf: array<u32, 65>;

@compute @workgroup_size(64)
fn points(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>, @builtin(num_workgroups) nw: vec3<u32>) {
    let i = id.x + id.y * nw.x * 64u;
    let fl = arrayLength(&first);
    if (i < fl) { sf[lid.x] = first[i]; }
    if (lid.x == 0u && i + 64u < fl) { sf[64] = first[i + 64u]; }
    workgroupBarrier();
    if (i + 1u >= fl) { return; }
    var p = vec3<f32>(0.0);
    let end = sf[lid.x + 1u];
    for (var k = sf[lid.x]; k < end; k++) {
        let e = ent[k];
        p += src[e.x].xyz * bitcast<f32>(e.y);
    }
    dst[i] = vec4<f32>(p, 1.0);
}
@compute @workgroup_size(64)
fn normals(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>, @builtin(num_workgroups) nw: vec3<u32>) {
    let i = id.x + id.y * nw.x * 64u;
    let fl = arrayLength(&first);
    if (i < fl) { sf[lid.x] = first[i]; }
    if (lid.x == 0u && i + 64u < fl) { sf[64] = first[i + 64u]; }
    workgroupBarrier();
    if (i + 1u >= fl) { return; }
    let p = src[i].xyz;
    var n = vec3<f32>(0.0);
    let end = sf[lid.x + 1u];
    for (var k = sf[lid.x]; k < end; k++) {
        let e = ent[k];
        n += cross(src[e.x].xyz - p, src[e.y].xyz - p);
    }
    dst[i] = vec4<f32>(n * inverseSqrt(max(dot(n, n), 1e-24)), 0.0);
}
