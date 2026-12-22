// Loose wood in the surf: logs, branches and bark lift off the sand when the water under them is deep enough, go where it runs, turn with
// it, and stay where it leaves them. After propscom.wgsl.
@group(0) @binding(80) var<storage, read_write> slots: array<vec4<u32>>;
@group(0) @binding(82) var<storage, read> pmesh: array<vec4<f32>>;
@group(0) @binding(168) var sh_a: texture_2d<f32>;
@group(0) @binding(169) var<uniform> shu: array<vec4<f32>, 4>;
@group(0) @binding(176) var sh_b: texture_2d<f32>;
@group(0) @binding(182) var sh_bed: texture_2d<f32>;
fn at(p: vec2<f32>, inv_w: f32) -> vec2<i32> { return vec2<i32>(floor(p * inv_w)) & vec2<i32>(511); }
// p moved on by step. Far from the middle of the world 32 bits hold a place in steps of up to millimetres: what is less than a step is taken
// by chance, or slow wood would stand still there
fn moved(p: f32, step: f32, dice: f32) -> f32 {
    let u = max(bitcast<f32>(bitcast<u32>(abs(p)) + 1u) - abs(p), 1.0e-6);
    return p + floor(step / u + dice) * u;
}
@compute @workgroup_size(256)
fn pdrift(@builtin(global_invocation_id) gid: vec3<u32>) {
    let slot = gid.x;
    if (slot >= PSLOTS) { return; }
    let b = slots[slot * 2u + 1u];
    let sc = bitcast<f32>(b.x);
    if (sc <= 0.0) { return; }
    let a = slots[slot * 2u];
    let m = a.w & 255u;
    if (pmesh[m].w > 2.5) { return; }
    var p = bitcast<vec3<f32>>(a.xyz);
    let o = abs(p.xz - shu[0].xy);
    if (max(o.x, o.y) > shu[0].z * 0.9 || p.y > 3.0 || p.y < -6.0) { return; }
    let B = prop_basis(a, b);
    let L = pmesh[m].x * sc;
    let thick = clamp((pmesh[m].y - min(pmesh[m].z, 0.0)) * sc, 0.03, 0.8);
    let ax2 = dot(B.x.xz, B.x.xz);
    let ax = select(vec2<f32>(1.0, 0.0), B.x.xz * inverseSqrt(max(ax2, 1.0e-12)), ax2 > 1.0e-10);
    let side = vec2<f32>(-ax.y, ax.x) * (thick * 0.5 + 0.3);
    let inv_w = 1.0 / shu[0].w;
    var deep = 0.0;
    var y = 0.0;
    var v = vec2<f32>(0.0);
    var spin = 0.0;
    var bed = 0.0;
    for (var k = -1; k <= 1; k++) {
        let q = p.xz + ax * (f32(k) * 0.6 * L);
        let s = textureLoad(sh_a, at(q, inv_w), 0);
        let f = 0.5 * (textureLoad(sh_b, at(q + side, inv_w), 0).xy + textureLoad(sh_b, at(q - side, inv_w), 0).xy);
        deep += s.y;
        y += s.x;
        v += f;
        spin += f32(k) * dot(f, vec2<f32>(-ax.y, ax.x)) * 0.5;
        bed += textureLoad(sh_bed, at(q, inv_w), 0).x;
    }
    deep *= (1.0 / 3.0);
    y *= (1.0 / 3.0);
    v *= (1.0 / 3.0);
    bed *= (1.0 / 3.0);
    let up = smoothstep(0.30, 0.65, deep / thick);             // how far the water carries it
    let dt = shu[3].x;                                       // the length of the frame, as the surf has it: 0 when time stands, never long
    let rest = bed - 0.04;
    if (up <= 0.0 && abs(p.y - rest) < 0.02) { return; }
    v *= up * 0.8;
    let sp2 = dot(v, v);
    if (sp2 > 9.0) { v *= 3.0 * inverseSqrt(sp2); }
    let hz = hash_u(slot * 6151u + bitcast<u32>(p.z) + bitcast<u32>(g.cam_pos.w));
    p.x = moved(p.x, v.x * dt, f32(hz & 0xffffu) * (1.0 / 65536.0));
    p.z = moved(p.z, v.y * dt, f32(hz >> 16u) * (1.0 / 65536.0));
    let to = max(rest, mix(rest, y - 0.62 * thick, up));
    p.y += clamp(to - p.y, -1.2 * dt, 2.5 * dt);
    // the turn is kept in steps of a tenth of a degree: what is less than a step is taken by chance
    let w = clamp(spin / max(0.6 * L, 0.2), -1.5, 1.5) * up * dt * (4096.0 / 6.2831853);
    let dice = f32(hash_u(slot * 7919u + bitcast<u32>(p.x) + bitcast<u32>(g.cam_pos.w)) & 0xffffu) * (1.0 / 65536.0);
    let yaw = u32(i32((a.w >> 8u) & 4095u) - i32(floor(w + dice)) + 4096) & 4095u;
    // it lies as the water or the sand under it does
    let e = max(L * 0.5, 0.3);
    let inv_2e = 0.5 / e;
    var gr = vec2<f32>(0.0);
    if (up > 0.3) { gr = vec2<f32>(textureLoad(sh_a, at(p.xz + vec2<f32>(e, 0.0), inv_w), 0).x - textureLoad(sh_a, at(p.xz - vec2<f32>(e, 0.0), inv_w), 0).x, textureLoad(sh_a, at(p.xz + vec2<f32>(0.0, e), inv_w), 0).x - textureLoad(sh_a, at(p.xz - vec2<f32>(0.0, e), inv_w), 0).x) * inv_2e; }
    else { gr = vec2<f32>(textureLoad(sh_bed, at(p.xz + vec2<f32>(e, 0.0), inv_w), 0).x - textureLoad(sh_bed, at(p.xz - vec2<f32>(e, 0.0), inv_w), 0).x, textureLoad(sh_bed, at(p.xz + vec2<f32>(0.0, e), inv_w), 0).x - textureLoad(sh_bed, at(p.xz - vec2<f32>(0.0, e), inv_w), 0).x) * inv_2e; }
    let tr = vec3<f32>(-clamp(gr.x, -0.5, 0.5), 1.0, -clamp(gr.y, -0.5, 0.5));
    let t = mix(unpack2x16snorm(b.y), (tr * inverseSqrt(max(dot(tr, tr), 1.0e-12))).xz, 1.0 - pow(0.9, dt * 60.0));      // a tenth of the way each 60th of a second
    slots[slot * 2u] = vec4<u32>(bitcast<u32>(p.x), bitcast<u32>(p.y), bitcast<u32>(p.z), (a.w & ~(4095u << 8u)) | (yaw << 8u));
    slots[slot * 2u + 1u].y = pack2x16snorm(t);
}
