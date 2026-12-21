// Custom GPU SDF UI renderer:
// 1) 2-pass 1/4-res Kawase frosted-glass backdrop blur (vs_full / fs_blur_down / fs_blur_up)
// 2) Single instanced 2D SDF pass (vs_ui / fs_ui): rounded rects, per-corner radii, vertical gradients,
//    frosted glass sampling, analytical drop shadows, crisp borders, radial arcs, and R8Unorm font atlas glyphs.

struct BlurU {
    texel: vec2<f32>,
    radius: f32,
    srgb_out: f32, // 1.0 on first pass (linear -> sRGB), 0.0 on second pass
}
@group(0) @binding(0) var blur_src: texture_2d<f32>;
@group(0) @binding(1) var blur_smp: sampler;
@group(0) @binding(2) var<uniform> blur_u: BlurU;

struct FullOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FullOut {
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    var o: FullOut;
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}

fn lin_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let x = max(c, vec3<f32>(0.0));
    return select(1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3<f32>(0.0031308));
}

@fragment
fn fs_blur(in: FullOut) -> @location(0) vec4<f32> {
    let o = blur_u.texel * blur_u.radius;
    var c = textureSampleLevel(blur_src, blur_smp, in.uv, 0.0).rgb * 0.20;
    c += textureSampleLevel(blur_src, blur_smp, in.uv + vec2<f32>( o.x,  o.y), 0.0).rgb * 0.125;
    c += textureSampleLevel(blur_src, blur_smp, in.uv + vec2<f32>(-o.x,  o.y), 0.0).rgb * 0.125;
    c += textureSampleLevel(blur_src, blur_smp, in.uv + vec2<f32>( o.x, -o.y), 0.0).rgb * 0.125;
    c += textureSampleLevel(blur_src, blur_smp, in.uv + vec2<f32>(-o.x, -o.y), 0.0).rgb * 0.125;
    c += textureSampleLevel(blur_src, blur_smp, in.uv + vec2<f32>( o.x * 2.0, 0.0), 0.0).rgb * 0.075;
    c += textureSampleLevel(blur_src, blur_smp, in.uv + vec2<f32>(-o.x * 2.0, 0.0), 0.0).rgb * 0.075;
    c += textureSampleLevel(blur_src, blur_smp, in.uv + vec2<f32>(0.0,  o.y * 2.0), 0.0).rgb * 0.075;
    c += textureSampleLevel(blur_src, blur_smp, in.uv + vec2<f32>(0.0, -o.y * 2.0), 0.0).rgb * 0.075;
    if (blur_u.srgb_out > 0.5) {
        c = lin_to_srgb(c);
    }
    return vec4<f32>(c, 1.0);
}

// ---------------------------------------------------------------- Instanced SDF UI pass
struct UiGlobals {
    screen: vec2<f32>,     // viewport width, height in logical pixels
    inv_screen: vec2<f32>, // 1 / width, 1 / height
    crop: vec4<f32>,       // matches present.wgsl crop so backdrop blur aligns pixel-exact with the world image
}

struct UiQuad {
    rect: vec4<f32>,       // x, y, w, h
    clip: vec4<f32>,       // x0, y0, x1, y1
    radii: vec4<f32>,      // tl, tr, br, bl
    col0: vec4<f32>,       // top color (rgba, sRGB space)
    col1: vec4<f32>,       // bottom color (rgba, sRGB space)
    border_col: vec4<f32>, // border color (rgba, sRGB space)
    uv: vec4<f32>,         // glyph (u0, v0, u1, v1) or arc (start_rad, sweep_rad, thickness, 0)
    params: vec4<f32>,     // border_w, shadow_blur, glass_amount, kind (0=box, 1=glyph, 2=arc)
}

@group(0) @binding(0) var<uniform> ug: UiGlobals;
@group(0) @binding(1) var<storage, read> quads: array<UiQuad>;
@group(0) @binding(2) var atlas: texture_2d<f32>;
@group(0) @binding(3) var backdrop: texture_2d<f32>;
@group(0) @binding(4) var ui_smp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) px: vec2<f32>,
    @location(1) @interpolate(flat) idx: u32,
}

const UI_CORNERS: array<vec2<f32>, 6> = array<vec2<f32>, 6>(
    vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
    vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
);

@vertex
fn vs_ui(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    let q = quads[ii];
    let pad = select(0.0, q.params.y * 2.2 + 2.0, q.params.w < 0.5 && q.params.y > 0.0);
    let corner = UI_CORNERS[vi];
    let x0 = q.rect.x - pad;
    let y0 = q.rect.y - pad;
    let w = q.rect.z + pad * 2.0;
    let h = q.rect.w + pad * 2.0;
    let px = vec2<f32>(x0 + corner.x * w, y0 + corner.y * h);
    let ndc = vec2<f32>(px.x * ug.inv_screen.x * 2.0 - 1.0, 1.0 - px.y * ug.inv_screen.y * 2.0);
    var o: VOut;
    o.pos = vec4<f32>(ndc, 0.0, 1.0);
    o.px = px;
    o.idx = ii;
    return o;
}

fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: vec4<f32>) -> f32 {
    // r = (tl, tr, br, bl)
    let rx = select(vec2<f32>(r.x, r.w), vec2<f32>(r.y, r.z), p.x > 0.0);
    let rad = select(rx.x, rx.y, p.y > 0.0);
    let q = abs(p) - b + vec2<f32>(rad);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - rad;
}

@fragment
fn fs_ui(in: VOut) -> @location(0) vec4<f32> {
    let q = quads[in.idx];
    // Per-instance scissor clip
    if (in.px.x < q.clip.x || in.px.y < q.clip.y || in.px.x > q.clip.z || in.px.y > q.clip.w) {
        discard;
    }

    let kind = i32(q.params.w + 0.5);
    let local = (in.px - q.rect.xy) / max(q.rect.zw, vec2<f32>(1e-4));

    // ---- Kind 1: Glyph text from R8Unorm atlas
    if (kind == 1) {
        let uv = mix(q.uv.xy, q.uv.zw, local);
        let cov = textureSampleLevel(atlas, ui_smp, uv, 0.0).r;
        if (cov <= 0.001) { discard; }
        let a = pow(cov, 0.92) * q.col0.a;
        if (a <= 0.002) { discard; }
        return vec4<f32>(q.col0.rgb * a, a);
    }

    let half_sz = q.rect.zw * 0.5;
    let center = q.rect.xy + half_sz;
    let p = in.px - center;

    // ---- Kind 2: Radial arc / circular gauge
    if (kind == 2) {
        let outer_r = min(half_sz.x, half_sz.y);
        let thick = max(q.uv.z, 1.5);
        let mid_r = outer_r - thick * 0.5;
        let d_ring = abs(length(p) - mid_r) - thick * 0.5;
        let ang = atan2(p.y, p.x);
        var rel = ang - q.uv.x;
        rel = rel - floor(rel * (1.0 / 6.2831853)) * 6.2831853;
        let sweep = clamp(q.uv.y, 0.0, 6.2831853);
        var cov = 1.0 - smoothstep(-0.6, 0.6, d_ring);
        if (sweep < 6.28) {
            let inside_ang = step(rel, sweep);
            // Round caps at start and end of arc
            let cap_a = vec2<f32>(cos(q.uv.x), sin(q.uv.x)) * mid_r;
            let cap_b = vec2<f32>(cos(q.uv.x + sweep), sin(q.uv.x + sweep)) * mid_r;
            let d_cap = min(length(p - cap_a), length(p - cap_b)) - thick * 0.5;
            let cap_cov = 1.0 - smoothstep(-0.6, 0.6, d_cap);
            cov = max(cov * inside_ang, cap_cov);
        }
        let col = mix(q.col0, q.col1, clamp(rel / max(sweep, 0.01), 0.0, 1.0));
        let a = cov * col.a;
        if (a <= 0.002) { discard; }
        return vec4<f32>(col.rgb * a, a);
    }

    // ---- Kind 0: Rounded box + drop shadow + frosted glass + border
    let max_r = min(half_sz.x, half_sz.y);
    let r = min(q.radii, vec4<f32>(max_r));
    let d = sd_rounded_box(p, half_sz, r);
    let fill_cov = 1.0 - smoothstep(-0.65, 0.65, d);

    // Soft analytical drop shadow outside the box
    var out_rgb = vec3<f32>(0.0);
    var out_a = 0.0;
    let sblur = q.params.y;
    if (sblur > 0.5 && fill_cov < 0.999) {
        let sp = p - vec2<f32>(0.0, sblur * 0.24);
        let sd_pos = max(sd_rounded_box(sp, half_sz, r), 0.0);
        let sa = exp2(-sd_pos * sd_pos * (1.44269504 / (sblur * sblur * 0.55))) * 0.36 * (1.0 - fill_cov);
        out_a = sa;
    }

    if (fill_cov > 0.001) {
        let grad = mix(q.col0, q.col1, clamp(local.y, 0.0, 1.0));
        var rgb = grad.rgb;
        var a = grad.a;

        // Frosted glass backdrop sampling with subtle vibrancy & top inner specular bevel
        let glass = q.params.z;
        if (glass > 0.001) {
            let screen_uv = (in.px * ug.inv_screen - 0.5) * ug.crop.xy + 0.5;
            var bg = textureSampleLevel(backdrop, ui_smp, clamp(screen_uv, vec2<f32>(0.002), vec2<f32>(0.998)), 0.0).rgb;
            let lum = dot(bg, vec3<f32>(0.299, 0.587, 0.114));
            bg = mix(vec3<f32>(lum), bg, 1.22); // subtle Apple/modern glass vibrancy
            // Composite tint over blurred backdrop
            let tint_a = clamp(grad.a, 0.0, 1.0);
            rgb = mix(bg, grad.rgb, tint_a);
            // Crisp 1.5 px top specular catchlight inside glass cards
            let top_rim = (1.0 - smoothstep(0.0, 2.2, in.px.y - q.rect.y)) * smoothstep(-3.0, -0.5, d) * 0.12;
            rgb += vec3<f32>(top_rim);
            a = clamp(glass, 0.0, 1.0);
        }

        // Crisp anti-aliased inner border
        let bw = q.params.x;
        if (bw > 0.05 && q.border_col.a > 0.001) {
            let b_cov = smoothstep(-bw - 0.65, -bw + 0.65, d) * q.border_col.a;
            rgb = mix(rgb, q.border_col.rgb, b_cov);
            a = max(a, b_cov);
        }

        let fa = fill_cov * a;
        // Blend box fill over shadow (premultiplied)
        out_rgb = rgb * fa + out_rgb * (1.0 - fa);
        out_a = fa + out_a * (1.0 - fa);
    }

    if (out_a <= 0.002) {
        discard;
    }
    return vec4<f32>(out_rgb, out_a);
}
