// After the studio is drawn: light under the skin spreads sideways (two passes), corners get darker, and the picture is developed.
struct P { dir: vec2<f32>, scale: f32, seed: f32 }   // scale: pixels that one metre at one metre covers
@group(0) @binding(0) var shine: texture_2d<f32>;
@group(0) @binding(1) var glow: texture_2d<f32>;
@group(0) @binding(2) var alb: texture_2d<f32>;
@group(0) @binding(3) var<uniform> p: P;

@vertex
fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0, 0.0, 1.0);
}
fn at(q: vec2<f32>) -> vec2<i32> { return clamp(vec2<i32>(q), vec2<i32>(0), vec2<i32>(textureDimensions(shine)) - 1); }
fn ign(q: vec2<f32>) -> f32 { return fract(52.9829189 * fract(dot(q, vec2<f32>(0.06711056, 0.00583715)))); }

const SSS_WIDE: array<f32, 6> = array<f32, 6>(0.000080, 0.000220, 0.000432, 0.000753, 0.001411, 0.002722);
const SSS_PART: array<vec3<f32>, 6> = array<vec3<f32>, 6>(
    vec3<f32>(0.233, 0.455, 0.649),
    vec3<f32>(0.100, 0.336, 0.344),
    vec3<f32>(0.118, 0.198, 0.0),
    vec3<f32>(0.113, 0.007, 0.007),
    vec3<f32>(0.358, 0.004, 0.0),
    vec3<f32>(0.078, 0.0, 0.0),
);

@fragment
fn fs_spread(@builtin(position) c: vec4<f32>) -> @location(0) vec4<f32> {
    let px0 = at(c.xy);
    let g = textureLoad(glow, px0, 0);
    if (g.a < 0.02) { return g; }
    // a pixel may be only partly skin (a: how much). The first pass makes the light whole again, so hair and edges leave no dull rim
    let first = p.dir.x > 0.5;
    let own = vec4<f32>(select(g.rgb, g.rgb / g.a, first), g.a);
    let z = textureLoad(alb, px0, 0).a;
    if (z <= 0.001) { return own; }
    // the spread per colour: a narrow core and a wide tail, in metres (d'Eon and Luebke 2007)
    let px = p.scale / z;                                 // pixels per metre
    let reach = 0.0095 * px;
    if (reach < 0.6) { return own; }
    let inv_px = 1.0 / px;
    let half_px = 0.5 * inv_px;
    var pw = array<vec3<f32>, 6>();
    var neg_l2e_2s2 = array<f32, 6>();
    for (var k = 0; k < 6; k++) {
        let s = max(SSS_WIDE[k] * 1.3, half_px);
        let is = 1.0 / s;
        pw[k] = SSS_PART[k] * is;
        neg_l2e_2s2[k] = (-0.5 * 1.44269504) * is * is;
    }
    var sum = vec3<f32>(0.0);
    var wt = vec3<f32>(0.0);
    let jit = ign(c.xy + p.seed) - 0.5;
    for (var i = -10; i <= 10; i++) {
        let f = (f32(i) + select(jit, 0.0, i == 0)) * 0.1;
        let o = sign(f) * f * f * reach;                  // denser in the middle
        let q = at(c.xy + p.dir * o);
        let t = textureLoad(glow, q, 0);
        if (t.a < 0.02) { continue; }
        let dz = textureLoad(alb, q, 0).a - z;
        let om = o * inv_px;
        let r2 = om * om + dz * dz;                       // the true distance on the skin, depth included
        var w = vec3<f32>(0.0);
        for (var k = 0; k < 6; k++) {
            w += pw[k] * exp2(r2 * neg_l2e_2s2[k]);
        }
        w *= max(abs(f), 0.03);
        sum += select(t.rgb * t.a, t.rgb, first) * w;
        wt += w * t.a;
    }
    return vec4<f32>(sum / max(wt, vec3<f32>(1.0e-6)), g.a);
}

fn film(x0: vec3<f32>) -> vec3<f32> {
    let x = max(x0, vec3<f32>(0.0));
    // a soft shoulder that keeps hues: each channel is bent together with the brightest one
    let a = x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14);
    let m = max(max(x.r, x.g), max(x.b, 1e-4));
    let b = x * ((2.51 * m + 0.03) / (m * (2.43 * m + 0.59) + 0.14));
    return clamp(mix(a, b, 0.45), vec3<f32>(0.0), vec3<f32>(1.0));
}
fn disc(z: f32) -> f32 { return min(p.dir.y * p.scale * abs(1.0 / max(p.dir.x, 1.0e-4) - 1.0 / max(z, 1.0e-4)), 13.0); }
@fragment
fn fs_develop(@builtin(position) c: vec4<f32>) -> @location(0) vec4<f32> {
    let px0 = at(c.xy);
    let s = textureLoad(shine, px0, 0);
    let g = textureLoad(glow, px0, 0);
    let a = textureLoad(alb, px0, 0);
    let GA_C = -0.73736670;
    let GA_S = 0.67549268;
    // how much of the surroundings is hidden by things close by
    var occ = 0.0;
    let z = a.a;
    if (z > 0.001 && z < 20.0) {
        let rad_px = min(0.055 * p.scale / z, 160.0);
        if (rad_px >= 1.5) {
            let turn = ign(c.xy) * 6.2832;
            var dir = vec2<f32>(cos(turn), sin(turn));
            for (var i = 0; i < 14; i++) {
                let r = sqrt((f32(i) + 0.5) * (1.0 / 14.0));
                let o = dir * (r * rad_px);
                dir = vec2<f32>(dir.x * GA_C - dir.y * GA_S, dir.x * GA_S + dir.y * GA_C);
                let d1 = z - textureLoad(alb, at(c.xy + o), 0).a;
                let d2 = z - textureLoad(alb, at(c.xy - o), 0).a;
                let rr = r * 0.055 + 0.002;
                // a pair of opposite points that both stand nearer than the line between them makes a hollow
                occ += clamp(((d1 + d2) * 0.5) / rr, 0.0, 1.0) * smoothstep(0.25, 0.08, max(abs(d1), abs(d2)));
            }
            occ = clamp(occ * (1.7 / 14.0), 0.0, 0.85);
        }
    }
    let ao = 1.0 - occ;
    // light that bounces inside a hollow of skin comes back red
    let warm = pow(vec3<f32>(ao), vec3<f32>(0.75, 1.1, 1.25));
    var x = s.rgb * mix(1.0, ao, 0.8) + g.rgb * a.rgb * select(vec3<f32>(ao), warm, g.a > 0.5);
    // Subpixel strand coverage is stored in the resolved shine alpha.
    // Filter just the hair, with a depth gate at the silhouette.
    if (s.a < 0.99) {
        var sum = x * (2.4 + (1.0 - s.a));
        var weight = 2.4 + (1.0 - s.a);
        for (var j = -1; j <= 1; j++) {
            for (var i = -1; i <= 1; i++) {
                if (i == 0 && j == 0) { continue; }
                let q = at(c.xy + vec2<f32>(f32(i), f32(j)));
                let other = textureLoad(shine, q, 0);
                let base = textureLoad(alb, q, 0);
                let inv_d = select(1.0 / 3.0, 0.5, i == 0 || j == 0);
                let w = (1.0 - other.a) * (1.0 - smoothstep(0.006, 0.035, abs(base.a - z))) * inv_d;
                if (w > 0.001) {
                    sum += (other.rgb * mix(1.0, ao, 0.8) + textureLoad(glow, q, 0).rgb * base.rgb * ao) * w;
                    weight += w;
                }
            }
        }
        x = sum / weight;
    }
    // an open lens: what is nearer or farther than the focus spreads into a disc. dir.x: focus, metres; dir.y: the opening
    if (p.dir.y > 0.0) {
        let my = disc(z);
        var sum = x;
        var n = 1.0;
        let turn = ign(c.xy + 17.0) * 6.2832;
        var dir = vec2<f32>(cos(turn), sin(turn));
        for (var i = 0; i < 28; i++) {
            let r = sqrt((f32(i) + 0.5) * (1.0 / 28.0)) * 13.0;
            let q = at(c.xy + dir * r);
            dir = vec2<f32>(dir.x * GA_C - dir.y * GA_S, dir.x * GA_S + dir.y * GA_C);
            let za = textureLoad(alb, q, 0);
            // a point only reaches here if its own disc is that wide; what lies behind is also cut off by mine
            let w = smoothstep(r - 1.0, r + 1.0, select(disc(za.a), min(disc(za.a), my), za.a > z + 0.02));
            if (w > 0.001) {
                sum += (textureLoad(shine, q, 0).rgb + textureLoad(glow, q, 0).rgb * za.rgb) * w;
                n += w;
            }
        }
        x = sum / n;
    }
    let q = c.xy / vec2<f32>(textureDimensions(shine)) - 0.5;
    x *= 1.0 - dot(q, q) * 0.55;
    x = film(x * 0.90);
    x += (ign(c.xy + p.seed) - 0.5) * 0.0025;
    return vec4<f32>(x, 1.0);
}

// Linear HDR composite of the character (skin + SSS + cloth + hair) directly onto the forest world's HDR buffer.
// p.dir.x = world HDR radiance scale (matching post.wgsl exposure); p.dir.y = camera distance to character head (m).
// Uses premultiplied alpha blending (One, OneMinusSrcAlpha) so 4x MSAA silhouette edges and flyaway hair blend cleanly over trees/sky.
@fragment
fn fs_world(@builtin(position) c: vec4<f32>) -> @location(0) vec4<f32> {
    let px0 = at(c.xy);
    let a = textureLoad(alb, px0, 0);
    if (a.a <= 0.001) { discard; }
    let s = textureLoad(shine, px0, 0);
    let g = textureLoad(glow, px0, 0);
    var cov = 1.0;
    if (s.a < 0.99) {
        var max_a = a.a;
        for (var j = -1; j <= 1; j++) {
            for (var i = -1; i <= 1; i++) {
                if (i == 0 && j == 0) { continue; }
                max_a = max(max_a, textureLoad(alb, at(c.xy + vec2<f32>(f32(i), f32(j))), 0).a);
            }
        }
        let ref_d = select(max_a, max(max_a, p.dir.y * 0.80), s.a < 0.01);
        cov = clamp(max(s.a, a.a / max(ref_d, 0.05)), 0.0, 1.0);
    }
    var occ = 0.0;
    let inv_cov = 1.0 / max(cov, 0.25);
    let z = a.a * inv_cov;
    let alb_u = a.rgb * inv_cov;
    if (z > 0.001 && z < 20.0) {
        let rad_px = min(0.055 * p.scale / z, 120.0);
        if (rad_px >= 1.5) {
            let GA_C = -0.73736670;
            let GA_S = 0.67549268;
            let turn = ign(c.xy + p.seed) * 6.2832;
            var dir = vec2<f32>(cos(turn), sin(turn));
            for (var i = 0; i < 10; i++) {
                let r = sqrt((f32(i) + 0.5) * 0.1);
                let o = dir * (r * rad_px);
                dir = vec2<f32>(dir.x * GA_C - dir.y * GA_S, dir.x * GA_S + dir.y * GA_C);
                let za1 = textureLoad(alb, at(c.xy + o), 0).a;
                let za2 = textureLoad(alb, at(c.xy - o), 0).a;
                if (za1 > 0.001 && za2 > 0.001) {
                    let d1 = z - za1;
                    let d2 = z - za2;
                    let rr = r * 0.055 + 0.002;
                    occ += clamp(((d1 + d2) * 0.5) / rr, 0.0, 1.0) * smoothstep(0.25, 0.08, max(abs(d1), abs(d2)));
                }
            }
            occ = clamp(occ * 0.15, 0.0, 0.80);
        }
    }
    let ao = 1.0 - occ;
    // light that bounces about in a hollow takes on the colour of its walls (Jimenez and others 2016)
    let warm = max(vec3<f32>(ao), ((ao * (2.0404 * alb_u - 0.3324) + (0.6417 - 4.7951 * alb_u)) * ao + (2.7552 * alb_u + 0.6903)) * ao);
    var x = s.rgb * mix(1.0, ao, 0.75) + g.rgb * alb_u * select(vec3<f32>(ao), warm, g.a > 0.5);
    if (s.a < 0.99 && cov > 0.90) {
        var sum = x * (2.4 + (1.0 - s.a));
        var weight = 2.4 + (1.0 - s.a);
        for (var j = -1; j <= 1; j++) {
            for (var i = -1; i <= 1; i++) {
                if (i == 0 && j == 0) { continue; }
                let q = at(c.xy + vec2<f32>(f32(i), f32(j)));
                let base = textureLoad(alb, q, 0);
                if (base.a <= 0.001) { continue; }
                let other = textureLoad(shine, q, 0);
                let inv_d = select(1.0 / 3.0, 0.5, i == 0 || j == 0);
                let w = (1.0 - other.a) * (1.0 - smoothstep(0.006, 0.035, abs(base.a - z))) * inv_d;
                if (w > 0.001) {
                    sum += (other.rgb * mix(1.0, ao, 0.75) + textureLoad(glow, q, 0).rgb * base.rgb * ao) * w;
                    weight += w;
                }
            }
        }
        x = sum / weight;
    }
    return vec4<f32>(max(x * p.dir.x, vec3<f32>(0.0)), cov);
}
