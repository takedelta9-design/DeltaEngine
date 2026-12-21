// Lashes and brows: every strand lies along the shell that came with the body, and follows it. Hair is combed by comb.wgsl.
struct Point { tri: u32, bary: u32, lift: f32, along: u32 }
struct Info { per: u32, kind: u32, width: f32, v0: u32, count: u32, a: u32, b: u32, guides: u32 }
@group(0) @binding(0) var<storage, read> point: array<Point>;
@group(0) @binding(1) var<storage, read> vert: array<f32>;       // the shell as it is now: 11 numbers a point
@group(0) @binding(2) var<storage, read> tri: array<u32>;
@group(0) @binding(3) var<storage, read_write> out: array<vec4<f32>>; // place and how far along; normal and the strand's number
@group(0) @binding(4) var<uniform> info: Info;

fn v3(i: u32) -> vec3<f32> { return vec3<f32>(vert[i], vert[i + 1u], vert[i + 2u]); }
@compute @workgroup_size(64)
fn place(@builtin(global_invocation_id) g: vec3<u32>) {
    let i = g.x;
    if (i >= info.count) { return; }
    let p = point[i];
    let inv_u16 = 1.0 / 65535.0;
    let x = f32(p.bary & 0xffffu) * inv_u16;
    let y = f32(p.bary >> 16u) * inv_u16;
    let b = vec3<f32>(x, y, max(1.0 - x - y, 0.0));
    let q = (vec3<u32>(tri[p.tri * 3u], tri[p.tri * 3u + 1u], tri[p.tri * 3u + 2u]) + info.v0) * 11u;
    let n_raw = v3(q.x + 3u) * b.x + v3(q.y + 3u) * b.y + v3(q.z + 3u) * b.z;
    let n = n_raw * inverseSqrt(max(dot(n_raw, n_raw), 1.0e-12));
    out[i * 2u] = vec4<f32>(v3(q.x) * b.x + v3(q.y) * b.y + v3(q.z) * b.z + n * p.lift, f32(p.along & 0xffffu) * inv_u16);
    out[i * 2u + 1u] = vec4<f32>(n, f32(p.along >> 16u) * (0.999 / 65535.0));
}
