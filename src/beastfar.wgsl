// An animal far away (fauna.rs): one picture out of a sheet of 16 x 16, seen from the nearest of five sides and three heights. After common.wgsl.
struct Card {
    at: vec4<f32>,    // the middle, from the camera's place; half the width of the picture
    way: vec4<f32>,   // sine and cosine of where it looks, height of the ground, row of the sheet
    pic: vec4<f32>,   // column of the sheet, -1: mirrored
}
@group(0) @binding(240) var<storage, read> cards: array<Card>;
@group(0) @binding(241) var cpic: texture_2d<f32>;      // colour (as stored) times cover, cover
@group(0) @binding(242) var cnor: texture_2d<f32>;      // normal times cover, cover
@group(0) @binding(243) var csmp: sampler;
struct CV {
    @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) ii: u32,
}
@vertex
fn vs_beast_far(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> CV {
    let c = cards[ii];
    let q = vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    let d = normalize(c.at.xyz - g.cam_lo.xyz);
    let side = normalize(cross(d, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(side, d);
    let wp = c.at.xyz + (side * q.x + up * q.y) * c.at.w;
    var o: CV;
    o.wp = wp;
    o.pos = to_clip(wp);
    // half a texel inside its cell
    let u = vec2<f32>(q.x * c.pic.y, -q.y) * 0.484 + 0.5;
    o.uv = (vec2<f32>(c.pic.x, c.way.w) + u) / 16.0;
    o.ii = ii;
    return o;
}
@fragment
fn fs_beast_far(in: CV) -> @location(0) vec4<f32> {
    let t = textureSample(cpic, csmp, in.uv);
    let m = textureSample(cnor, csmp, in.uv);
    let a = clamp((t.a - 0.45) / max(fwidth(t.a), 1.0e-3) + 0.5, 0.0, 1.0);
    if (a < 0.05) { discard; }
    let c = cards[in.ii];
    let alb = pow(t.rgb / max(t.a, 0.05), vec3<f32>(2.2));
    var l = m.xyz / max(m.w, 0.05) * 2.0 - 1.0;
    l.x *= c.pic.y;
    let n = normalize(vec3<f32>(l.x * c.way.y + l.z * c.way.x, l.y, l.z * c.way.y - l.x * c.way.x) + vec3<f32>(0.0, 1.0e-4, 0.0));
    let wp = world_of(in.wp);
    let dist = length(in.wp);
    let d = in.wp / dist;
    let sun = g.sun.xyz;
    let sv = shadow_k(sun_vis(wp + n * 0.1 + sun * 0.1, in.pos.xy)) * cloud_shadow_far(wp);
    let gi = gi_at(wp, wp.y - c.way.z, n);
    let front = max((dot(n, sun) + 0.12) / 1.12, 0.0);
    var col = alb * (sun_col() * (front * sv) + amb_of(gi, n) * 1.05);
    col = fogged(col, dist, d);
    return vec4<f32>(col, a);
}
