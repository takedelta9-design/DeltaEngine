// The light of lamps as it is seen from outside (lamps.rs), drawn over the finished scene. After common.wgsl.
@group(0) @binding(1) var depth_t: texture_depth_multisampled_2d;
// a paraffin flame behind old glass; t: from a smoky red to a clean pale yellow
fn flame(t: f32) -> vec3<f32> { return mix(vec3<f32>(1.0, 0.34, 0.08), vec3<f32>(1.0, 0.66, 0.34), t); }
struct LIn {
    @location(0) at: vec4<f32>,                              // from the camera; how far it reaches
    @location(1) out: vec4<f32>,                             // the way out of the wall; how strong
    @location(2) wide: vec4<f32>,                            // along the wall; half as wide
    @location(3) high: vec4<f32>,                            // half as high
}
struct LV {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) at: vec4<f32>,
    @location(1) @interpolate(flat) out: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) wp: vec3<f32>,
    @location(4) @interpolate(flat) wide: vec4<f32>,
    @location(5) @interpolate(flat) high: vec4<f32>,
}
@vertex
fn vs_spill(v: LIn, @builtin(vertex_index) vi: u32) -> LV {
    // a box round all it reaches
    let f = vi / 6u;
    let c = vec2<f32>(select(-1.0, 1.0, (vi % 6u) == 1u || (vi % 6u) == 2u || (vi % 6u) == 4u), select(-1.0, 1.0, (vi % 6u) == 2u || (vi % 6u) >= 4u));
    let s = select(-1.0, 1.0, (f % 2u) == 1u);
    var p = vec3<f32>(s, c.x * s, c.y);                      // wound so that every side faces out
    if (f / 2u == 1u) { p = vec3<f32>(c.y, s, c.x * s); }
    if (f / 2u == 2u) { p = vec3<f32>(c.x * s, c.y, s); }
    var o: LV;
    o.wp = v.at.xyz + p * v.at.w;
    o.pos = to_clip(o.wp);
    o.at = v.at;
    o.out = v.out;
    o.wide = v.wide;
    o.high = v.high;
    return o;
}
// where what is seen in a pixel is, from the camera
fn seen(px: vec2<i32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(depth_t));
    let d = textureLoad(depth_t, clamp(px, vec2<i32>(0), vec2<i32>(size) - 1), 0);
    if (d <= 0.0) { return vec4<f32>(0.0); }
    let w = 0.1 / d;                                          // how far in front (reversed depth, near 0.1)
    let uv = (vec2<f32>(px) + 0.5) / size * 2.0 - 1.0;
    let p = (g.cam_fwd.xyz + g.cam_right.xyz * (uv.x * g.cam_right.w) - g.cam_up.xyz * (uv.y * g.cam_up.w)) * w;
    return vec4<f32>(p, 1.0);
}
@fragment
fn fs_spill(in: LV) -> @location(0) vec4<f32> {
    let px = vec2<i32>(in.pos.xy);
    let a = seen(px);
    if (a.w == 0.0) { discard; }
    let to = in.at.xyz - a.xyz;
    let far = length(to);
    if (far >= in.at.w) { discard; }
    let l = to / max(far, 1.0e-3);
    // only in front of its own wall: nothing shines back into the house
    // a lantern (wide.w under 0) lights all round
    let lantern = in.wide.w < 0.0;
    var front = smoothstep(0.02, 0.45, dot(-to, in.out.xyz) / max(far, 0.05));
    if (lantern) { front = 1.0; }
    if (front <= 0.0) { discard; }
    // the shape of the opening, thrown out and widening, with the shadow of the middle bar in it
    let ahead = dot(-to, in.out.xyz);
    let wide = in.wide.w + 0.45 * ahead;
    let along = abs(dot(-to, in.wide.xyz));
    let shape = (1.0 - smoothstep(wide - 0.15, wide + 0.35 + 0.1 * ahead, along)) * mix(0.55, 1.0, smoothstep(0.03, 0.10 + 0.03 * ahead, along));
    var pool = 0.08 + 0.92 * shape;
    if (lantern) { pool = 1.0; }
    // the way the surface looks, from its neighbours in the picture (the nearer one each way, so that edges stay clean)
    let r = seen(px + vec2<i32>(1, 0));
    let le = seen(px - vec2<i32>(1, 0));
    let dn = seen(px + vec2<i32>(0, 1));
    let up = seen(px - vec2<i32>(0, 1));
    var ex = r.xyz - a.xyz;
    if (le.w > 0.0 && (r.w == 0.0 || length(a.xyz - le.xyz) < length(ex))) { ex = a.xyz - le.xyz; }
    var ey = dn.xyz - a.xyz;
    if (up.w > 0.0 && (dn.w == 0.0 || length(a.xyz - up.xyz) < length(ey))) { ey = a.xyz - up.xyz; }
    var n = normalize(cross(ex, ey));
    if (dot(n, a.xyz) > 0.0) { n = -n; }
    let reach = 1.0 - (far / in.at.w) * (far / in.at.w);
    let fall = reach * reach / (0.7 + 0.35 * far * far);
    let ndl = 0.25 + 0.75 * max(dot(n, l), 0.0);
    // how much the night itself gives, as it comes out of the tone curve
    let night = max(dot(g.amb_sky.rgb * 0.8 + g.amb_gnd.rgb * 0.3, vec3<f32>(0.3, 0.6, 0.1)) * g.amb_sky.a, 0.01);
    let k = min(in.out.w * fall * ndl * front * pool * 8.0 / night, 24.0);
    return vec4<f32>(flame(in.high.z) * k, 0.0);
}
@vertex
fn vs_pane(v: LIn, @builtin(vertex_index) vi: u32) -> LV {
    let c = vec2<f32>(select(-1.0, 1.0, vi == 1u || vi == 2u || vi == 4u), select(-1.0, 1.0, vi == 2u || vi == 4u || vi == 5u));
    var o: LV;
    o.wp = v.at.xyz + v.wide.xyz * (c.x * v.wide.w) + vec3<f32>(0.0, c.y * v.high.x, 0.0) + v.out.xyz * 0.03;
    o.pos = to_clip(o.wp);
    o.at = vec4<f32>(v.at.xyz, v.wide.w);
    o.out = v.out;
    o.uv = c;
    o.high = v.high;
    // the house the player is in is opened (rooms.wgsl): its walls sink, and no pane may be left hanging in the air
    if (g.cut.w > 0.0 && abs(g.cut2.y - v.high.y) < 0.25 && g.cut2.w > 0.05) { o.pos = vec4<f32>(0.0, 0.0, -1.0, 1.0); }
    return o;
}
@fragment
fn fs_pane(in: LV) -> @location(0) vec4<f32> {
    // hidden by anything in front of it (depth is reversed: nearer is larger)
    if (textureLoad(depth_t, vec2<i32>(in.pos.xy), 0) > in.pos.z * 1.004) { discard; }
    if (dot(in.out.xyz, in.wp) > 0.0) { discard; }            // seen from inside
    // nor where a house between the camera and the player is opened in a circle (homes.wgsl: cut_house)
    if (g.cut.w > 0.0) {
        let l = length(g.cut.xyz);
        let d = g.cut.xyz / l;
        let along = dot(in.wp, d);
        let off = length(in.wp - d * along) * l / max(along, 0.1);
        if (along < l - 0.8 && off < 2.6 && in.wp.y - g.cut2.x > 0.4) { discard; }
    }
    let bar = smoothstep(0.03, 0.08, abs(in.uv.x)) * smoothstep(0.03, 0.08, abs(in.uv.y));
    // brighter low down, where the lamp stands
    let glow = (0.75 - 0.25 * in.uv.y) * (1.0 - 0.25 * in.uv.x * in.uv.x) * mix(0.35, 1.0, bar);
    // near by one looks through the window into the lit room, so the pane itself does little
    let far = mix(0.12, 1.0, smoothstep(12.0, 34.0, length(in.wp)));
    // curtains in most: drawn to the sides, some red, some green, some plain linen; here and there a blind half down
    var cloth = vec3<f32>(1.0);
    let own = in.high.w;
    if (own < 0.65) {
        let drawn = 0.25 + 0.6 * fract(own * 7.3);
        let hang = smoothstep(1.0 - drawn - 0.06, 1.0 - drawn + 0.06, abs(in.uv.x) + 0.12 * in.uv.y * in.uv.y);
        var dye = vec3<f32>(0.75, 0.70, 0.55);
        if (own < 0.22) { dye = vec3<f32>(0.62, 0.12, 0.08); } else if (own < 0.40) { dye = vec3<f32>(0.22, 0.38, 0.16); }
        cloth = mix(vec3<f32>(1.0), dye * (0.75 + 0.25 * cos(in.uv.x * 26.0)), hang);
    } else if (own > 0.85) {
        cloth = mix(vec3<f32>(1.0), vec3<f32>(0.5, 0.34, 0.2), smoothstep(0.0, 0.08, in.uv.y - 0.1));
    }
    return vec4<f32>(flame(in.high.z) * cloth * (glow * far * in.out.w * 1.7 / g.amb_sky.a), 0.0);
}
