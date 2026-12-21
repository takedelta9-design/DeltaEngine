// Toroidal height + canopy maps. Texel slot = global texel index mod 4096, texel size TS = 4.5 m, so the 4096^2 maps are a window onto
// the infinite world that scrolls with the camera: only the strips of texels that entered the window are written. The canopy comes from
// the same per-cell tree generator as the instances (real_top), so it needs no splatting. Level 0 of the max pyramid is written here.
@group(0) @binding(12) var<storage, read_write> hout: array<f32>;
@group(0) @binding(21) var<storage, read_write> chh: array<u32>;
@group(0) @binding(22) var<storage, read_write> ccl: array<u32>;
@group(0) @binding(23) var<storage, read_write> fmip: array<f32>;
@group(0) @binding(25) var<uniform> rr: vec4<u32>;   // x..y = slot rows to (re)generate

fn enc_h(y: f32) -> u32 { return u32(max(y + 64.0, 1.0) * 64.0); }

@compute @workgroup_size(16, 16)
fn cgen(@builtin(global_invocation_id) gid: vec3<u32>) {
    let y = rr.x + gid.y;
    if (gid.x >= HM || y >= rr.y || y >= HM) { return; }
    let s = vec2<i32>(i32(gid.x), i32(y));
    let inv_ts = 1.0 / TS;
    let o = vec2<i32>(round(g.win.xy * inv_ts)) - vec2<i32>(2048);
    let gi = o + ((s - o) & vec2<i32>(4095));
    if (g.win.z < 1.0e8) {
        let oo = vec2<i32>(round(g.win.zw * inv_ts)) - vec2<i32>(2048);
        let go = oo + ((s - oo) & vec2<i32>(4095));
        if (go.x == gi.x && go.y == gi.y) { return; }
    }
    let p = vec2<f32>(gi) * TS;
    let h = land_h(p);
    let rt = real_top(p);
    let i = y * HM + gid.x;
    hout[i] = h;
    if (rt.x > h + 0.5) {
        let t0 = rt.y * 0.5;
        let v0 = floor(t0);
        chh[i] = enc_h(rt.x);
        ccl[i] = u32((t0 - v0) * 510.0) | (u32(max(v0, 0.0)) << 8u) | (255u << 24u);   // the tree's tint; the colour is graded live in the shader
        fmip[i] = rt.x;
    } else {
        chh[i] = 0u;
        ccl[i] = 0u;
        fmip[i] = h;
    }
}
