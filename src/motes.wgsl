// The small things in the air (motes.rs): one square each, laid over the finished scene. It reads the depth of the scene and fades where
// it goes into something, so smoke has no hard edge against a roof.
struct U {
    vp: mat4x4<f32>,      // for places counted from the camera
    right: vec4<f32>,
    up: vec4<f32>,
    fwd: vec4<f32>,       // w: the near plane
}
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var depth: texture_depth_multisampled_2d;
const PUFF: u32 = 0u;
const DOT: u32 = 1u;
const LEAF: u32 = 2u;
const PRINT: u32 = 3u;

struct V {
    @builtin(position) clip: vec4<f32>,
    @location(0) q: vec2<f32>,
    @location(1) far: f32,      // along the way the camera looks
    @location(2) @interpolate(flat) kind: u32,
    @location(3) @interpolate(flat) colour: vec4<f32>,
    @location(4) @interpolate(flat) soft: f32,
}
@vertex
fn vs_mote(@builtin(vertex_index) k: u32, @location(0) at: vec3<f32>, @location(1) kind: u32, @location(2) colour: vec4<f32>, @location(3) a: vec4<f32>, @location(4) b: vec4<f32>) -> V {
    let q = vec2<f32>(f32((0x1au >> k) & 1u), f32((0x2cu >> k) & 1u)) * 2.0 - 1.0;
    var x = u.right.xyz * a.w;
    var y = u.up.xyz * a.w;
    if (kind == LEAF || kind == PRINT) {
        x = a.xyz;
        y = b.xyz;
    }
    // from far off a thing is at least a pixel wide: it grows and pales by as much
    let dist = dot(at, u.fwd.xyz);
    var pale = 1.0;
    if (kind != PUFF) {
        let px = 2.0 * max(dist, 0.1) / (vec2<f32>(textureDimensions(depth)).y * length((u.vp * vec4<f32>(u.up.xyz, 0.0)).xy));
        let half = max(length(x), 1.0e-5);
        let grow = max(1.0, px * 0.8 / half);
        x *= grow;
        y *= grow;
        pale = 1.0 / grow;
    }
    let p = at + x * q.x + y * q.y;
    var o: V;
    o.clip = u.vp * vec4<f32>(p, 1.0);
    o.q = q;
    o.far = dot(p, u.fwd.xyz);
    o.kind = kind;
    o.colour = colour * pale;
    o.soft = b.w;
    return o;
}
fn hash(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.547); }
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), p - i);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), f.x), mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), f.x), f.y);
}
@fragment
fn fs_mote(v: V) -> @location(0) vec4<f32> {
    // how far behind it the scene is (reversed depth; 0 is the sky)
    let z = textureLoad(depth, vec2<i32>(v.clip.xy), 0);
    var a = 1.0;
    if (z > 0.0) { a = clamp((u.fwd.w / z - v.far) / max(v.soft, 0.005), 0.0, 1.0); }
    a *= smoothstep(0.15, 0.6, v.far);       // not in the lens
    if (v.kind == PRINT) {
        // it lies on the ground, so it cannot fade into it: it shows unless something is clearly in front
        var on = 1.0;
        if (z > 0.0) { on = clamp((u.fwd.w / z - v.far + 0.07) / 0.03, 0.0, 1.0); }
        // a sole and a heel
        let sole = length((v.q - vec2<f32>(0.3, 0.0)) / vec2<f32>(0.68, 0.9));
        let heel = length((v.q - vec2<f32>(-0.66, 0.0)) / vec2<f32>(0.3, 0.66));
        on *= (1.0 - smoothstep(0.7, 1.05, min(sole, heel))) * v.colour.a;
        return vec4<f32>(v.colour.rgb * on, on);
    }
    let r = length(v.q);
    if (v.kind == LEAF) {
        // pointed at both ends, a darker rib down the middle
        let w = (1.0 - v.q.x * v.q.x) * 0.95;
        a *= clamp((w - abs(v.q.y)) * 5.0, 0.0, 1.0);
        let rib = 1.0 - 0.3 * (1.0 - smoothstep(0.0, 0.14, abs(v.q.y)));
        return vec4<f32>(v.colour.rgb * rib * a * v.colour.a, a * v.colour.a);
    }
    if (v.kind == DOT) {
        a *= 1.0 - smoothstep(0.55, 1.0, r);
    } else {
        // ragged, so that puffs do not read as balls
        let n = noise(v.q * 2.3 + vec2<f32>(v.colour.a * 37.0, v.soft));
        a *= smoothstep(1.0, 0.15, r + (n - 0.5) * 0.55) * smoothstep(1.0, 0.75, r);    // none left at the square's edge
    }
    // a thing that shines by itself hides nothing: its colour is added as it is
    let shine = select(1.0, v.colour.a, v.colour.a > 0.0);
    return vec4<f32>(v.colour.rgb * a * shine, a * v.colour.a);
}
