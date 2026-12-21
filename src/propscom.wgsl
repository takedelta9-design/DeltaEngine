// What lies on the ground: fallen wood, stones, ferns and herbs, all scanned (tools/props_mesh.py). Shared by the passes that place, pick and draw.
//   near grid: small things, one slot per PC0 m cell; far grid: logs, stumps and big rocks, one per PC1 m. Both are toruses around the camera
//   slot a: f32 x, y, z; mesh 8 bits, turn 12, forest 8        b: f32 scale (0 = empty), tilt x z snorm16, moss dry snow rnd unorm8, tag
const PN0: u32 = 256u;
const PC0: f32 = 1.6;
const PN1: u32 = 160u;
const PC1: f32 = 7.0;
const PSLOTS: u32 = 91136u;        // PN0^2 + PN1^2
const PALL: u32 = 91392u;          // and after them what somebody has picked up, written by Props::sync: its turn is a whole one (b.y, b.w)
fn prop_cell(slot: u32) -> vec2<i32> {
    let big = slot >= PN0 * PN0;
    let n = i32(select(PN0, PN1, big));
    let sl = i32(select(slot, slot - PN0 * PN0, big));
    let base = vec2<i32>(floor(g.cam_pos.xz * select(1.0 / PC0, 1.0 / PC1, big))) - vec2<i32>(n >> 1u);
    let dd = vec2<i32>(sl % n, sl / n) - base;
    return base + vec2<i32>(((dd.x % n) + n) % n, ((dd.y % n) + n) % n);
}
// kinds: 0 bark, 1 branch, 2 log, 3 stump, 4 fern, 5 big rock, 6 rock, 7 boulder, 8 nettle, 9 dandelion, 10 dock
fn is_plant(kind: u32) -> bool { return kind == 4u || kind >= 8u; }
fn prop_reach(r: f32, big: bool) -> f32 { return clamp(r * 420.0, 40.0, select(195.0, 540.0, big)); }      // some four pixels across at the end
fn prop_flat(r: f32) -> f32 { return max(clamp(r * 42.0, 14.0, 90.0), prop_near(r) * 1.4); }                // an impostor from here on
fn prop_near(r: f32) -> f32 { return clamp(r * 16.0, 5.0, 36.0); }       // full detail to here, gone at 1.35 times that
struct PBasis { x: vec3<f32>, y: vec3<f32>, z: vec3<f32> }
fn prop_basis(a: vec4<u32>, b: vec4<u32>) -> PBasis {
    if ((a.w & 0x10000000u) != 0u) {
        let q = normalize(vec4<f32>(unpack2x16snorm(b.y), unpack2x16snorm(b.w)));
        let t = q.xyz * 2.0;
        return PBasis(vec3<f32>(1.0 - t.y * q.y - t.z * q.z, t.x * q.y + t.z * q.w, t.x * q.z - t.y * q.w),
                      vec3<f32>(t.x * q.y - t.z * q.w, 1.0 - t.x * q.x - t.z * q.z, t.y * q.z + t.x * q.w),
                      vec3<f32>(t.x * q.z + t.y * q.w, t.y * q.z - t.x * q.w, 1.0 - t.x * q.x - t.y * q.y));
    }
    let t = unpack2x16snorm(b.y);
    let up_r = vec3<f32>(t.x, sqrt(max(1.0 - dot(t, t), 0.01)), t.y);
    let up = up_r * inverseSqrt(max(dot(up_r, up_r), 1.0e-12));
    let yaw = f32((a.w >> 8u) & 4095u) * (6.2831853 / 4096.0);
    let f = vec3<f32>(cos(yaw), 0.0, -sin(yaw));
    let xr = f - up * dot(f, up);
    let x = xr * inverseSqrt(max(dot(xr, xr), 1.0e-12));
    return PBasis(x, up, cross(x, up));
}
// the baked views (propsbake.wgsl): PV_N x PV_N directions, an octahedron's upper half laid out flat
const PV_N: u32 = 8u;
const PV_T: f32 = 64.0;            // texels per side of a view
const PV_PAD: f32 = 0.94;          // how much of its tile the mesh fills
fn pview_dir(cell: vec2<f32>) -> vec3<f32> {
    let e = cell * (2.0 / f32(PV_N - 1u)) - 1.0;
    let h = vec2<f32>(e.x + e.y, e.x - e.y) * 0.5;
    let v = vec3<f32>(h.x, 1.0 - abs(h.x) - abs(h.y), h.y);
    return v * inverseSqrt(max(dot(v, v), 1.0e-12));
}
fn pview_grid(d: vec3<f32>) -> vec2<f32> {
    let u = vec3<f32>(d.x, max(d.y, 0.0), d.z) * (1.0 / max(abs(d.x) + max(d.y, 0.0) + abs(d.z), 1.0e-5));
    return clamp(vec2<f32>(u.x + u.z, u.x - u.z) * 0.5 + 0.5, vec2<f32>(0.0), vec2<f32>(1.0)) * f32(PV_N - 1u);
}
fn pview_frame(f: vec3<f32>) -> PBasis {
    let xr = cross(select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, -1.0), f.y > 0.99), f);
    let x = xr * inverseSqrt(max(dot(xr, xr), 1.0e-12));
    return PBasis(x, cross(f, x), f);
}
fn pview_uv(c: vec2<f32>) -> vec2<f32> { return vec2<f32>(0.5 + 0.5 * PV_PAD * c.x, 0.5 - 0.5 * PV_PAD * c.y); }
fn poct_enc(n: vec3<f32>) -> vec2<f32> {
    let p = n.xz * (1.0 / max(abs(n.x) + abs(n.y) + abs(n.z), 1.0e-6));
    if (n.y >= 0.0) { return p; }
    return (1.0 - abs(p.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0));
}
fn poct_dec(e: vec2<f32>) -> vec3<f32> {
    let y = 1.0 - abs(e.x) - abs(e.y);
    var p = e;
    if (y < 0.0) { p = (1.0 - abs(e.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), e >= vec2<f32>(0.0)); }
    let v = vec3<f32>(p.x, y, p.y);
    return v * inverseSqrt(max(dot(v, v), 1.0e-12));
}
