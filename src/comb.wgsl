// Hair on the GPU, three steps a frame. `aim`: where the guide hairs would hang if the head stood still (groom.rs). `swing`: the guides move.
// Each is a chain of 16 pieces that cannot stretch, with the weight and the give of hair; head, arms and what is under the hair are in its way.
// `place`: every strand that will be drawn runs between its three guides, with the waves, curls and loose ends of the style. Shadow and
// picture both read the result.
struct Kid { g: vec4<u32>, w: vec4<f32>, root: vec4<f32>, n: vec4<f32> }
struct Info {
    per: u32, kind: u32, width: f32, v0: u32, count: u32, a: u32, b: u32, guides: u32,
    gper: u32, braid: u32, clump: f32, frizz: f32,
    wave: vec2<f32>, curl: vec2<f32>,
    tube: f32, loose: f32, flyaways: f32, variation: f32,
}
// the place the style gives it, the same a frame ago, where it is, speed; what its neighbours see of it: how far it is from its place, speed.
// All seen from the joint of the head: in the room's own measure, everything the strand touches would have run ahead of it within the frame,
// and that holds it back like a gale, the more the faster they run. (now.w: 0 before the first picture. x.w: 2 if it has just appeared.)
struct Guide { now: vec4<f32>, was: vec4<f32>, x: vec4<f32>, v: vec4<f32>, off: vec4<f32>, pace: vec4<f32> }
struct Air {
    time: vec4<f32>,    // seconds since the last frame, steps in it, clock, 1: it stands still
    wind: vec4<f32>,    // breeze, how heavy hair is
    hold: vec4<f32>,    // how firmly the style is kept, number of arms' pieces
    head: vec4<f32>,    // head joint
    turn: vec4<f32>,
    cap: array<vec4<f32>, 8>,   // the arms, in pairs: one end and radius, other end
    mid: vec4<f32>,     // the middle of the skull, from the joint of the head
    moved: vec4<f32>,   // how far the head went
    flow: vec4<f32>,    // the air that comes towards them as they go, m/s; metres gone so far
    trunk: array<vec4<f32>, 4>, // the line through the chest that `rind` is measured from (w 1: there is one) and how it is turned; the same a frame ago
    skull: array<vec4<f32>, 144>, // how far out its skin is, for 24 x 24 directions (an octahedron unfolded; the neck is where the corners meet)
    rind: array<vec4<f32>, 384>,  // neck, shoulders, chest, back and what is worn there: how far out, for 48 directions on 32 heights (rind.rs)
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

fn spun(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}
@compute @workgroup_size(64)
fn aim(@builtin(global_invocation_id) g: vec3<u32>) {
    let i = g.x;
    if (i >= info.guides * info.gper) { return; }
    let p = turned(rest[i].xyz);
    let old = guide[i].now;
    let dp = old.xyz - p;
    // new hair, or a person who jumped: start as the style has it
    if (old.w < 0.5 || dot(dp, dp) > 0.49) {
        guide[i] = Guide(vec4<f32>(p, 1.0), vec4<f32>(p, 1.0), vec4<f32>(p, 2.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
        return;
    }
    // what the hair beside it goes by is written down before anything moves
    guide[i].off = vec4<f32>(guide[i].x.xyz - old.xyz, 0.0);
    guide[i].pace = guide[i].v;
    guide[i].was = old;
    guide[i].now = vec4<f32>(p, 1.0);
}

// how far outside the round piece k of an arm, and the way out
fn round_arm(k: u32, p: vec3<f32>) -> vec4<f32> {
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
    let v = spun(vec4<f32>(-air.turn.xyz, air.turn.w), p) - air.mid.xyz;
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
// and for neck, shoulders and trunk with their clothes, when the line through the chest stands at c, turned by q
fn trunk(p: vec3<f32>, c: vec3<f32>, q: vec4<f32>) -> vec4<f32> {
    let none = vec4<f32>(0.0, 1.0, 0.0, 1.0);
    let v = spun(vec4<f32>(-q.xyz, q.w), p - c);
    let y = (v.y + 0.42) * (31.0 / 0.52);
    if (y < 0.0 || y >= 31.0) { return none; }
    let r = max(length(v.xz), 1.0e-4);
    let a = (atan2(v.x, v.z) * (1.0 / 6.2831853) + 1.0) * 48.0;
    let i = u32(y) * 48u;
    let j = u32(a) % 48u;
    let k = vec4<u32>(i + j, i + (j + 1u) % 48u, i + 48u + j, i + 48u + (j + 1u) % 48u);
    let s = vec4<f32>(air.rind[k.x >> 2u][k.x & 3u], air.rind[k.y >> 2u][k.y & 3u], air.rind[k.z >> 2u][k.z & 3u], air.rind[k.w >> 2u][k.w & 3u]);
    if (min(min(s.x, s.y), min(s.z, s.w)) <= 0.0) { return none; }
    let f = vec2<f32>(fract(a), fract(y));
    let row = mix(s.xz, s.yw, f.x);
    let steep = (row.y - row.x) * (31.0 / 0.52);
    let round = mix(s.y - s.x, s.w - s.z, f.y) * (48.0 / 6.2831853) / max(r, 0.03);
    let l = inverseSqrt(1.0 + steep * steep + round * round);
    let o = v.xz / r;
    return vec4<f32>(spun(q, vec3<f32>(o.x - o.y * round, -steep, o.y + o.x * round) * l), (r - mix(row.x, row.y, f.y)) * l);
}
fn safe_dir(v: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
    let l2 = dot(v, v);
    if (l2 > 1.0e-12) { return v * inverseSqrt(l2); }
    return fallback;
}

const N: u32 = 17u; // points of a guide (GPER in groom.rs)
var<private> x: array<vec3<f32>, 17>;    // where they were at the last step
var<private> p: array<vec3<f32>, 17>;    // where they go
var<private> v: array<vec3<f32>, 17>;
var<private> pull: array<vec3<f32>, 17>; // forces, for a weight of one
var<private> bear: array<vec3<f32>, 17>; // what holds the style up against its own weight
var<private> touch_n: array<vec4<f32>, 17>; // what it lies on: the way out; 1 if it does
var<private> loose: array<f32, 17>;      // 0: tied down
var<private> long: array<f32, 17>;       // of the piece that ends here

// every piece gets its length back at once: a chain pulls as a whole, so it whips and swings as one, and gives nothing away
fn taut() {
    var s: array<vec3<f32>, 17>;
    var c: array<f32, 17>;
    var d: array<f32, 17>;
    for (var j = 1u; j < N; j++) {
        let e = p[j] - p[j - 1u];
        let l = length(e);
        s[j] = e / max(l, 1.0e-6);
        let a = select(0.0, 1.0, loose[j - 1u] > 0.0);
        let b = select(0.0, 1.0, loose[j] > 0.0);
        let off = select(0.0, a * dot(s[j - 1u], s[j]), j > 1u);   // (times -1)
        let m = a + b + off * select(0.0, c[j - 1u], j > 1u);
        if (m < 1.0e-4) { c[j] = 0.0; d[j] = 0.0; continue; }
        // c holds minus the entry above the diagonal, d what is left on the right
        c[j] = 0.0;
        if (j + 1u < N) { let e2 = p[j + 1u] - p[j]; c[j] = -b * dot(s[j], e2 / max(length(e2), 1.0e-6)) / m; }
        d[j] = (l - long[j] + off * select(0.0, d[j - 1u], j > 1u)) / m;
    }
    var below = 0.0;
    var push = array<f32, 18>();
    for (var j = N - 1u; j > 0u; j--) {
        below = d[j] - c[j] * below;
        push[j] = below;
    }
    for (var j = 1u; j < N; j++) {
        if (loose[j] <= 0.0) { continue; }
        p[j] -= s[j] * push[j];
        if (j + 1u < N) { p[j] += s[j + 1u] * push[j + 1u]; }
    }
}

@compute @workgroup_size(32)
fn swing(@builtin(global_invocation_id) g: vec3<u32>) {
    if (g.x >= info.guides || info.gper != N) { return; }
    let o = g.x * N;
    let fresh = guide[o].x.w > 1.5;
    if (air.time.w > 0.5) {
        for (var j = 0u; j < N; j++) { guide[o + j].x = guide[o + j].now; guide[o + j].v = vec4<f32>(0.0); }
        return;
    }
    if (!fresh && air.time.x <= 0.0) { return; }
    // hair that has just appeared comes to rest first, unseen
    let steps = select(u32(air.time.y), 200u, fresh);
    let h = select(air.time.x / air.time.y, 1.0 / 120.0, fresh);
    let inv_h = 1.0 / h;
    let inv_dt = select(1.0 / max(air.time.x, 1.0e-4), 0.0, fresh);
    let tail = info.tube > 0.0 && info.braid == 0u;
    let bound = info.tube > 0.0;
    var len = 0.0;
    loose[0] = 0.0;
    x[0] = guide[o].x.xyz;
    for (var j = 1u; j < N; j++) {
        long[j] = max(distance(rest[o + j].xyz, rest[o + j - 1u].xyz), 1.0e-5);
        len += long[j];
        let f = fract(rest[o + j].w);
        loose[j] = select(f, 0.0, f < 0.004);
        x[j] = guide[o + j].x.xyz;
        v[j] = guide[o + j].v.xyz;
    }
    len = max(len, 0.004);
    // The style hangs the way hair does on an upright head: what each piece carries there, and what is left over is what the style itself
    // (roots, the head under it, the hair under it) has to bear. That turns with the head; the weight does not, so a head that tilts lets it fall
    let down = turned(vec3<f32>(0.0, -9.81, 0.0));
    var carry = vec3<f32>(0.0);
    for (var j = N - 1u; j > 0u; j--) {
        let d = (guide[o + j].now.xyz - guide[o + j - 1u].now.xyz) / long[j];
        let all = down + carry;
        let t = d * max(dot(all, d), 0.0);
        bear[j] = t - all;
        carry = t;
    }
    // the head speeds up or stops: the hair stays behind or runs on
    let before = guide[o].v.xyz;
    var ride = vec3<f32>(0.0);
    var jolt = vec3<f32>(0.0);
    if (!fresh) {
        ride = mix(before, air.moved.xyz * inv_dt, 1.0 - exp(-air.time.x * 30.0));
        jolt = (before - ride) * inv_dt;
        jolt *= min(1.0, 45.0 / max(length(jolt), 1.0e-3));
    }
    let by = vec4<u32>(rest[info.guides * N + g.x]) * N;
    let heavy = vec3<f32>(0.0, -9.81 * air.wind.w, 0.0);
    let hold = air.hold.x;
    // how stiff a lock is: a braid or curls keep their line, straight hair bends round everything
    let give = hold * select(select(15.0, 22.0, info.curl.x > 0.0 || tail), 34.0, info.braid == 1u);
    let crowd = select(vec2<f32>(8.0, 9.0), vec2<f32>(16.0, 14.0), bound); // how much it goes with the hair beside it: speed, place
    let aside = vec3<f32>(air.flow.z, 0.0, -air.flow.x) * 0.24;
    let fast = length(air.flow.xyz);
    let arms = min(u32(air.hold.y), 4u);
    // hair has a thickness where it lies: some of it lies on the rest
    let thick = 0.005 + 0.9 * info.tube + 0.5 * (info.wave.x + info.curl.x) + select(0.011 * fract(f32(g.x) * 0.6180340), 0.0, bound);
    let there = air.trunk[0].w > 0.5;
    for (var s = 0u; s < steps; s++) {
        let k = select(f32(s + 1u) / f32(steps), 1.0, fresh);
        // the trunk on its way through the frame, and how it moves
        let tc = mix(air.trunk[2].xyz, air.trunk[0].xyz, k);
        let tq = normalize(mix(air.trunk[3], air.trunk[1], k));
        p[0] = mix(guide[o].was.xyz, guide[o].now.xyz, k);
        v[0] = (guide[o].now.xyz - guide[o].was.xyz) * inv_dt;
        for (var j = 0u; j < N; j++) { pull[j] = vec3<f32>(0.0); }
        // it remembers its line: every piece wants to go on from the one before it as it did when it was combed
        for (var j = 2u; j < N; j++) {
            let r0 = (guide[o + j - 1u].now.xyz - guide[o + j - 2u].now.xyz) / long[j - 1u];
            let r1 = guide[o + j].now.xyz - guide[o + j - 1u].now.xyz;
            let u0 = safe_dir(x[j - 1u] - x[j - 2u], r0);
            let w = cross(r0, u0);
            let c = max(dot(r0, u0), -0.9);
            let e = (x[j] - x[j - 1u] - (r1 + cross(w, r1) + cross(w, cross(w, r1)) / (1.0 + c))) * (give * give);
            pull[j] -= e;
            pull[j - 1u] += e * 2.0;
            pull[j - 2u] -= e;
        }
        for (var j = 1u; j < N; j++) {
            let i = o + j;
            let to = mix(guide[i].was.xyz, guide[i].now.xyz, k);
            touch_n[j] = vec4<f32>(0.0);
            if (loose[j] <= 0.0) { p[j] = to; v[j] = (guide[i].now.xyz - guide[i].was.xyz) * inv_dt; continue; }
            let f = loose[j];
            let to_v = (guide[i].now.xyz - guide[i].was.xyz) * inv_dt;
            let u = safe_dir(x[j] - x[j - 1u], vec3<f32>(0.0, -1.0, 0.0));
            var a = heavy + bear[j] + jolt * f32(!fresh) + pull[j];
            // Air pushes across a thread far more than along it, with the square of the speed. Behind the head it goes in eddies that run down
            // the hair; close to the head there is little of it
            var blow = air.wind.xyz * (0.6 + 0.4 * sin(air.time.z * 2.3 + dot(to, vec3<f32>(9.0, 4.0, 7.0)))) * 0.5;
            if (fast > 1.0e-3) {
                let eddy = air.flow.w * 4.3 - f32(j) * 0.21 + dot(to, vec3<f32>(11.0, 5.0, 8.0));
                blow += air.flow.xyz * (1.0 + 0.22 * sin(eddy * 0.7 + 1.3)) + aside * sin(eddy) + vec3<f32>(0.0, 0.17 * fast * sin(eddy * 1.3), 0.0);
            }
            blow = blow * mix(0.3, 1.0, f) - v[j];
            blow -= u * (0.7 * dot(blow, u));
            a += blow * min(0.8 + 0.19 * length(blow), 5.0);
            // the hair beside it takes it along
            let gone = (guide[by.x + j].off.xyz + guide[by.y + j].off.xyz + guide[by.z + j].off.xyz + guide[by.w + j].off.xyz) * 0.25;
            let pace = (guide[by.x + j].pace.xyz + guide[by.y + j].pace.xyz + guide[by.z + j].pace.xyz + guide[by.w + j].pace.xyz) * 0.25;
            if (!fresh) { a += (pace - v[j]) * crowd.x + (gone - (x[j] - to)) * (crowd.y * crowd.y); }
            // near the head the style is kept, short hair altogether; the ends of long hair hardly know of it
            let firm = max(1.0 - 2.0 * f, 0.0);
            let w = hold * (0.9 + 0.40 / len * (1.0 - 0.6 * f) + 55.0 * firm * firm * firm);
            let calm = select(1.1, 5.0, fresh) + 1.3 * w * min(w * 0.12, 1.0);
            v[j] = (v[j] + h * (a + (to - x[j]) * (w * w) + to_v * calm)) / (1.0 + h * calm + h * h * w * w);
        }
        // no kinks run up and down a lock: it rubs on itself
        let rub = 1.0 - exp(-h * 16.0);
        for (var j = 1u; j + 1u < N; j++) {
            if (loose[j] > 0.0) { v[j] = mix(v[j], (v[j - 1u] + v[j + 1u]) * 0.5, rub); }
        }
        for (var j = 1u; j < N; j++) {
            if (loose[j] <= 0.0) { continue; }
            v[j] *= min(1.0, 14.0 / max(length(v[j]), 1.0e-3));
            p[j] = x[j] + v[j] * h;
        }
        taut();
        for (var j = 1u; j < N; j++) {
            if (loose[j] <= 0.0) { continue; }
            let i = o + j;
            var q = p[j];
            if (there) {
                let on = trunk(q, tc, tq);
                // (what is combed close to the neck lies as close as that)
                let close = min(thick, max(trunk(guide[i].now.xyz, tc, tq).w, 0.003) + thick * smoothstep(0.10, 0.25, loose[j]));
                if (on.w < close) {
                    let deep = min(close - on.w, select(0.02, 0.004, fresh));
                    q += on.xyz * deep;
                    // it goes along with what it lies on, and slides only when pulled hard enough
                    let wo = spun(vec4<f32>(-tq.xyz, tq.w), q - tc);
                    let under = (air.trunk[0].xyz + spun(air.trunk[1], wo) - air.trunk[2].xyz - spun(air.trunk[3], wo)) * (inv_dt * h);
                    var slip = q - x[j] - under;
                    slip -= on.xyz * dot(slip, on.xyz);
                    let far = length(slip);
                    q -= slip * min(0.35 * deep / max(far, 1.0e-7), 1.0);
                    touch_n[j] = vec4<f32>(on.xyz, 1.0);
                }
            }
            for (var c = 0u; c < arms; c++) {
                let r = round_arm(c, q);
                if (r.w < thick) { q += r.xyz * min(thick - r.w, 0.02); touch_n[j] = vec4<f32>(r.xyz, 1.0); }
            }
            // on the head it slides over the skin, as high above it as it lies there at rest
            let on_head = skull(q);
            if (on_head.w < 0.012) {
                let high = min(skull(guide[i].now.xyz).w, 0.012);
                if (high > on_head.w) { q += on_head.xyz * (high - on_head.w); touch_n[j] = vec4<f32>(on_head.xyz, 1.0); }
            }
            p[j] = q;
        }
        // what was pushed aside pulls on the rest; then the lengths to the hair's breadth
        taut();
        for (var j = 1u; j < N; j++) {
            if (loose[j] <= 0.0) { x[j] = p[j]; continue; }
            p[j] = p[j - 1u] + safe_dir(p[j] - p[j - 1u], vec3<f32>(0.0, -1.0, 0.0)) * long[j];
            var w = (p[j] - x[j]) * inv_h;
            // being pushed out of something is no swing
            if (touch_n[j].w > 0.5) { w -= touch_n[j].xyz * max(dot(w - v[0], touch_n[j].xyz), 0.0); }
            v[j] = w;
            x[j] = p[j];
        }
        x[0] = p[0];
    }
    guide[o].x = vec4<f32>(p[0], 1.0);
    guide[o].v = vec4<f32>(ride, 0.0);
    for (var j = 1u; j < N; j++) {
        guide[o + j].x = vec4<f32>(x[j], 1.0);
        guide[o + j].v = vec4<f32>(select(v[j], vec3<f32>(0.0), fresh), 0.0);
        if (fresh) { guide[o + j].off = vec4<f32>(x[j] - guide[o + j].now.xyz, 0.0); }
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
    if (air.trunk[0].w > 0.5 && s > 0.05 && ga < 0.5) {
        let on = trunk(p, air.trunk[0].xyz, air.trunk[1]);
        let least = 0.0015 + 0.003 * r2;
        if (on.w < least) { p += on.xyz * min(least - on.w, 0.03); }
    }
    if (seg_i == 0u) { p = root; }
    out[i * 2u] = vec4<f32>(air.head.xyz + p, f);
    out[i * 2u + 1u] = vec4<f32>(away, id * 0.999 + fine);
}
