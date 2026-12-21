// The network of nedo.rs on the graphics card: one small pass per layer, every point at once.
// A row of numbers per point: `src` holds n_in to a point, `to` gets n_out to a point.
struct P {
    n_in: u32,
    n_out: u32,
    w: u32,   // where the weights start among all the weights (a layer: n_out rows of n_in; a norm: its gains)
    b: u32,   // where what is added starts
    act: u32, // 0 nothing, 1 silu, 2 gelu, 3 tanh
    n: u32,   // points
    add: u32, // 1: `plus` is added to what comes out
    pad: u32,
}
@group(0) @binding(0) var<uniform> p: P;
@group(0) @binding(1) var<storage, read> wts: array<f32>;
@group(0) @binding(2) var<storage, read> src: array<f32>;
@group(0) @binding(3) var<storage, read_write> dst: array<f32>;
@group(0) @binding(4) var<storage, read> plus: array<f32>;
@group(0) @binding(5) var<storage, read> first: array<u32>;
@group(0) @binding(6) var<storage, read> near: array<u32>;
// the same two again, four numbers at a time: a layer is four times as quick so
@group(0) @binding(7) var<storage, read> src4: array<vec4f>;
@group(0) @binding(8) var<storage, read> wts4: array<vec4f>;

fn gelu(x: f32) -> f32 {
    let z = abs(x) * 0.70710678;
    let t = 1.0 / (1.0 + 0.3275911 * z);
    let e = 1.0 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * exp2(-z * z * 1.44269504);
    return 0.5 * x * (1.0 + sign(x) * e);
}

var<workgroup> sh_w: array<array<vec4f, 16>, 16>;
var<workgroup> sh_x: array<array<vec4f, 16>, 16>;

@compute @workgroup_size(16, 16)
fn dense(@builtin(global_invocation_id) id: vec3u, @builtin(local_invocation_id) lid: vec3u) {
    let o = id.x;
    let v = id.y;
    let valid_o = o < p.n_out;
    let valid_v = v < p.n;
    let wg_o = id.x - lid.x;
    let wg_v = id.y - lid.y;
    let n4 = p.n_in >> 2u;
    let o_w = wg_o + lid.y;
    let v_x = wg_v + lid.y;
    let w_row = (p.w + o_w * p.n_in) >> 2u;
    let x_row = v_x * n4;
    let valid_ow = o_w < p.n_out;
    let valid_vx = v_x < p.n;
    var s = 0.0;
    for (var k0 = 0u; k0 < n4; k0 += 16u) {
        let k = k0 + lid.x;
        let k_ok = k < n4;
        var w_val = vec4f(0.0);
        if (valid_ow && k_ok) {
            w_val = wts4[w_row + k];
        }
        var x_val = vec4f(0.0);
        if (valid_vx && k_ok) {
            x_val = src4[x_row + k];
        }
        sh_w[lid.y][lid.x] = w_val;
        sh_x[lid.y][lid.x] = x_val;
        workgroupBarrier();
        let lim = min(16u, n4 - k0);
        for (var kk = 0u; kk < lim; kk += 1u) {
            s += dot(sh_w[lid.x][kk], sh_x[lid.y][kk]);
        }
        workgroupBarrier();
    }
    if (!valid_o || !valid_v) {
        return;
    }
    s += wts[p.b + o];
    if (p.act == 1u) {
        s = s / (1.0 + exp2(-s * 1.44269504));
    } else if (p.act == 2u) {
        s = gelu(s);
    } else if (p.act == 3u) {
        s = tanh(s);
    }
    if (p.add == 1u) {
        s += plus[v * p.n_out + o];
    }
    dst[v * p.n_out + o] = s;
}

// each point's row brought to mean 0 and spread 1, then its gains
@compute @workgroup_size(64)
fn norm(@builtin(global_invocation_id) id: vec3u) {
    let v = id.x;
    if (v >= p.n) {
        return;
    }
    let at = v * p.n_in;
    let inv_n = 1.0 / f32(p.n_in);
    var m = 0.0;
    for (var i = 0u; i < p.n_in; i += 1u) {
        m += src[at + i];
    }
    m *= inv_n;
    var q = 0.0;
    for (var i = 0u; i < p.n_in; i += 1u) {
        let d = src[at + i] - m;
        q += d * d;
    }
    let inv = inverseSqrt(q * inv_n + 1e-5);
    for (var i = 0u; i < p.n_in; i += 1u) {
        dst[at + i] = (src[at + i] - m) * inv * wts[p.w + i] + wts[p.b + i];
    }
}

// the mean of a point and those next to it
@compute @workgroup_size(16, 16)
fn mean(@builtin(global_invocation_id) id: vec3u) {
    let o = id.x;
    let v = id.y;
    if (o >= p.n_in || v >= p.n) {
        return;
    }
    var s = 0.0;
    let a = first[v];
    let b = first[v + 1u];
    for (var k = a; k < b; k += 1u) {
        s += src[near[k] * p.n_in + o];
    }
    let inv_cnt = 1.0 / f32(max(b - a, 1u));
    dst[v * p.n_in + o] = s * inv_cnt;
}

// the mean of all points
@compute @workgroup_size(32)
fn pool(@builtin(global_invocation_id) id: vec3u) {
    let o = id.x;
    if (o >= p.n_in) {
        return;
    }
    var s = 0.0;
    for (var v = 0u; v < p.n; v += 1u) {
        s += src[v * p.n_in + o];
    }
    dst[o] = s * (1.0 / f32(max(p.n, 1u)));
}
