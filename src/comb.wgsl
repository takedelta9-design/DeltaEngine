// Hair on the GPU, three steps a frame. `aim`: where the guide hairs would hang if the head stood still (groom.rs). `swing`: the guides move
// (each piece hangs from the one above it, head and shoulders in the way). `place`: every strand that will be drawn runs between its three
// guides, with the waves, curls and loose ends of the style. Shadow and picture both read the result.
struct Kid { g: vec4<u32>, w: vec4<f32>, root: vec4<f32>, n: vec4<f32> }
struct Info {
    per: u32, kind: u32, width: f32, v0: u32, count: u32, a: u32, b: u32, guides: u32,
    gper: u32, braid: u32, clump: f32, frizz: f32,
    wave: vec2<f32>, curl: vec2<f32>,
    tube: f32, loose: f32, flyaways: f32, variation: f32,
}
// the place it is drawn to, the same a frame ago, where it is, speed. All seen from the joint of the head: in the room's own measure, everything the
// strand touches would have run ahead of it within the frame, and that holds it back like a gale, the more the faster they run
struct Guide { now: vec4<f32>, was: vec4<f32>, x: vec4<f32>, v: vec4<f32>, previous: vec4<f32> }
struct Air {
    pull: vec4<f32>,    // gravity as far as the style does not hold it already; seconds since the last frame
    wind: vec4<f32>,    // breeze, steps this frame
    hold: vec4<f32>,    // how firmly the style is kept, clock, number of round bodies, 1: it stands still
    head: vec4<f32>,    // head joint, gravity multiplier
    turn: vec4<f32>,
    cap: array<vec4<f32>, 24>,  // pairs: one end and radius, other end
    mid: vec4<f32>,     // the middle of the skull, from the joint of the head
    moved: vec4<f32>,   // head translation, clothing clearance
    flow: vec4<f32>,    // the air that comes towards them as they go, m/s; metres gone so far
    skull: array<vec4<f32>, 144>, // how far out its skin is, for 24 x 24 directions (an octahedron unfolded; the neck is where the corners meet)
}
@group(0) @binding(0) var<storage, read> kid: array<Kid>;
@group(0) @binding(1) var<storage, read> rest: array<vec4<f32>>;      // from the joint of the head; w: whole part how gathered (255), rest how loose; after the guides four neighbours of each
@group(0) @binding(2) var<storage, read_write> out: array<vec4<f32>>; // place and how far along; the way out and the strand's number
@group(0) @binding(3) var<uniform> info: Info;
@group(0) @binding(4) var<storage, read_write> guide: array<Guide>;
@group(0) @binding(5) var<uniform> air: Air;

fn turned(v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(air.turn.xyz, v);
    return v + air.turn.w * t + cross(air.turn.xyz, t);
}

@compute @workgroup_size(64)
fn aim(@builtin(global_invocation_id) g: vec3<u32>) {
    let i = g.x;
    if (i >= info.guides * info.gper) { return; }
    let p = turned(rest[i].xyz);
    let old = guide[i].now;
    // new hair, or a person who jumped: start at rest
    let dp = old.xyz - p;
    if (old.w < 0.5 || dot(dp, dp) > 0.49) {
        guide[i] = Guide(vec4<f32>(p, 1.0), vec4<f32>(p, 1.0), vec4<f32>(p, 1.0), vec4<f32>(0.0), vec4<f32>(p,1.0));
        return;
    }
    // Read only this snapshot when coupling guides across workgroups.
    guide[i].previous = guide[i].x;
    guide[i].was = old;
    guide[i].now = vec4<f32>(p, 1.0);
}

// how far outside the round body k, and the way out
fn round_body(k: u32, p: vec3<f32>) -> vec4<f32> {
    let a = air.cap[k * 2u];
    let ab = air.cap[k * 2u + 1u].xyz - a.xyz;
    let h = clamp(dot(p + air.head.xyz - a.xyz, ab) / max(dot(ab, ab), 1e-8), 0.0, 1.0);
    let d = p + air.head.xyz - a.xyz - ab * h;
    let l2 = dot(d, d);
    let inv_l = inverseSqrt(max(l2, 1.0e-12));
    return vec4<f32>(d * inv_l, l2 * inv_l - a.w);
}
// the same for the head itself, as it is shaped
fn skull(p: vec3<f32>) -> vec4<f32> {
    let w = p;
    let t = 2.0 * cross(-air.turn.xyz, w);
    let v = w + air.turn.w * t + cross(-air.turn.xyz, t) - air.mid.xyz;
    let l2 = dot(v, v);
    if (l2 < 1.0e-8) { return vec4<f32>(0.0, 1.0, 0.0, 1.0); }
    let inv_l = inverseSqrt(l2);
    let l = l2 * inv_l;
    let d = v * inv_l;
    var o = d.xz * (1.0 / max(abs(d.x) + abs(d.y) + abs(d.z), 1.0e-5));
    if (d.y < 0.0) { o = (1.0 - abs(o.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), o >= vec2<f32>(0.0)); }
    let g = clamp((o * 0.5 + 0.5) * 24.0 - 0.5, vec2<f32>(0.0), vec2<f32>(22.999));
    let c = vec2<u32>(g);
    let k = c.y * 24u + c.x;
    let k1 = k + 1u;
    let k24 = k + 24u;
    let k25 = k + 25u;
    let r = vec4<f32>(air.skull[k >> 2u][k & 3u], air.skull[k1 >> 2u][k1 & 3u], air.skull[k24 >> 2u][k24 & 3u], air.skull[k25 >> 2u][k25 & 3u]);
    if (min(min(r.x, r.y), min(r.z, r.w)) <= 0.0) { return vec4<f32>(0.0, 1.0, 0.0, 1.0); }
    let f = fract(g);
    return vec4<f32>(turned(d), l - mix(mix(r.x, r.y, f.x), mix(r.z, r.w, f.x), f.y));
}
fn safe_dir(v: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
    let l2 = dot(v, v);
    if (l2 > 1.0e-12) { return v * inverseSqrt(l2); }
    return fallback;
}
@compute @workgroup_size(32)
fn swing(@builtin(global_invocation_id) g: vec3<u32>) {
    if (g.x >= info.guides || info.gper < 2u || air.pull.w <= 0.0 || air.wind.w < 0.5) { return; }
    let o = g.x * info.gper;
    if (air.hold.w > 0.5) {
        for (var j = 0u; j < info.gper; j++) { guide[o + j].x = guide[o + j].now; guide[o + j].v = vec4<f32>(0.0); }
        return;
    }
    let len = max(distance(rest[o].xyz, rest[o + 1u].xyz) * f32(info.gper - 1u), 0.004);
    let inv_len = 1.0 / len;
    let steps = u32(air.wind.w);
    let inv_steps = 1.0 / air.wind.w;
    let inv_dt = 1.0 / air.pull.w;
    let h = air.pull.w * inv_steps;
    let inv_h = 1.0 / h;
    // Every piece of a strand is a weight on the piece above it and turns towards where it hangs. So it falls at the pace its weight gives,
    // keeps its length by itself, and has no spring that could throw it back
    let slow = (sqrt(13.0 * inv_len) + 0.30 * inv_len) * air.hold.x;
    // loose hair rubs on the hair around it and lies down where it lands; a tied tail swings past and back
    let along = select(1.0 - exp2(-h * (10.0 * 1.44269504)), 0.0, info.tube > 0.0 && info.braid == 0u);
    var by = vec4<u32>(0u);
    if (along > 0.0) { by = vec4<u32>(rest[info.guides * info.gper + g.x]) * info.gper; }
    let damp_k = exp2(-h * (5.0 * 1.44269504));
    // the head speeds up or stops: the hair stays behind or runs on
    let before = guide[o].v.xyz;
    let ride = mix(before, (air.moved.xyz + guide[o].now.xyz - guide[o].was.xyz) * inv_dt, 1.0 - exp2(-air.pull.w * (26.0 * 1.44269504)));
    guide[o].v = vec4<f32>(ride, 0.0);
    var jolt = (before - ride) * inv_dt;
    let jl2 = dot(jolt, jolt);
    let jl = sqrt(min(jl2, 900.0));
    if (jl2 > 900.0) { jolt *= 30.0 * inverseSqrt(jl2); }
    // loose hair that is being shaken is off the hair around it and swings more freely
    let rub = select(mix(0.85, 0.54, min(jl * (1.0 / 16.0), 1.0)), 0.46, info.tube > 0.0 && info.braid == 0u);
    let fast = length(air.flow.xyz);
    let aside = vec3<f32>(air.flow.z, 0.0, -air.flow.x);
    let gravity = vec3<f32>(0.0, -9.81, 0.0) * air.head.w;
    let rest_g = (vec3<f32>(0.0, -9.81, 0.0) - air.pull.xyz) * 0.87;
    let caps = min(u32(air.hold.z), 12u);
    for (var s = 0u; s < steps; s++) {
        let k = f32(s + 1u) * inv_steps;
        var up = mix(guide[o].was.xyz, guide[o].now.xyz, k);
        var up_to = up;
        var up_old = guide[o].x.xyz;
        let root_delta = guide[o].now.xyz - guide[o].was.xyz;
        guide[o].x = vec4<f32>(up, 1.0);
        for (var j = 1u; j < info.gper; j++) {
            let i = o + j;
            let gj_now = guide[i].now.xyz;
            let gj_was = guide[i].was.xyz;
            let to = mix(gj_was, gj_now, k);
            let x = guide[i].x.xyz;
            let f = fract(rest[i].w);
            if (f < 0.004) {
                // tied down
                guide[i].x = vec4<f32>(to, 1.0);
                guide[i].v = vec4<f32>(0.0);
                up = to;
                up_to = to;
                up_old = x;
                continue;
            }
            let seg = max(distance(to, up_to), 1e-5);
            let goal = (to - up_to) * (1.0 / seg);
            var u = safe_dir(x - up_old, goal);
            var v = guide[i].v.xyz;                         // how fast it turns
            let firm = max(1.0 - f * 2.0, 0.0);
            let w = slow * (1.38 - 0.54 * f) + 60.0 * firm * firm * firm * air.hold.x;
            let gust = air.wind.xyz * (0.6 + 0.4 * sin(air.hold.y * 2.3 + dot(to, vec3<f32>(9.0, 4.0, 7.0)))) * 0.4;
            // running, the air pushes as it does on a thread: only across it, with the square of the speed. Behind the head it goes in eddies that
            // run down the hair; close to the head there is little of it
            var blow = vec3<f32>(0.0);
            if (fast > 1.0e-3) {
                let eddy = air.flow.w * 4.3 - f32(j) * 0.21 + dot(to, vec3<f32>(11.0, 5.0, 8.0));
                blow = (air.flow.xyz * (1.0 + 0.22 * sin(eddy * 0.7 + 1.3)) + aside * 0.24 * sin(eddy) + vec3<f32>(0.0, 0.17 * fast * sin(eddy * 1.3), 0.0)) * mix(0.35, 1.0, f);
            }
            blow -= (up - up_old) * inv_h + v * seg;
            blow -= u * dot(blow, u);
            let push = blow * min(length(blow) * 0.55, 6.0);
            // The authored style already includes the static bend due to
            // gravity. Cancel only the perpendicular load in that rest pose.
            // The remaining torque acts on the moving segment, even at rest.
            let balance = rest_g - goal * dot(rest_g,goal);
            // Subtract root travel to isolate the sweep due to head rotation.
            // Let the ends trail the turn and settle through the new heading.
            let spin = ((gj_now - gj_was) - root_delta) * inv_dt;
            let trail = spin * min(3.8, 6.0 * inverseSqrt(max(dot(spin, spin), 1.0e-10)));
            let load = gravity - balance + gust + push + jolt * 0.76 - trail*f;
            let lever = max(0.035,len * (0.65 + 0.35*f));
            var a = w*w*(goal-u) + load*(f/lever);
            a -= u * dot(a, u);
            let wh = w * h;
            v = (v + a * h) * (1.0 / (1.0 + 2.0 * rub * wh + wh * wh));
            let vl2 = dot(v, v);
            if (vl2 > 625.0) { v *= 25.0 * inverseSqrt(vl2); }
            u = safe_dir(u + v * h, goal);
            var q = up + u * seg;
            // hair drags the hair beside it along
            if (along > 0.0) {
                let n = by + j;
                let o4 = guide[n.x].previous.xyz + guide[n.y].previous.xyz + guide[n.z].previous.xyz + guide[n.w].previous.xyz
                    - (guide[n.x].was.xyz + guide[n.y].was.xyz + guide[n.z].was.xyz + guide[n.w].was.xyz);
                q = mix(q, to + o4 * 0.25, along);
            }
            // head, neck and shoulders. The style may lie a little inside them: never push farther out than where it rests
            let sm_f = smoothstep(0.06, 0.22, f);
            for (var c = 0u; c < caps; c++) {
                let r = round_body(c, q);
                let clearance = select(0.009 + select(0.0, air.moved.w, c >= 2u) * sm_f, 0.011, c >= 8u);
                if (r.w < clearance) {
                    let original = min(round_body(c, to).w + 0.65*(clearance-0.009),clearance);
                    // The last four capsules already include the outer garment.
                    let rests = select(original, 0.011, c>=8u && f>0.09);
                    q += r.xyz * max(rests - r.w, 0.0);
                    if (rests > r.w) {
                        v = (v-r.xyz*min(dot(v,r.xyz),0.0))*damp_k;
                    }
                }
            }
            // on the head it slides over the skin, as high above it as it lies there at rest
            let on_head = skull(q);
            if (on_head.w < 0.012) {
                let rests = min(skull(to).w, 0.012);
                q += on_head.xyz * max(rests - on_head.w, 0.0);
                v -= on_head.xyz * min(dot(v, on_head.xyz), 0.0);
            }
            // hair does not stretch
            u = safe_dir(q - up, goal);
            q = up + u * seg;
            guide[i].x = vec4<f32>(q, 1.0);
            guide[i].v = vec4<f32>(v - u * dot(v, u), 0.0);
            up = q;
            up_to = to;
            up_old = x;
        }
    }
}

struct Pd { p: vec3<f32>, d: vec3<f32> }
// guide k at a share of its length, returning smooth Catmull-Rom position and tangent derivative
fn on_pd(k: u32, f: f32) -> Pd {
    let t = clamp(f, 0.0, 1.0) * f32(info.gper - 1u);
    let i = min(u32(t), info.gper - 2u);
    let u = t - f32(i);
    let o = k * info.gper;
    let b = guide[o + i].x.xyz;
    let c = guide[o + i + 1u].x.xyz;
    var a = b * 2.0 - c;
    var d = c * 2.0 - b;
    if (i > 0u) { a = guide[o + i - 1u].x.xyz; }
    if (i + 2u < info.gper) { d = guide[o + i + 2u].x.xyz; }
    let c1 = c - a;
    let c2 = 2.0 * a - 5.0 * b + 4.0 * c - d;
    let c3 = 3.0 * (b - c) + d - a;
    return Pd(
        b + 0.5 * u * (c1 + u * (c2 + u * c3)),
        0.5 * (c1 + u * (2.0 * c2 + 3.0 * u * c3)),
    );
}
fn gathered(k: u32, f: f32) -> f32 {
    let t = clamp(f, 0.0, 1.0) * f32(info.gper - 1u);
    let i = min(u32(t), info.gper - 2u);
    let o = k * info.gper + i;
    return mix(floor(rest[o].w), floor(rest[o + 1u].w), t - f32(i)) * (1.0 / 255.0);
}
fn between0(k: Kid) -> vec3<f32> {
    var p = guide[k.g.x * info.gper].x.xyz * k.w.x;
    if (k.w.y > 0.0) { p += guide[k.g.y * info.gper].x.xyz * k.w.y; }
    if (k.w.z > 0.0) { p += guide[k.g.z * info.gper].x.xyz * k.w.z; }
    return p;
}
fn rnd(x: f32) -> f32 {
    var p = fract(x * 0.1031);
    p *= p + 33.33;
    p *= p + p;
    return fract(p);
}

@compute @workgroup_size(64)
fn place(@builtin(global_invocation_id) g: vec3<u32>) {
    let i = g.x + g.y * 65535u * 64u;
    if (i >= info.count) { return; }
    let strand = i / info.per;
    let seg_i = i - strand * info.per;
    let k = kid[strand];
    let f = f32(seg_i) * (1.0 / f32(max(info.per - 1u, 1u)));
    let id = f32(k.g.w) * (1.0 / 65535.0);
    let r2 = fract(k.n.w);
    let fine = floor(k.n.w);                // 0 to 3: how fine it is, as at the hairline
    let s = f * k.w.w;                      // metres from the root
    // Short regrowth at the hairline and uneven ends within a lock.
    let fly = step(1.0 - 0.095 * info.flyaways, fract(id * 173.3));
    let trim = (0.13 * r2 * r2 + 0.22 * fine * (1.0 / 3.0) + fly * 0.25) * info.variation;
    let at = f * k.root.w * max(1.0 - trim * (1.0 - gathered(k.g.x, f)), 0.0);
    let long = min(k.w.w * (1.0 / 0.06), 1.0);
    let root = turned(k.root.xyz);
    let n = turned(k.n.xyz);
    let gx_pd = on_pd(k.g.x, at);
    var mid = gx_pd.p * k.w.x;
    var dt = gx_pd.d * k.w.x;
    if (k.w.y > 0.0) {
        let gy_pd = on_pd(k.g.y, at);
        mid += gy_pd.p * k.w.y;
        dt += gy_pd.d * k.w.y;
    }
    if (k.w.z > 0.0) {
        let gz_pd = on_pd(k.g.z, at);
        mid += gz_pd.p * k.w.z;
        dt += gz_pd.d * k.w.z;
    }
    let ga = gathered(k.g.x, at);
    let t = safe_dir(dt, vec3<f32>(0.0, -1.0, 0.0));
    // outwards: from the middle of the head, farther down from the spine
    let v = mid - turned(vec3<f32>(0.0, 0.0, 0.03));
    let round = safe_dir(vec3<f32>(v.x, max(v.y - 0.07, 0.0) + 1e-4, v.z), vec3<f32>(0.0, 1.0, 0.0));
    let away = safe_dir(mix(n, round, smoothstep(0.02, 0.08, s)), n);
    let side = safe_dir(cross(t, away), vec3<f32>(1.0, 0.0, 0.0));
    let up = cross(side, t);
    var p = mid;
    if (ga < 0.999) { p += (root - between0(k)) * (1.0 - ga); }
    let free = smoothstep(0.0, 0.02, s);
    let lock = rnd(f32(k.g.x));
    // hairs that share a first guide close up towards their tips
    if (info.clump > 0.0 && ga < 0.999) {
        p += (gx_pd.p - p) * info.clump * smoothstep(0.1, 1.0, f) * smoothstep(0.010, 0.035, k.w.w) * smoothstep(0.004, min(0.05, k.w.w * 0.6 + 0.005), s) * (1.0 - ga) * (0.75 + 0.25 * r2);
    }
    if (info.tube > 0.0 && ga > 0.001) {
        let a = r2 * 6.2832;
        let t_rad = info.tube * sqrt(id);
        if (info.braid == 1u) {
            // three plump strands weaving over and under, flaring softly into a loose tassel at the very tip
            var q = (side * cos(a) + up * sin(a)) * t_rad;
            let w = s * (6.2832 / 0.056) + floor(fract(id * 31.7) * 3.0) * 2.0944;
            let end_tassel = smoothstep(0.84, 1.0, f);
            let weave = (1.0 - 0.36 * f) * (1.0 - 0.85 * end_tassel);
            let spread = 1.0 + 1.35 * end_tassel;
            q = (q * spread + side * sin(w) * 0.0148 * weave + up * sin(w * 2.0) * 0.0082 * weave);
            p += q * ga;
        } else if (info.clump == 0.0) {
            let b = a + s * 165.0;          // a lock is twisted
            let q = (side * cos(b) + up * sin(b)) * t_rad * (1.0 + 0.16 * sin(s * 700.0 + lock * 40.0)) * (1.0 - 0.48 * smoothstep(0.9, 1.0, f));
            p += q * ga;
        } else {
            p += (side * cos(a) + up * sin(a)) * (t_rad * ga);
        }
    }
    // waves run side by side over a whole head, with gentle lock breakup so ribbons feel silky
    if (info.wave.x > 0.0) {
        let w = s * (6.2832 / info.wave.y) + k.root.x * 22.0 + k.root.z * 16.0 + lock * 0.9;
        let w_amp = info.wave.x * (0.82 + 0.36 * rnd(lock * 43.0)) * smoothstep(0.015, 0.12, s);
        p += (side * sin(w) + up * cos(w) * 0.40) * w_amp;
    }
    // curls coil clump-mates tightly together as glossy helical ringlets instead of exploding into frizz
    if (info.curl.x > 0.0) {
        let freq = (0.90 + 0.22 * lock) * (1.0 + 0.28 * f);
        let phase = lock * 6.2832 + (r2 - 0.5) * 0.28 + (id - 0.5) * 0.22;
        let w = s * (6.2832 / info.curl.y) * freq + phase;
        let c_rad = info.curl.x * (0.78 + 0.46 * rnd(lock * 91.0)) * (1.0 - 0.18 * f) * smoothstep(0.002, 0.025, s) * mix(0.22, 1.0, smoothstep(0.2, 0.5, long));
        let rib = (r2 - 0.5) * 0.0018 * (1.0 - 0.5 * info.clump);
        p += (side * (cos(w) * c_rad + rib) + up * sin(w) * c_rad);
    }
    // no hair is quite straight, and delicate wispy flyaways catch the rim light along the silhouette
    let s1 = sin(f * (7.0 + 9.0 * id) + id * 91.0);
    let s2 = sin(f * (23.0 + 11.0 * fract(id * 7.3)) + id * 47.0);
    p += (side * (s1 * 0.0010 + s2 * 0.00045 + (r2 - 0.5) * 0.0018) + up * (fract(r2 * 7.0) - 0.35) * 0.0014) * free * long * info.frizz;
    if (info.variation > 0.0 && ga < 1.0) {
        let ribbon = sin(s * (28.0 + lock * 22.0) + 6.283 * lock);
        p += (side * ribbon + up * (lock - 0.4)) * 0.006 * info.variation * long * free * (1.0 - ga);
    }
    if (fly > 0.0) {
        p += up * sin(f * 3.14159) * fly * (0.004 + 0.011 * id) * long * (1.0 - ga);
        p += (up * abs(s1) * 0.0055 + side * s2 * 0.0045) * fly * smoothstep(0.15, 0.9, f) * long;
    }
    if (seg_i == 0u) { p = root; }
    out[i * 2u] = vec4<f32>(air.head.xyz + p, f);
    out[i * 2u + 1u] = vec4<f32>(away, id * 0.999 + fine);
}
