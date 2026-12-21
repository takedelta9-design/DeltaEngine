// Rebuilding the picture over time. The scene is drawn at a fraction of the display size, shifted by a different part of a pixel every
// frame (g.jit). Here every pixel of the display takes what the frames before it have gathered at the place it shows (found again through
// the depth and the camera of the frame before), and adds the new frame to it where one of its samples fell close by. What has changed
// since (a leaf in the wind, something that came out from behind a trunk) no longer lies inside the colours around it in the new frame,
// and is pulled back to them.
@group(0) @binding(110) var t_cur: texture_2d<f32>;                  // this frame, at the drawn size
@group(0) @binding(111) var t_hist: texture_2d<f32>;                 // what has been gathered, at the display size
@group(0) @binding(112) var t_dep: texture_depth_multisampled_2d;
@group(0) @binding(113) var t_smp: sampler;
@group(0) @binding(114) var t_trail: texture_2d<f32>;               // how far people moved by themselves and with the camera (trail.wgsl)

struct TaaV { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex
fn vs_taa(@builtin(vertex_index) vi: u32) -> TaaV {
    var o: TaaV;
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}
// bright spots must not outweigh everything around them while colours are mixed
fn squash(c: vec3<f32>) -> vec3<f32> { let cc = min(select(vec3<f32>(0.0), c, c > vec3<f32>(0.0)), vec3<f32>(65504.0)); return cc * (1.0 / (1.0 + max(cc.r, max(cc.g, cc.b)))); }
fn unsquash(c: vec3<f32>) -> vec3<f32> { return c * (1.0 / max(1.0 - max(c.r, max(c.g, c.b)), 1.0e-4)); }
fn to_ycc(c: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.25 * c.r + 0.5 * c.g + 0.25 * c.b, 0.5 * c.r - 0.5 * c.b, -0.25 * c.r + 0.5 * c.g - 0.25 * c.b); }
fn from_ycc(c: vec3<f32>) -> vec3<f32> { return vec3<f32>(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z); }
// Catmull-Rom through the gathered picture in nine bilinear taps (the corners weigh almost nothing and are left out: five)
fn hist_at(uv: vec2<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(t_hist));
    let inv_size = 1.0 / size;
    let p = uv * size;
    let c = floor(p - 0.5) + 0.5;
    let f = p - c;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let t0 = (c - 1.0) * inv_size;
    let t3 = (c + 2.0) * inv_size;
    let t12 = (c + w2 / w12) * inv_size;
    // the curve dips below what it passes through beside anything bright (a dark rim round every glint of the sun on water):
    // the answer is held between the darkest and the brightest of what was read
    let c0 = squash(textureSampleLevel(t_hist, t_smp, vec2<f32>(t12.x, t0.y), 0.0).rgb);
    let c1 = squash(textureSampleLevel(t_hist, t_smp, vec2<f32>(t0.x, t12.y), 0.0).rgb);
    let c2 = squash(textureSampleLevel(t_hist, t_smp, vec2<f32>(t12.x, t12.y), 0.0).rgb);
    let c3 = squash(textureSampleLevel(t_hist, t_smp, vec2<f32>(t3.x, t12.y), 0.0).rgb);
    let c4 = squash(textureSampleLevel(t_hist, t_smp, vec2<f32>(t12.x, t3.y), 0.0).rgb);
    let wa = w12.x * w0.y; let wb = w0.x * w12.y; let wc = w12.x * w12.y; let wd = w3.x * w12.y; let we = w12.x * w3.y;
    let r = (c0 * wa + c1 * wb + c2 * wc + c3 * wd + c4 * we) * (1.0 / (wa + wb + wc + wd + we));
    return clamp(r, min(min(min(c0, c1), min(c2, c3)), c4), max(max(max(c0, c1), max(c2, c3)), c4));
}
@fragment
fn fs_taa(in: TaaV) -> @location(0) vec4<f32> {
    let isz = vec2<i32>(textureDimensions(t_cur));
    let fsz = vec2<f32>(isz);
    let hsz = vec2<f32>(textureDimensions(t_hist));
    // where this display pixel lies in the drawn frame: the frame was shifted by the jitter
    let juv = vec2<f32>(g.jit.x, -g.jit.y) * 0.5;
    let pin = (in.uv + juv) * fsz;
    let k = vec2<i32>(floor(pin));
    // the 3 x 3 drawn pixels around it: their colours weighted by how near each sample fell, their spread, and the nearest depth
    var sum = vec3<f32>(0.0);
    var wsum = 0.0;
    let inv_scale = hsz.y / fsz.y;                                  // display size over drawn size
    let isz_max = isz - 1;
    let kw = (-1.8 * 1.44269504) * inv_scale * inv_scale;
    let df = vec2<f32>(k) + 0.5 - pin;
    let df2 = df * df;
    let cw = exp2(kw);
    let ax = exp2(kw * df2.x);
    let ay = exp2(kw * df2.y);
    let bx = exp2((2.0 * kw) * df.x);
    let by = exp2((2.0 * kw) * df.y);
    let wx = array<f32, 3>(ax * cw / bx, ax, ax * cw * bx);
    let wy = array<f32, 3>(ay * cw / by, ay, ay * cw * by);
    if (g.jit.w > 0.5) {
        for (var y = -1; y <= 1; y++) {
            let wyi = wy[y + 1];
            let qy = clamp(k.y + y, 0, isz_max.y);
            for (var x = -1; x <= 1; x++) {
                let w = wx[x + 1] * wyi;
                let qx = clamp(k.x + x, 0, isz_max.x);
                sum += squash(textureLoad(t_cur, vec2<i32>(qx, qy), 0).rgb) * w;
                wsum += w;
            }
        }
        return vec4<f32>(unsquash(sum * (1.0 / wsum)), 1.0);
    }
    let km = -1.2 * 1.44269504;
    let cm = exp2(km);
    let amx = exp2(km * df2.x);
    let amy = exp2(km * df2.y);
    let bmx = exp2((2.0 * km) * df.x);
    let bmy = exp2((2.0 * km) * df.y);
    let wmx = array<f32, 3>(amx * cm / bmx, amx, amx * cm * bmx);
    let wmy = array<f32, 3>(amy * cm / bmy, amy, amy * cm * bmy);
    var m1 = vec3<f32>(0.0);
    var m2 = vec3<f32>(0.0);
    var zmax = 0.0;
    var zq = k;
    var wbest = 0.0;
    var msum = 0.0;
    for (var y = -1; y <= 1; y++) {
        let wyi = wy[y + 1];
        let wmyi = wmy[y + 1];
        let qy = clamp(k.y + y, 0, isz_max.y);
        for (var x = -1; x <= 1; x++) {
            let q = vec2<i32>(clamp(k.x + x, 0, isz_max.x), qy);
            let raw = textureLoad(t_cur, q, 0).rgb;
            if (!(all(raw > vec3<f32>(-0.01)) && all(raw < vec3<f32>(3.0e4)))) { continue; }
            let c = squash(max(raw, vec3<f32>(0.0)));
            let w = wx[x + 1] * wyi;
            sum += c * w;
            wsum += w;
            wbest = max(wbest, w);
            // the spread is weighed by nearness too: taken from whole drawn pixels it changes in steps, and whatever is held to it
            // (moving water, leaves in the wind) shows those steps as blocks
            let wm = wmx[x + 1] * wmyi;
            let yc = to_ycc(c);
            m1 += yc * wm;
            m2 += yc * yc * wm;
            msum += wm;
            let dz = textureLoad(t_dep, q, 0);
            if (dz > zmax) { zmax = dz; zq = q; }
        }
    }
    let cur = sum * (1.0 / max(wsum, 1.0e-6));
    if (g.jit.w > 0.5) { return vec4<f32>(unsquash(cur), 1.0); }
    // the place this pixel shows, and where the frame before saw it
    let n = vec2<f32>(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0);
    let ray = g.cam_fwd.xyz + g.cam_right.xyz * (n.x * g.cam_right.w) + g.cam_up.xyz * (n.y * g.cam_up.w);
    var pc: vec4<f32>;
    if (zmax > 0.0) { pc = g.prev_rel * vec4<f32>(rel_at(ray, zmax), 1.0); } else { pc = g.prev_rel * vec4<f32>(ray, 0.0); }
    let pn = pc.xy / max(pc.w, 1.0e-6);
    var puv = vec2<f32>(pn.x * 0.5 + 0.5, 0.5 - pn.y * 0.5);
    let went = textureLoad(t_trail, clamp(zq, vec2<i32>(0), isz_max), 0);
    if (went.a > 0.5) { puv = in.uv + went.xy; }
    if ((went.a <= 0.5 && pc.w <= 0.0) || any(puv < vec2<f32>(0.0)) || any(puv > vec2<f32>(1.0))) { return vec4<f32>(unsquash(cur), 1.0); }
    var hist = to_ycc(hist_at(puv));
    // what was gathered is held inside the spread of the colours around the place now
    let inv_msum = 1.0 / max(msum, 1.0e-6);
    let mean = m1 * inv_msum;
    let dev = sqrt(max(m2 * inv_msum - mean * mean, vec3<f32>(0.0)));
    let moved = length((puv - in.uv) * hsz);
    let box = dev * mix(1.6, 1.0, clamp(moved * 0.25, 0.0, 1.0)) + vec3<f32>(0.004, 0.002, 0.002);
    let off = hist - mean;
    let over = max(abs(off) * (1.0 / box), vec3<f32>(1.0));
    hist = mean + off * (1.0 / max(over.x, max(over.y, over.z)));
    // the new frame counts for more where a sample fell right on this pixel
    // ... and for more where the picture moves fast: what was gathered there is a smear of thin things passing each other
    let a = mix(clamp(0.03 + 0.13 * wbest, 0.0, 1.0), 0.20 + 0.25 * wbest, smoothstep(1.5, 14.0, moved));
    let o = mix(from_ycc(hist), cur, a);
    return vec4<f32>(unsquash(max(o, vec3<f32>(0.0))), 1.0);
}
