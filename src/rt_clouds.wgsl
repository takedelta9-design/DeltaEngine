// Precomputes seamless 3D tileable Perlin-Worley cumulus shape noise (64^3) and high-frequency Worley erosion detail noise (32^3)
// once on the GPU for real-time 3D volumetric cloud raymarching & realistic deep volumetric cloud shadows.

@group(0) @binding(0) var shape_out: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(1) var detail_out: texture_storage_3d<rgba8unorm, write>;

fn h3(p: vec3<i32>, period: i32) -> vec3<f32> {
    let q = select(((p % period) + period) % period, p & vec3<i32>(period - 1), (period & (period - 1)) == 0);
    var n = bitcast<u32>(q.x) * 374761393u + bitcast<u32>(q.y) * 668265263u + bitcast<u32>(q.z) * 2147483647u;
    n = (n ^ (n >> 13u)) * 1274126177u;
    let a = n ^ (n >> 16u);
    let b0 = (a ^ (a >> 15u)) * 747796405u + 2891336453u;
    let b = b0 ^ (b0 >> 16u);
    let c = (b * 277803737u) ^ (b >> 15u);
    return vec3<f32>(f32(a >> 16u), f32(b >> 16u), f32(c >> 16u)) * (1.0 / 65535.0);
}

fn worley3(uvw: vec3<f32>, freq: f32) -> f32 {
    let period = i32(freq);
    let p = uvw * freq;
    let cell = vec3<i32>(floor(p));
    let frac = fract(p);
    var dmin = 10.0;
    for (var z = -1; z <= 1; z++) {
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let off = vec3<i32>(x, y, z);
                let pt = vec3<f32>(off) + h3(cell + off, period) - frac;
                dmin = min(dmin, dot(pt, pt));
            }
        }
    }
    return 1.0 - clamp(sqrt(dmin), 0.0, 1.0);
}

fn grad3(p: vec3<i32>, period: i32) -> vec3<f32> {
    let r = h3(p, period) * 2.0 - 1.0;
    return normalize(r + vec3<f32>(1e-4, 0.0, 0.0));
}

fn perlin3(uvw: vec3<f32>, freq: f32) -> f32 {
    let period = i32(freq);
    let p = uvw * freq;
    let i = vec3<i32>(floor(p));
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);

    let n000 = dot(grad3(i + vec3<i32>(0, 0, 0), period), f - vec3<f32>(0.0, 0.0, 0.0));
    let n100 = dot(grad3(i + vec3<i32>(1, 0, 0), period), f - vec3<f32>(1.0, 0.0, 0.0));
    let n010 = dot(grad3(i + vec3<i32>(0, 1, 0), period), f - vec3<f32>(0.0, 1.0, 0.0));
    let n110 = dot(grad3(i + vec3<i32>(1, 1, 0), period), f - vec3<f32>(1.0, 1.0, 0.0));
    let n001 = dot(grad3(i + vec3<i32>(0, 0, 1), period), f - vec3<f32>(0.0, 0.0, 1.0));
    let n101 = dot(grad3(i + vec3<i32>(1, 0, 1), period), f - vec3<f32>(1.0, 0.0, 1.0));
    let n011 = dot(grad3(i + vec3<i32>(0, 1, 1), period), f - vec3<f32>(0.0, 1.0, 1.0));
    let n111 = dot(grad3(i + vec3<i32>(1, 1, 1), period), f - vec3<f32>(1.0, 1.0, 1.0));

    let x00 = mix(n000, n100, u.x);
    let x10 = mix(n010, n110, u.x);
    let x01 = mix(n001, n101, u.x);
    let x11 = mix(n011, n111, u.x);
    return mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z) * 0.5 + 0.5;
}

fn remap(v: f32, lo: f32, hi: f32, nlo: f32, nhi: f32) -> f32 {
    return nlo + (clamp((v - lo) / max(hi - lo, 1e-5), 0.0, 1.0)) * (nhi - nlo);
}

@compute @workgroup_size(4, 4, 4)
fn gen_shape(@builtin(global_invocation_id) gid: vec3<u32>) {
    let dim = vec3<f32>(textureDimensions(shape_out));
    if (any(gid >= vec3<u32>(dim))) { return; }
    let uvw = (vec3<f32>(gid) + 0.5) / dim;
    let pfbm = perlin3(uvw, 4.0) * 0.55 + perlin3(uvw, 8.0) * 0.30 + perlin3(uvw, 16.0) * 0.15;
    let w0 = worley3(uvw, 4.0);
    let w1 = worley3(uvw, 8.0);
    let w2 = worley3(uvw, 16.0);
    let pw = remap(pfbm, 1.0 - w0, 1.0, 0.0, 1.0);
    textureStore(shape_out, vec3<i32>(gid), vec4<f32>(clamp(pw, 0.0, 1.0), w0, w1, w2));
}

@compute @workgroup_size(4, 4, 4)
fn gen_detail(@builtin(global_invocation_id) gid: vec3<u32>) {
    let dim = vec3<f32>(textureDimensions(detail_out));
    if (any(gid >= vec3<u32>(dim))) { return; }
    let uvw = (vec3<f32>(gid) + 0.5) / dim;
    let w0 = worley3(uvw, 4.0);
    let w1 = worley3(uvw, 8.0);
    let w2 = worley3(uvw, 16.0);
    textureStore(detail_out, vec3<i32>(gid), vec4<f32>(w0, w1, w2, 1.0));
}
