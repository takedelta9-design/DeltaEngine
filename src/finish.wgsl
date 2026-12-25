// What the walls inside are finished with, by how well off the household is, and the colours of cloth (homely.rs has the same numbers).
// code: tier * 8 + a die. a: how much of the light it keeps
fn finish_of(facts: u32, key: u32) -> u32 {
    let w = wealth_of(facts);
    let tier = select(select(select(3u, 2u, w < 0.62), 1u, w < 0.45), 0u, w < 0.30);
    return tier * 8u + ((key >> 3u) & 7u);
}
fn wall_finish(code: u32, along: f32, y: f32, px: f32, grain: f32) -> vec4<f32> {
    let tier = code / 8u;
    let die = code % 8u;
    var alb = vec3<f32>(0.5);
    var lit = 1.0;
    let fine = clamp(1.5 - px * 9.0, 0.0, 1.0);
    if (tier == 0u) {
        if (die < 3u) {
            // bare upright boards, gaps between them
            let c = floor(along / 0.19);
            let one = fract(sin(c * 12.9898) * 43758.547);
            alb = vec3<f32>(0.23, 0.17, 0.115) * (0.65 + 0.6 * one) * (0.8 + 0.4 * vnoise(vec2<f32>(along * 55.0, y * 2.5)));
            lit = 1.0 - 0.6 * lines(along, 0.19, 0.012, px);
        } else {
            // old limewash, gone yellow, stained low down and fallen off in places
            alb = vec3<f32>(0.50, 0.46, 0.35) * (0.82 + 0.3 * grain);
            let damp = vnoise(vec2<f32>(along * 1.7, y * 2.3));
            alb *= mix(1.0, 0.62, smoothstep(0.35, 0.85, damp) * (1.0 - smoothstep(0.2, 1.3, y)));
            let gone = vnoise(vec2<f32>(along * 2.1 + f32(die) * 7.0, y * 2.9)) * 0.75 + vnoise(vec2<f32>(along * 9.0, y * 11.0)) * 0.25;
            if (gone > 0.67) {
                // the brick under it
                let row = floor(y / 0.085);
                let brick = fract(along / 0.23 + 0.5 * (row % 2.0));
                let joint = max(step(brick, 0.05), step(fract(y / 0.085), 0.12)) * fine;
                alb = mix(vec3<f32>(0.30, 0.13, 0.085), vec3<f32>(0.34, 0.31, 0.26), joint);
            }
        }
    } else if (tier == 1u) {
        var pal = array<vec3<f32>, 4>(vec3<f32>(0.52, 0.47, 0.33), vec3<f32>(0.33, 0.43, 0.45), vec3<f32>(0.50, 0.36, 0.28), vec3<f32>(0.38, 0.44, 0.30));
        alb = pal[die % 4u] * (0.90 + 0.18 * grain);
        // boards up to the hip
        if (y < 0.95) {
            alb = vec3<f32>(0.30, 0.22, 0.14) * (0.8 + 0.3 * grain);
            lit = 1.0 - 0.45 * lines(along, 0.13, 0.012, px);
        }
        if (abs(y - 0.97) < 0.025) { alb = vec3<f32>(0.20, 0.14, 0.09); }
    } else if (tier == 2u) {
        // paper with stripes or small flowers, a rail over it
        var pal = array<vec3<f32>, 4>(vec3<f32>(0.60, 0.50, 0.30), vec3<f32>(0.34, 0.47, 0.36), vec3<f32>(0.56, 0.33, 0.30), vec3<f32>(0.33, 0.40, 0.55));
        alb = pal[die % 4u] * (0.94 + 0.12 * grain);
        if (die < 4u) {
            let s = smoothstep(0.17, 0.21, abs(fract(along / 0.14) - 0.5));
            alb = mix(alb, mix(alb, alb * 1.6 + 0.05, s * 0.6), fine);
        } else {
            let c = floor(vec2<f32>(along, y) / 0.17);
            let p = fract(vec2<f32>(along, y) / 0.17 + vec2<f32>(0.5 * (c.y % 2.0), 0.0)) - 0.5;
            alb = mix(alb, vec3<f32>(0.66, 0.60, 0.46), (1.0 - smoothstep(0.16, 0.22, length(p))) * fine * 0.8);
        }
        if (y > 2.05 && y < 2.11) { alb = vec3<f32>(0.22, 0.15, 0.10); }
        if (y > 2.11) { alb = vec3<f32>(0.62, 0.58, 0.47); }
    } else {
        // deep paper with a large figure over dark panels
        var pal = array<vec3<f32>, 4>(vec3<f32>(0.30, 0.055, 0.050), vec3<f32>(0.055, 0.165, 0.105), vec3<f32>(0.060, 0.095, 0.220), vec3<f32>(0.33, 0.20, 0.050));
        alb = pal[die % 4u] * (0.94 + 0.12 * grain);
        let u = vec2<f32>(fract(along / 0.36) - 0.5, fract(y / 0.44) - 0.5);
        let ring = abs(abs(u.x) * 1.35 + abs(u.y) - 0.30);
        alb = mix(alb, alb * 1.9 + vec3<f32>(0.07, 0.05, 0.02), (1.0 - smoothstep(0.03, 0.07, ring)) * fine * 0.75);
        if (y > 2.10) { alb = vec3<f32>(0.64, 0.59, 0.47); }
        if (y > 2.07 && y < 2.10) { alb = vec3<f32>(0.42, 0.29, 0.10); }
        if (y < 1.02) {
            alb = vec3<f32>(0.115, 0.058, 0.032) * (0.8 + 0.4 * vnoise(vec2<f32>(along * 40.0, y * 4.0)));
            let p = vec2<f32>(fract(along / 0.55) - 0.5, (y - 0.56) / 0.55);
            let e = max(abs(p.x) / 0.36, abs(p.y) / 0.62);
            lit = 1.0 - 0.5 * fine * (1.0 - smoothstep(0.0, 0.10, abs(e - 1.0)));
        }
        if (abs(y - 1.04) < 0.028) { alb = vec3<f32>(0.19, 0.10, 0.05); }
    }
    return vec4<f32>(alb, lit);
}
// q: the place in the house; n: which way the cloth looks there
fn cloth_tone(t: u32, q: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var pal = array<vec3<f32>, 20>(
        vec3<f32>(0.27, 0.20, 0.115), vec3<f32>(0.52, 0.46, 0.34), vec3<f32>(0.70, 0.68, 0.62), vec3<f32>(0.13, 0.22, 0.36), vec3<f32>(0.38, 0.065, 0.045),
        vec3<f32>(0.46, 0.27, 0.050), vec3<f32>(0.22, 0.30, 0.17), vec3<f32>(0.035, 0.12, 0.070), vec3<f32>(0.21, 0.018, 0.030), vec3<f32>(0.028, 0.040, 0.13),
        vec3<f32>(0.62, 0.58, 0.52), vec3<f32>(0.30, 0.12, 0.09), vec3<f32>(0.045, 0.046, 0.050), vec3<f32>(0.14, 0.075, 0.035), vec3<f32>(0.50, 0.33, 0.070),
        vec3<f32>(0.30, 0.22, 0.14), vec3<f32>(0.125, 0.070, 0.038), vec3<f32>(0.14, 0.14, 0.135), vec3<f32>(0.46, 0.36, 0.13), vec3<f32>(0.19, 0.030, 0.035));
    var c = pal[min(t, 19u)];
    let flat = abs(n.y) > 0.5;
    let u = select(q.x + q.z, q.x, flat);
    let v = select(q.y, q.z, flat);
    if (t == 10u) {
        // checked
        let a = step(0.5, fract(u / 0.14));
        let b = step(0.5, fract(v / 0.14));
        c = mix(c, vec3<f32>(0.40, 0.060, 0.045), (a + b) * 0.5);
    } else if (t == 11u) {
        // strips of old clothes
        let k = floor(v / 0.075);
        let r = fract(sin(k * 78.233) * 43758.547);
        var rag = array<vec3<f32>, 5>(vec3<f32>(0.30, 0.12, 0.09), vec3<f32>(0.11, 0.16, 0.25), vec3<f32>(0.34, 0.29, 0.20), vec3<f32>(0.10, 0.10, 0.095), vec3<f32>(0.30, 0.20, 0.06));
        c = rag[u32(r * 4.99)];
    } else if (t == 19u) {
        // a woven figure
        let p = abs(fract(vec2<f32>(q.x, q.z) / 0.42) - 0.5);
        let d = p.x + p.y;
        c = select(c, vec3<f32>(0.40, 0.27, 0.10), abs(d - 0.34) < 0.05);
        c = select(c, vec3<f32>(0.035, 0.055, 0.14), d < 0.19);
    }
    return c;
}
