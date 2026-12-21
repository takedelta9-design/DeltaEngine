// The sea as a spectrum of waves (Tessendorf 2001, the method of film and of most open-world games since). Three square patches of
// water, 251, 47 and 9.3 m wide and 256 points each way, repeat over the sea; each holds the waves of its own range of lengths. Every
// frame the phase of every wave is moved on, and an inverse Fourier transform turns the waves into what the surface needs:
//   disp  : how far a point of the surface is moved (sideways too: that is what sharpens the crests), per patch, with mips
//   deriv : slope x, slope z, foam, slope squared (its mean over a pixel, less the mean slope squared, is the glitter the pixel hides)
// Foam appears where the sideways motion folds the surface over itself (the Jacobian of the displacement goes below a threshold) and
// then fades over a few seconds.
//   oinit : the waves at time 0, once (and again when the parameters change)
//   oevolve, offt (16 times), oassemble, omip
const ON: u32 = 256u;
const OG: f32 = 9.81;
const CHOP: f32 = 0.85;
const OLEN: array<f32, 4> = array<f32, 4>(251.0, 47.0, 9.3, 1.9);
const OCUT: array<f32, 5> = array<f32, 5>(1.0e-4, 6.2831853 * 6.0 / 47.0, 6.2831853 * 6.0 / 9.3, 6.2831853 * 6.0 / 1.9, 1.0e4);
fn olen(c: u32) -> f32 { return OLEN[c]; }
// the lengths a patch holds: from its own cut to the cut of the next finer one (rad/m)
fn ocut(c: u32) -> vec2<f32> { return vec2<f32>(OCUT[c], OCUT[c + 1u]); }
struct OU { stage: u32, vertical: u32, dt: f32, pad: f32 }
@group(0) @binding(150) var h0_w: texture_storage_2d_array<rgba32float, write>;
@group(0) @binding(151) var h0_t: texture_2d_array<f32>;
@group(0) @binding(152) var dst1: texture_storage_2d_array<rgba32float, write>;
@group(0) @binding(153) var dst2: texture_storage_2d_array<rgba32float, write>;
@group(0) @binding(154) var<uniform> ou: OU;
@group(0) @binding(155) var src1: texture_2d_array<f32>;
@group(0) @binding(156) var src2: texture_2d_array<f32>;
@group(0) @binding(157) var foam_rw: texture_storage_2d_array<r32float, read_write>;
@group(0) @binding(158) var disp_w: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(159) var der_w: texture_storage_2d_array<rgba16float, write>;

fn wave_k(p: vec2<u32>, c: u32) -> vec2<f32> {
    let n = vec2<f32>(vec2<i32>(p) - vec2<i32>(i32(ON)) * vec2<i32>(p >= vec2<u32>(ON / 2u)));
    return n * (6.2831853 / olen(c));
}
// two numbers with a bell-shaped spread from the place in the spectrum
fn gauss2(p: vec2<u32>, c: u32) -> vec2<f32> {
    let a = hash_u(p.x * 7919u + p.y * 104729u + c * 1299709u + 17u);
    let b = hash_u(a ^ 0x68bc21ebu);
    let u = (f32(a >> 8u) + 0.5) * (1.0 / 16777216.0);
    let v = f32(b >> 8u) * (1.0 / 16777216.0);
    return sqrt(-2.0 * log(u)) * vec2<f32>(cos(6.2831853 * v), sin(6.2831853 * v));
}
// how much wave there is of a length and a heading: JONSWAP (a sea still growing under its wind) over a fetch of 120 km, spread around
// the wind's heading, and a little swell that runs everywhere
fn spectrum(k: vec2<f32>, c: u32) -> f32 {
    let kl = length(k);
    let cut = ocut(c);
    if (kl < cut.x || kl >= cut.y) { return 0.0; }
    let u = 4.5 + 4.5 * clamp(pv(P_WIND), 0.0, 3.0);            // wind speed, m/s
    let fetch = 120000.0;
    let w = sqrt(OG * kl);
    let wp = 22.0 * pow(OG * OG / (u * fetch), 0.3333);
    let al = 0.076 * pow(u * u / (fetch * OG), 0.22);
    let sg = select(0.09, 0.07, w <= wp);
    let r = exp2(-(w - wp) * (w - wp) * (1.44269504 / (2.0 * sg * sg * wp * wp)));
    let w2 = w * w;
    let wpw = wp / w;
    let wpw2 = wpw * wpw;
    let sj = al * OG * OG / (w2 * w2 * w) * exp2((-1.25 * 1.44269504) * (wpw2 * wpw2) + r * 1.72246602);
    let wind = normalize(vec2<f32>(0.8, 0.55));
    let inv_kl = 1.0 / kl;
    let ct = dot(k * inv_kl, wind);
    // long waves run with the wind, short ones every way
    let narrow = mix(6.0, 1.0, smoothstep(0.3, 6.0, kl));
    let ct_p = max(ct, 0.0);
    var ct_n = 0.0;
    if (ct_p > 1.0e-6) { ct_n = pow(ct_p, narrow); }
    let dir = mix(0.3183 * 0.25, ct_n * (0.3183 * (1.0 + 0.5 * narrow)), 0.92);
    // from frequency and heading to the two wave numbers; ripples under 2 cm are left to the roughness
    return sj * dir * (0.5 * OG / w) * inv_kl * exp2(-kl * kl * (0.00004 * 1.44269504));
}
@compute @workgroup_size(8, 8)
fn oinit(@builtin(global_invocation_id) gid: vec3<u32>) {
    let p = gid.xy;
    let c = gid.z;
    let dk = 6.2831853 / olen(c);
    let k = wave_k(p, c);
    let m = (vec2<u32>(ON) - p) & vec2<u32>(ON - 1u);
    var a = vec2<f32>(0.0);
    var b = vec2<f32>(0.0);
    if (p.x != 0u || p.y != 0u) {
        a = gauss2(p, c) * (sqrt(0.5 * spectrum(k, c)) * dk);
        b = gauss2(m, c) * (sqrt(0.5 * spectrum(-k, c)) * dk);
    }
    textureStore(h0_w, vec2<i32>(p), i32(c), vec4<f32>(a, b.x, -b.y));
}
fn pack(p: vec2<f32>, q: vec2<f32>) -> vec2<f32> { return vec2<f32>(p.x - q.y, p.y + q.x); }       // p + i q
@compute @workgroup_size(8, 8)
fn oevolve(@builtin(global_invocation_id) gid: vec3<u32>) {
    let p = gid.xy;
    let c = gid.z;
    let k = wave_k(p, c);
    let kl = max(length(k), 1.0e-5);
    let inv_kl = 1.0 / kl;
    let h0 = textureLoad(h0_t, vec2<i32>(p), i32(c), 0);
    // every wave turns at its own speed; the patch repeats after 200 s
    let w0 = 6.2831853 * (1.0 / 200.0);
    let ph = floor(sqrt(OG * kl) * (200.0 / 6.2831853) + 0.5) * w0 * (g.cam_pos.w % 200.0);
    let e = vec2<f32>(cos(ph), sin(ph));
    let h = vec2<f32>(h0.x * e.x - h0.y * e.y, h0.x * e.y + h0.y * e.x) + vec2<f32>(h0.z * e.x + h0.w * e.y, h0.w * e.x - h0.z * e.y);
    let ih = vec2<f32>(-h.y, h.x);
    let dx = -ih * (k.x * inv_kl);
    let dz = -ih * (k.y * inv_kl);
    let pi = vec2<i32>(p);
    let li = i32(c);
    textureStore(dst1, pi, li, vec4<f32>(pack(h, dx), pack(dz, ih * k.x)));
    textureStore(dst2, pi, li, vec4<f32>(pack(ih * k.y, h * (k.x * k.x * inv_kl)), pack(h * (k.y * k.y * inv_kl), h * (k.x * k.y * inv_kl))));
}
// one stage of the transform, along the rows or the columns
fn cmul2(w: vec2<f32>, v: vec4<f32>) -> vec4<f32> { return vec4<f32>(w.x * v.x - w.y * v.y, w.x * v.y + w.y * v.x, w.x * v.z - w.y * v.w, w.x * v.w + w.y * v.z); }
var<workgroup> fft_s1: array<vec4<f32>, 256>;
var<workgroup> fft_s2: array<vec4<f32>, 256>;
@compute @workgroup_size(128, 1, 1)
fn offt(@builtin(local_invocation_id) lid: vec3<u32>, @builtin(workgroup_id) wid: vec3<u32>) {
    let t = lid.x;
    let line = i32(wid.y);
    let l = i32(wid.z);
    let vert = ou.vertical == 1u;
    let i0 = t;
    let i1 = t + 128u;
    let r0 = i32(reverseBits(i0) >> 24u);
    let r1 = i32(reverseBits(i1) >> 24u);
    let p0 = select(vec2<i32>(r0, line), vec2<i32>(line, r0), vert);
    let p1 = select(vec2<i32>(r1, line), vec2<i32>(line, r1), vert);
    fft_s1[i0] = textureLoad(src1, p0, l, 0);
    fft_s1[i1] = textureLoad(src1, p1, l, 0);
    fft_s2[i0] = textureLoad(src2, p0, l, 0);
    fft_s2[i1] = textureLoad(src2, p1, l, 0);
    workgroupBarrier();
    for (var s = 0u; s < 7u; s++) {
        let hf = 1u << s;
        let mask = hf - 1u;
        let jj = t & mask;
        let ia = ((t & ~mask) << 1u) | jj;
        let ib = ia + hf;
        var w: vec2<f32>;
        if (s == 0u) {
            w = vec2<f32>(1.0, 0.0);
        } else if (s == 1u) {
            w = select(vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), jj == 1u);
        } else {
            let an = (6.2831853 * (1.0 / 256.0)) * f32(jj << (7u - s));
            w = vec2<f32>(cos(an), sin(an));
        }
        let a1 = fft_s1[ia];
        let t1 = cmul2(w, fft_s1[ib]);
        fft_s1[ia] = a1 + t1;
        fft_s1[ib] = a1 - t1;
        let a2 = fft_s2[ia];
        let t2 = cmul2(w, fft_s2[ib]);
        fft_s2[ia] = a2 + t2;
        fft_s2[ib] = a2 - t2;
        workgroupBarrier();
    }
    // Stage 7 pairs (t, t + 128) directly: write straight to global memory with no final barrier/LDS store
    let an7 = (6.2831853 * (1.0 / 256.0)) * f32(t);
    let w7 = vec2<f32>(cos(an7), sin(an7));
    let a1 = fft_s1[i0];
    let t1 = cmul2(w7, fft_s1[i1]);
    let a2 = fft_s2[i0];
    let t2 = cmul2(w7, fft_s2[i1]);
    let d0 = select(vec2<i32>(i32(i0), line), vec2<i32>(line, i32(i0)), vert);
    let d1 = select(vec2<i32>(i32(i1), line), vec2<i32>(line, i32(i1)), vert);
    textureStore(dst1, d0, l, a1 + t1);
    textureStore(dst1, d1, l, a1 - t1);
    textureStore(dst2, d0, l, a2 + t2);
    textureStore(dst2, d1, l, a2 - t2);
}
@compute @workgroup_size(8, 8)
fn oassemble(@builtin(global_invocation_id) gid: vec3<u32>) {
    let p = vec2<i32>(gid.xy);
    let l = i32(gid.z);
    let a = textureLoad(src1, p, l, 0);        // height, dx, dz, dh/dx
    let b = textureLoad(src2, p, l, 0);        // dh/dz, d dx/dx, d dz/dz, d dx/dz
    let jxx = 1.0 + CHOP * b.y;
    let jzz = 1.0 + CHOP * b.z;
    let jxz = CHOP * b.w;
    let jac = jxx * jzz - jxz * jxz;
    let s = vec2<f32>(a.w * jzz - b.x * jxz, b.x * jxx - a.w * jxz) * (1.0 / max(jac, 0.25));
    // where the surface folds, foam is made; it fades in a few seconds (layer 3 is fine ripples only: no foam or displacement read)
    var foam = 0.0;
    if (l < 3) {
        let old = textureLoad(foam_rw, p, l).r;
        let made = clamp((select(0.50, 0.66, l > 0) - jac) * 3.0, 0.0, 1.0);
        foam = max(old * exp2(-ou.dt * select(0.35 * 1.44269504, 0.9 * 1.44269504, l > 0)), made);
        textureStore(foam_rw, p, l, vec4<f32>(foam, 0.0, 0.0, 0.0));
        textureStore(disp_w, p, l, vec4<f32>(CHOP * a.y, a.x, CHOP * a.z, 0.0));
    }
    textureStore(der_w, p, l, vec4<f32>(s, foam, dot(s, s)));
}
@compute @workgroup_size(8, 8)
fn omip(@builtin(global_invocation_id) gid: vec3<u32>) {
    let n = textureDimensions(disp_w).xy;
    if (gid.x >= n.x || gid.y >= n.y) { return; }
    let p = vec2<i32>(gid.xy);
    let l = i32(gid.z);
    let q = p * 2;
    let o = vec2<i32>(1, 0);
    if (l < 3) {
        textureStore(disp_w, p, l, (textureLoad(src1, q, l, 0) + textureLoad(src1, q + o, l, 0) + textureLoad(src1, q + o.yx, l, 0) + textureLoad(src1, q + o.xx, l, 0)) * 0.25);
    }
    textureStore(der_w, p, l, (textureLoad(src2, q, l, 0) + textureLoad(src2, q + o, l, 0) + textureLoad(src2, q + o.yx, l, 0) + textureLoad(src2, q + o.xx, l, 0)) * 0.25);
}
