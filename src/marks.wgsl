// What is drawn over the finished picture of the creator: grab points, lines, measuring tapes and their labels.
struct U {
    vp: mat4x4<f32>,
    sun: mat4x4<f32>,
    eye: vec4<f32>,
}
// a: place, size in pixels. b: the other end, kind (0 dot, 1 ring, 2 line, 3 label). c: colour. d: dots and lines: what is left of them
// behind the body; labels: shift in pixels, row in the sheet, width
struct Mark { a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32> }
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> marks: array<Mark>;
@group(0) @binding(2) var alb: texture_2d<f32>;
@group(0) @binding(3) var sheet: texture_2d<f32>;
const ROW: f32 = 24.0;

struct V {
    @builtin(position) clip: vec4<f32>,
    @location(0) q: vec2<f32>,
    @location(1) dist: f32,
    @location(2) @interpolate(flat) i: u32,
}
@vertex
fn vs_mark(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> V {
    let m = marks[i];
    let half = vec2<f32>(textureDimensions(alb)) * 0.5;
    let s = vec2<f32>(f32((0x1au >> k) & 1u), f32((0x2cu >> k) & 1u)) * 2.0 - 1.0;
    let ca = u.vp * vec4<f32>(m.a.xyz, 1.0);
    let cb = u.vp * vec4<f32>(m.b.xyz, 1.0);
    let line = m.b.w > 1.5 && m.b.w < 2.5;
    var o: V;
    o.i = i;
    if (ca.w < 0.05 || (line && cb.w < 0.05)) { o.clip = vec4<f32>(2.0, 2.0, 0.0, 1.0); return o; }
    var p = ca.xy * (1.0 / ca.w) * half;
    o.dist = distance(u.eye.xyz, m.a.xyz);
    if (line) {
        let e = cb.xy * (1.0 / cb.w) * half;
        let d = e - p;
        let t = d * inverseSqrt(max(dot(d, d), 1.0e-8));
        let r = m.a.w * 0.5 + 1.0;
        p = select(p, e, s.x > 0.0) + t * s.x * r + vec2<f32>(-t.y, t.x) * s.y * r;
        o.dist = select(o.dist, distance(u.eye.xyz, m.b.xyz), s.x > 0.0);
        o.q = vec2<f32>(0.0, s.y * r);
    } else if (m.b.w > 2.5) {
        o.q = vec2<f32>((s.x * 0.5 + 0.5) * m.d.w, (0.5 - s.y * 0.5) * ROW);
        p = floor(p + m.d.xy) + vec2<f32>(o.q.x, ROW * 0.5 - o.q.y);
    } else {
        o.q = s * (m.a.w + 3.0);
        p += o.q;
    }
    o.clip = vec4<f32>(p * (1.0 / half), 0.0, 1.0);
    return o;
}
@fragment
fn fs_mark(v: V) -> @location(0) vec4<f32> {
    let m = marks[v.i];
    if (m.b.w > 2.5) {
        let t = textureLoad(sheet, vec2<i32>(i32(v.q.x), i32(v.q.y + m.d.z * ROW)), 0).r;
        let e = min(min(v.q.x, m.d.w - v.q.x), min(v.q.y, ROW - v.q.y));
        return vec4<f32>(mix(vec3<f32>(0.006, 0.007, 0.010), m.c.rgb, t), max(t, 0.72 * clamp(e, 0.0, 1.0)) * m.c.a);
    }
    let behind = v.dist > textureLoad(alb, vec2<i32>(v.clip.xy), 0).a + 0.012;
    let see = m.c.a * select(1.0, m.d.x, behind);
    if (see < 0.004) { discard; }
    if (m.b.w > 1.5) { return vec4<f32>(m.c.rgb, see * clamp(m.a.w * 0.5 + 0.5 - abs(v.q.y), 0.0, 1.0)); }
    let r = length(v.q);
    let dark = clamp(m.a.w + 2.0 - r, 0.0, 1.0) * 0.55;     // a dark rim keeps it readable on any skin
    var a = clamp(m.a.w + 0.5 - r, 0.0, 1.0);
    if (m.b.w > 0.5) { a *= clamp(r - m.a.w + 2.0, 0.0, 1.0); return vec4<f32>(m.c.rgb, see * a); }
    return vec4<f32>(m.c.rgb * a, see * max(a, dark));
}
