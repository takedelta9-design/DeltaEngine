// The cloth solver on the card (gpu.rs runs it). Once a picture: which triangles of the body and of the cloth every point could meet.
// Then small steps: move, hold to the pattern (threads, askew, bending), the leash, itself, the skin and the floor. At the end the
// points are written straight into what is drawn.

struct Params {
    a: vec4<f32>,         // small step (s), picture (s), stretch, shear
    b: vec4<f32>,         // bend, friction, air, calm
    c: vec4<f32>,         // density, floor, friction on the skin, the most speed while it is put on (0: it is on)
    n: vec4<u32>,         // points, triangles, body points, small steps
    block_at: vec4<f32>,  // xyz, there is one
    block_way: vec4<f32>, // xyz, half width
    span: vec4<f32>,      // from, to, 1: it is being put on (it gives where it is tight, and does not slip), -
    grid_lo: vec4<f32>,   // xyz, cell
    grid: vec4<u32>,      // cells x y z, body triangles
    colour: vec4<f32>,    // rgb, what it shines like
    along: vec4<f32>,     // how far the whole person went in this picture: the cells go along with them. w 1: the body carries the cloth, the cells hold the skin only where it is now
}
struct Point {
    x: vec3<f32>,
    w: f32,    // 1 / kg, 0: held
    v: vec3<f32>,
    far: f32,  // the leash
    q: vec3<f32>, // where it was a small step ago
    held: u32, // the pinned point of the leash
    pin: u32,  // which pin holds it
    grip: u32, // 1: elastic, it holds on to the skin
    high: f32, // the height it was drawn at: elastic stays there while it is put on
    order: u32, // what lies over what (Cloth::order)
}
struct Tri {
    v: vec3<u32>,
    area: f32,
    m: vec4<f32>,
    k: vec4<f32>, // stretch, shear, how much the air holds it, -
}
struct Hinge {
    v: vec4<u32>,
    k: vec4<f32>,
    area: f32,
    bend: f32,
    fold: f32, // a crease: how far it is folded, radians. 0: flat
    r2: f32,
}
// what is drawn (dress.rs)
struct Spot {
    v: vec3<u32>,
    w1: f32,
    off: vec3<f32>,
    w2: f32,
    out: vec3<f32>,
    m0: f32,
    colour: vec3<f32>,
    made: f32,
    m1: f32,
    flat_: f32, // 1: it faces as its triangle does
    r0: f32,
    r1: f32,
}

@group(0) @binding(0) var<uniform> u: Params;
@group(0) @binding(1) var<storage, read_write> pts: array<Point>;
@group(0) @binding(2) var<storage, read> tris: array<Tri>;     // one colour of them: no two share a point
@group(0) @binding(3) var<storage, read> hinges: array<Hinge>; // the same
@group(0) @binding(4) var<storage, read> topo: array<u32>;     // per point 48 near points and 16 triangles of its own; then every triangle
@group(0) @binding(5) var<storage, read> body: array<vec4<f32>>; // points a picture ago, now, their ways out; pins a picture ago, now
@group(0) @binding(6) var<storage, read> bgrid: array<u32>;    // body triangles (3 each), where each cell begins, what is in the cells
@group(0) @binding(7) var<storage, read_write> work: array<u32>; // [0] which small step; per point 8 body triangles, 8 of the cloth, a push
@group(0) @binding(8) var<storage, read_write> hash: array<atomic<u32>>; // cloth triangles by place: 16384 cells of 96 (the first counts)
@group(0) @binding(9) var<storage, read_write> vout: array<f32>; // drawn: place, way out, colour, shine
@group(0) @binding(10) var<storage, read_write> vold: array<f32>; // the place a picture ago
// Where the body carries every point: a picture ago and how far from there it may be (0: it is not carried), now and how firmly it goes along.
// Of what is not carried yet: nothing, and which way is away from the body
@group(0) @binding(11) var<storage, read> carried: array<vec4<f32>>;
@group(0) @binding(12) var<storage, read> spots: array<Spot>;

const NONE: u32 = 0xffffffffu;
const SKIN: f32 = 0.006;  // how far cloth lies off the skin
const THICK: f32 = 0.005; // how close two layers come
const GENTLE: f32 = 0.6;  // m/s of one layer past another
const GIVE: f32 = 0.004;  // pushed together it gives: it folds instead
const CREASE: f32 = 0.02; // N m a radian, for every metre of crease
const OVER: f32 = 0.004;  // what is worn over something else lies this much further off the skin
const RING: u32 = 48u;
const STRIDE: u32 = 64u;
const CELL: f32 = 0.025;
const BUCKETS: u32 = 16384u;
const SLOTS: u32 = 96u;

// the nearest place of a triangle, as shares of its corners (Ericson, Real-Time Collision Detection 5.1.5)
fn closest(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if (d1 <= 0.0 && d2 <= 0.0) { return vec3<f32>(1.0, 0.0, 0.0); }
    let bp = p - b;
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if (d3 >= 0.0 && d4 <= d3) { return vec3<f32>(0.0, 1.0, 0.0); }
    let vc = d1 * d4 - d3 * d2;
    if (vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0) {
        let v = d1 / (d1 - d3);
        return vec3<f32>(1.0 - v, v, 0.0);
    }
    let cp = p - c;
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if (d6 >= 0.0 && d5 <= d6) { return vec3<f32>(0.0, 0.0, 1.0); }
    let vb = d5 * d2 - d1 * d6;
    if (vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0) {
        let w = d2 / (d2 - d6);
        return vec3<f32>(1.0 - w, 0.0, w);
    }
    let va = d3 * d6 - d5 * d4;
    if (va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0) {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return vec3<f32>(0.0, 1.0 - w, w);
    }
    let k = 1.0 / max(va + vb + vc, 1e-20);
    let v = vb * k;
    let w = vc * k;
    return vec3<f32>(1.0 - v - w, v, w);
}
fn body_at(v: u32, t: f32) -> vec3<f32> {
    return mix(body[v].xyz, body[u.n.z + v].xyz, t);
}
// how far the body carries a point in one picture
fn taken(i: u32) -> vec3<f32> {
    let was = carried[i * 2u];
    let to = carried[i * 2u + 1u];
    return select(vec3<f32>(0.0), (to.xyz - was.xyz) * to.w, was.w > 0.0);
}
fn corner(t: u32) -> vec3<u32> {
    return vec3<u32>(bgrid[t * 3u], bgrid[t * 3u + 1u], bgrid[t * 3u + 2u]);
}
fn own(t: u32) -> vec3<u32> {
    let at = u.n.x * STRIDE + t * 3u;
    return vec3<u32>(topo[at], topo[at + 1u], topo[at + 2u]);
}

// ---------------------------------------------------------------- once a picture
// for every point, the eight triangles of the body it could meet before the next picture
@compute @workgroup_size(64)
fn find_body(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= u.n.x) { return; }
    var best: array<u32, 8>;
    var far: array<f32, 8>;
    for (var k = 0u; k < 8u; k++) {
        best[k] = NONE;
        far[k] = 1e9;
    }
    let ahead = pts[i].v * u.a.y + taken(i);
    // (what is carried and already inside is looked for further away: it has to find the way out)
    // (running, everything goes far, but skin and cloth go together: only how they move past each other counts)
    let past = ahead - u.along.xyz;
    // (what is carried stays beside the same skin: it is enough to look where both end up, as far round as it moves of its own)
    let on = u.along.w > 0.5;
    let lag = length(pts[i].v) * u.a.y + length(carried[i * 2u + 1u].xyz - carried[i * 2u].xyz) * (1.0 - carried[i * 2u + 1u].w);
    let reach = select(0.03 + min(length(past), 0.04), 0.04 + min(lag, 0.04), on);
    let mid = pts[i].x + past * select(0.5, 1.0, on);
    let begin = pts[i].x + select(vec3<f32>(0.0), past, on);
    let dim = vec3<i32>(u.grid.xyz);
    let lo = vec3<i32>(floor((mid - reach - u.grid_lo.xyz) / u.grid_lo.w));
    let hi = vec3<i32>(floor((mid + reach - u.grid_lo.xyz) / u.grid_lo.w));
    let starts = u.grid.w * 3u;
    let items = starts + u.grid.x * u.grid.y * u.grid.z + 1u;
    for (var z = max(lo.z, 0); z <= min(hi.z, dim.z - 1); z++) {
        for (var y = max(lo.y, 0); y <= min(hi.y, dim.y - 1); y++) {
            for (var x = max(lo.x, 0); x <= min(hi.x, dim.x - 1); x++) {
                let c = u32((z * dim.y + y) * dim.x + x);
                for (var e = bgrid[starts + c]; e < bgrid[starts + c + 1u]; e++) {
                    let t = bgrid[items + e];
                    let v = corner(t);
                    let first = select(0.0, 1.0, on);
                    let a0 = body_at(v.x, first) - u.along.xyz * first;
                    let b0 = body_at(v.y, first) - u.along.xyz * first;
                    let c0 = body_at(v.z, first) - u.along.xyz * first;
                    let a1 = body_at(v.x, 1.0) - u.along.xyz;
                    let b1 = body_at(v.y, 1.0) - u.along.xyz;
                    let c1 = body_at(v.z, 1.0) - u.along.xyz;
                    let tlo = min(min(min(a0, b0), c0), min(min(a1, b1), c1));
                    let thi = max(max(max(a0, b0), c0), max(max(a1, b1), c1));
                    // it is in many cells: looked at in the first of them only. (A hair late, so that rounding never loses one)
                    let begins = max(vec3<i32>(floor((tlo + 2.0e-5 - u.grid_lo.xyz) / u.grid_lo.w)), lo);
                    if (any(vec3<i32>(x, y, z) > begins)) { continue; }
                    // the boxes both pass through are too far apart
                    let apart = max(max(tlo - max(begin, pts[i].x + past), min(begin, pts[i].x + past) - thi), vec3<f32>(0.0));
                    if (dot(apart, apart) >= min(reach * reach, far[7])) { continue; }
                    var seen = false;
                    for (var k = 0u; k < 8u; k++) {
                        if (best[k] == t) { seen = true; }
                    }
                    if (seen) { continue; }
                    // how near they come anywhere on the way: a running leg goes further in a picture than the reach
                    var d = 1e9;
                    for (var j = select(0u, 2u, on); j < 3u; j++) {
                        let at = f32(j) * 0.5;
                        let a = body_at(v.x, at);
                        let b = body_at(v.y, at);
                        let cc = body_at(v.z, at);
                        let there = pts[i].x + ahead * at;
                        let s = closest(there, a, b, cc);
                        let to = a * s.x + b * s.y + cc * s.z - there;
                        d = min(d, dot(to, to));
                    }
                    if (d >= reach * reach || d >= far[7]) { continue; }
                    var tt = t;
                    for (var k = 0u; k < 8u; k++) {
                        if (d < far[k]) {
                            let od = far[k];
                            let ot = best[k];
                            far[k] = d;
                            best[k] = tt;
                            d = od;
                            tt = ot;
                        }
                    }
                }
            }
        }
    }
    for (var k = 0u; k < 8u; k++) {
        work[16u + i * 8u + k] = best[k];
    }
}
fn bucket(c: vec3<i32>) -> u32 {
    let h = (u32(c.x) * 73856093u) ^ (u32(c.y) * 19349663u) ^ (u32(c.z) * 83492791u);
    return h % BUCKETS;
}
@compute @workgroup_size(64)
fn insert_tris(@builtin(global_invocation_id) id: vec3<u32>) {
    let t = id.x;
    if (t >= u.n.y) { return; }
    let v = own(t);
    let a = pts[v.x].x;
    let b = pts[v.y].x;
    let c = pts[v.z].x;
    let pad = vec3<f32>(THICK + 0.008);
    let lo = vec3<i32>(floor((min(a, min(b, c)) - pad) / CELL));
    let hi = min(vec3<i32>(floor((max(a, max(b, c)) + pad) / CELL)), lo + vec3<i32>(3));
    for (var z = lo.z; z <= hi.z; z++) {
        for (var y = lo.y; y <= hi.y; y++) {
            for (var x = lo.x; x <= hi.x; x++) {
                let at = bucket(vec3<i32>(x, y, z)) * SLOTS;
                let n = atomicAdd(&hash[at], 1u);
                if (n < SLOTS - 1u) {
                    atomicStore(&hash[at + 1u + n], t);
                }
            }
        }
    }
}
fn rank(i: u32) -> u32 { return pts[i].order; }
// for every point, the triangles of the cloth it could meet, and on which side of each it is now (the top bit)
@compute @workgroup_size(64)
fn find_self(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= u.n.x) { return; }
    var best: array<u32, 8>;
    var far: array<f32, 8>;
    for (var k = 0u; k < 8u; k++) {
        best[k] = NONE;
        far[k] = 1e9;
    }
    let p = pts[i].x;
    let at = bucket(vec3<i32>(floor(p / CELL))) * SLOTS;
    let n = min(atomicLoad(&hash[at]), SLOTS - 1u);
    for (var e = 0u; e < n; e++) {
        let t = atomicLoad(&hash[at + 1u + e]);
        let v = own(t);
        var near = false;
        for (var k = 0u; k < RING; k++) {
            let q = topo[i * STRIDE + k];
            if (q == NONE) { break; }
            if (q == v.x || q == v.y || q == v.z) {
                near = true;
                break;
            }
        }
        if (near) { continue; }
        // (a band pulled tight lies in one layer: its threads are close, they do not push each other about)
        if ((pts[i].grip & pts[v.x].grip & pts[v.y].grip & pts[v.z].grip) == 1u && rank(i) / 64u == rank(v.x) / 64u) { continue; }
        var seen = false;
        for (var k = 0u; k < 8u; k++) {
            if (best[k] != NONE && (best[k] & 0x7fffffffu) == t) { seen = true; }
        }
        if (seen) { continue; }
        let a = pts[v.x].x;
        let b = pts[v.y].x;
        let c = pts[v.z].x;
        let s = closest(p, a, b, c);
        let to = p - (a * s.x + b * s.y + c * s.z);
        var d = dot(to, to);
        let reach = THICK + min(length(pts[i].v - pts[v.x].v) * u.a.y, 0.008);
        if (d >= reach * reach || d >= far[7]) { continue; }
        var tt = t;
        var over = dot(to, cross(b - a, c - a));
        // What the body carries knows how it lay when it was put on. Layers that lay close then belong on the sides they had: a bit that was
        // turned inside out in a run finds its way back instead of being held there
        if (carried[i * 2u].w > 0.0) {
            let ha = carried[v.x * 2u + 1u].xyz;
            let hb = carried[v.y * 2u + 1u].xyz;
            let hc = carried[v.z * 2u + 1u].xyz;
            let hp = carried[i * 2u + 1u].xyz;
            let hs = closest(hp, ha, hb, hc);
            let ht = hp - (ha * hs.x + hb * hs.y + hc * hs.z);
            if (dot(ht, ht) < 0.02 * 0.02) { over = dot(ht, cross(hb - ha, hc - ha)); }
        }
        // While it is put on: what is worn over something else, or lies on top in a pleat, goes further from the body
        else {
            let more = f32(rank(i)) - f32(rank(v.x) + rank(v.y) + rank(v.z)) / 3.0;
            let its = cross(b - a, c - a);
            let away = dot(carried[i * 2u + 1u].xyz, its);
            if (abs(more) > 0.9 && abs(away) > 0.25 * length(its)) { over = more * away; }
        }
        if (over < 0.0) { tt = t | 0x80000000u; }
        for (var k = 0u; k < 8u; k++) {
            if (d < far[k]) {
                let od = far[k];
                let ot = best[k];
                far[k] = d;
                best[k] = tt;
                d = od;
                tt = ot;
            }
        }
    }
    for (var k = 0u; k < 8u; k++) {
        work[16u + u.n.x * 8u + i * 8u + k] = best[k];
    }
}

// ---------------------------------------------------------------- every small step
@compute @workgroup_size(1)
fn tick() {
    work[0] += 1u;
}
fn now() -> f32 { // how far between the two pictures
    return f32(work[0]) / f32(u.n.w);
}
@compute @workgroup_size(64)
fn predict(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= u.n.x) { return; }
    let h = u.a.x;
    var p = pts[i];
    p.q = p.x;
    if (p.w > 0.0) {
        p.v.y -= 9.81 * h * select(1.0, 0.1, u.c.w > 0.0);
        // the body takes it along; its own movement is only what it does besides
        p.q += taken(i) / f32(u.n.w);
        p.x = p.q + p.v * h;
    } else {
        let at = u.n.z * 3u + p.pin;
        let pins = (arrayLength(&body) - u.n.z * 3u) / 2u;
        p.x = mix(body[at].xyz, body[at + pins].xyz, now());
    }
    pts[i] = p;
}
// warp, weft and askew, from the flat pattern. Cloth holds hard when pulled and gives when pushed: there it folds. And the air
@compute @workgroup_size(64)
fn weave(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&tris)) { return; }
    let t = tris[id.x];
    let h = u.a.x;
    let v = t.v;
    var x0 = pts[v.x].x;
    var x1 = pts[v.y].x;
    var x2 = pts[v.z].x;
    let w = vec3<f32>(pts[v.x].w, pts[v.y].w, pts[v.z].w);
    for (var axis = 0u; axis < 2u; axis++) {
        let ka = select(t.m.y, t.m.x, axis == 0u);
        let kc = select(t.m.w, t.m.z, axis == 0u);
        let dir = (x1 - x0) * ka + (x2 - x0) * kc;
        let len = length(dir);
        if (len < 1e-9) { continue; }
        let stiff = select(t.k.x * GIVE, t.k.x * select(1.0, 0.05, u.span.z > 0.5 && len > 1.01), len > 1.0);
        let g = dir / len;
        let g1 = g * ka;
        let g2 = g * kc;
        let g0 = -g1 - g2;
        let sum = w.x * dot(g0, g0) + w.y * dot(g1, g1) + w.z * dot(g2, g2);
        let l = -(len - 1.0) / (sum + 1.0 / (stiff * t.area * h * h));
        x0 += g0 * (w.x * l);
        x1 += g1 * (w.y * l);
        x2 += g2 * (w.z * l);
    }
    let e1 = x1 - x0;
    let e2 = x2 - x0;
    let uu = e1 * t.m.x + e2 * t.m.z;
    let vv = e1 * t.m.y + e2 * t.m.w;
    let g1 = vv * t.m.x + uu * t.m.y;
    let g2 = vv * t.m.z + uu * t.m.w;
    let g0 = -g1 - g2;
    let sum = w.x * dot(g0, g0) + w.y * dot(g1, g1) + w.z * dot(g2, g2);
    let l = -dot(uu, vv) / (sum + 1.0 / (t.k.y * t.area * h * h));
    x0 += g0 * (w.x * l);
    x1 += g1 * (w.y * l);
    x2 += g2 * (w.z * l);
    pts[v.x].x = x0;
    pts[v.y].x = x1;
    pts[v.z].x = x2;
    // (the air that has to get out of the way as well: what makes light cloth float)
    let n = cross(x1 - x0, x2 - x0);
    if (dot(n, n) < 1e-16) { return; }
    let nn = normalize(n);
    let across = dot((pts[v.x].v + pts[v.y].v + pts[v.z].v) / 3.0, nn);
    let k = 0.6 * t.k.z * (abs(across) + 0.35) * h;
    let dv = nn * (-across * k / (1.0 + k));
    if (w.x > 0.0) { pts[v.x].v += dv; }
    if (w.y > 0.0) { pts[v.y].v += dv; }
    if (w.z > 0.0) { pts[v.z].v += dv; }
}
@compute @workgroup_size(64)
fn bend(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&hinges)) { return; }
    let q = hinges[id.x];
    let h = u.a.x;
    let x0 = pts[q.v.x].x;
    let x1 = pts[q.v.y].x;
    let x2 = pts[q.v.z].x;
    let x3 = pts[q.v.w].x;
    let w = vec4<f32>(pts[q.v.x].w, pts[q.v.y].w, pts[q.v.z].w, pts[q.v.w].w);
    if (q.fold != 0.0) {
        // ironed in: it wants to be folded that far
        let e = x1 - x0;
        let n0 = cross(e, x2 - x0);
        let n1 = cross(x3 - x0, e);
        let ee = dot(e, e);
        let nn0 = dot(n0, n0);
        let nn1 = dot(n1, n1);
        if (ee < 1e-10 || nn0 < 1e-14 || nn1 < 1e-14) { return; }
        let le = sqrt(ee);
        let is = atan2(dot(cross(n0, n1), e) / le, dot(n0, n1));
        // (past flat on itself it comes back the way it went)
        var off = is - q.fold;
        if (off > 4.2) { off -= 6.2831853; }
        if (off < -4.2) { off += 6.2831853; }
        off = clamp(off, -0.35, 0.35);
        // how the angle changes with every point; the free corners outwards make it less
        let g2 = -n0 * (le / nn0);
        let g3 = -n1 * (le / nn1);
        let g0 = -g2 * (dot(x1 - x2, e) / ee) - g3 * (dot(x1 - x3, e) / ee);
        let g1 = -g2 * (dot(x2 - x0, e) / ee) - g3 * (dot(x3 - x0, e) / ee);
        let sum = w.x * dot(g0, g0) + w.y * dot(g1, g1) + w.z * dot(g2, g2) + w.w * dot(g3, g3);
        // (further than that it does not go at all, or it would pass through itself)
        let l = -off / (sum + select(1.0 / (CREASE * le * h * h), 0.0, off * q.fold > 0.0 && abs(q.fold) > 2.0));
        pts[q.v.x].x = x0 + g0 * (l * w.x);
        pts[q.v.y].x = x1 + g1 * (l * w.y);
        pts[q.v.z].x = x2 + g2 * (l * w.z);
        pts[q.v.w].x = x3 + g3 * (l * w.w);
        return;
    }
    let c = x0 * q.k.x + x1 * q.k.y + x2 * q.k.z + x3 * q.k.w;
    let sum = dot(w * q.k, q.k);
    let l = -c / (sum + q.area / (3.0 * q.bend * h * h));
    pts[q.v.x].x = x0 + l * (w.x * q.k.x);
    pts[q.v.y].x = x1 + l * (w.y * q.k.y);
    pts[q.v.z].x = x2 + l * (w.z * q.k.z);
    pts[q.v.w].x = x3 + l * (w.w * q.k.w);
}
@compute @workgroup_size(64)
fn leash(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= u.n.x || pts[i].held == NONE || pts[i].w == 0.0) { return; }
    let a = pts[pts[i].held].x;
    let d = pts[i].x - a;
    let l = length(d);
    if (l > pts[i].far) {
        pts[i].x = a + d * (pts[i].far / l);
    }
}
// itself: every point is moved off the triangles it came near, to the side it was on. (Its own share only: the others' points do theirs)
@compute @workgroup_size(64)
fn layers(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= u.n.x) { return; }
    var push = vec3<f32>(0.0);
    var n_ = 0.0;
    let p = pts[i];
    if (p.w > 0.0) {
        for (var k = 0u; k < 8u; k++) {
            let e = work[16u + u.n.x * 8u + i * 8u + k];
            if (e == NONE) { break; }
            let v = own(e & 0x7fffffffu);
            let a = pts[v.x].x;
            let b = pts[v.y].x;
            let c = pts[v.z].x;
            let s = closest(p.x, a, b, c);
            let face = cross(b - a, c - a);
            let n = face / max(length(face), 1e-12) * select(1.0, -1.0, (e & 0x80000000u) != 0u);
            let to = p.x - (a * s.x + b * s.y + c * s.z);
            let d = dot(to, n);
            let beside = to - n * d;
            if (d >= THICK || d < -0.012 || dot(beside, beside) > 0.003 * 0.003) { continue; }
            // the two slide on each other with some grip
            let went = (p.x - p.q) - ((a - pts[v.x].q) * s.x + (b - pts[v.y].q) * s.y + (c - pts[v.z].q) * s.z);
            // Layers meeting gently rest on each other. Ones flung through each other are let through: held on the side they were seen,
            // a half crossed fold is pulled both ways and ties itself into a knot that never comes undone
            if (length(went) > GENTLE * u.a.x) { continue; }
            let slid = went - n * dot(went, n);
            let grip = min(u.b.y * (THICK - d) / max(length(slid), 1e-9), 1.0) * 0.5;
            // no harder than stops them coming together, and a little: a push all at once becomes speed, and the cloth jumps
            push += n * min((THICK - d) * 0.6, max(-dot(went, n), 0.0) + 0.0002) - slid * grip * 0.5;
            n_ += 1.0;
        }
    }
    let at = 16u + u.n.x * 16u + i * 3u;
    push /= max(n_, 1.0);
    work[at] = bitcast<u32>(push.x);
    work[at + 1u] = bitcast<u32>(push.y);
    work[at + 2u] = bitcast<u32>(push.z);
}
// the push from itself, the skin, the floor; and how fast it goes now
@compute @workgroup_size(64)
fn settle(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= u.n.x) { return; }
    var p = pts[i];
    let h = u.a.x;
    if (p.w > 0.0) {
        let at = 16u + u.n.x * 16u + i * 3u;
        p.x += vec3<f32>(bitcast<f32>(work[at]), bitcast<f32>(work[at + 1u]), bitcast<f32>(work[at + 2u]));
        // being put on: seams that are far apart come together calmly, however hard the threads pull
        if (u.c.w > 0.0) {
            let went = p.x - p.q;
            let l = length(went);
            if (l > u.c.w * h) {
                p.x = p.q + went * (u.c.w * h / l);
            }
            // (it is held where it was drawn: something tight would slip off upwards before there is any grip)
            let lift = min(p.high - p.x.y, 0.0) * (1.0 - exp(-h * 90.0));
            p.x.y += lift;
            p.q.y += lift;
            if (p.grip == 1u) {
                p.x.y = clamp(p.x.y, p.high - 0.004, p.high + 0.004);
            }
        }
        // never further from where the body carries it than it hung loose
        let was = carried[i * 2u];
        if (was.w > 0.0) {
            let home = mix(was.xyz, carried[i * 2u + 1u].xyz, now());
            let off = p.x - home;
            let l = length(off);
            if (l > was.w) {
                p.x = home + off * (was.w / l);
            }
            // and by and by it hangs as it did: small folds do not stay crumpled. (No speed comes from this: it is laid right, not pulled)
            let back = (home - p.x) * (1.0 - exp(-h * mix(6.0, 1.2, clamp(was.w / 0.15, 0.0, 1.0))));
            p.x += back;
            p.q += back;
            // (a band is worn tight: it stays exactly there)
            if (p.grip == 1u) {
                p.x = home;
                p.q = home;
            }
        }
        // the skin where it is at this moment: the two nearest of the eight, the second only as another way out (arm and ribs)
        let t = now();
        var first = NONE;
        var second = NONE;
        var d1 = 1e9;
        var d2 = 1e9;
        for (var k = 0u; k < 8u; k++) {
            let tri = work[16u + i * 8u + k];
            if (tri == NONE) { break; }
            let v = corner(tri);
            let a = body_at(v.x, t);
            let b = body_at(v.y, t);
            let c = body_at(v.z, t);
            let s = closest(p.x, a, b, c);
            let to = a * s.x + b * s.y + c * s.z - p.x;
            let d = dot(to, to);
            if (d < d1) {
                second = first;
                d2 = d1;
                first = tri;
                d1 = d;
            } else if (d < d2) {
                second = tri;
                d2 = d;
            }
        }
        for (var k = 0u; k < 2u; k++) {
            let tri = select(second, first, k == 0u);
            if (tri == NONE) { break; }
            let v = corner(tri);
            let a = body_at(v.x, t);
            let b = body_at(v.y, t);
            let c = body_at(v.z, t);
            let s = closest(p.x, a, b, c);
            let q = a * s.x + b * s.y + c * s.z;
            let o = body[u.n.z * 2u + v.x].xyz * s.x + body[u.n.z * 2u + v.y].xyz * s.y + body[u.n.z * 2u + v.z].xyz * s.z;
            let out = o / max(length(o), 1e-9);
            let to = p.x - q;
            let d = dot(to, out);
            let beside = to - out * d;
            // not beside it, and not so deep that it is another part of the body
            let skin = SKIN + OVER * f32(p.order / 64u);
            if (d >= skin || d < select(-0.035, -0.07, was.w > 0.0) || dot(beside, beside) > 0.012 * 0.012) { continue; }
            let push = skin - d;
            p.x += out * push;
            if (k == 0u && u.c.w <= 0.0 && (p.grip == 0u || was.w == 0.0)) {
                // friction: against how the skin itself moved in this step
                let step = 1.0 / f32(u.n.w);
                let slides = ((body[u.n.z + v.x].xyz - body[v.x].xyz) * s.x + (body[u.n.z + v.y].xyz - body[v.y].xyz) * s.y + (body[u.n.z + v.z].xyz - body[v.z].xyz) * s.z) * step;
                var slid = p.x - p.q + taken(i) * step - slides;
                slid -= out * dot(slid, out);
                let l = length(slid);
                if (l > 1e-9) {
                    p.x -= slid * select(min(u.c.z * max(push, 2.0e-6) / l, 1.0), 1.0, p.grip == 1u || u.span.z > 0.5);
                }
            }
        }
        // the floor, and what somebody sits or lies on
        var up = 0.0;
        if (u.block_at.w > 0.5) {
            let d = p.x - u.block_at.xyz;
            let side = cross(u.block_way.xyz, vec3<f32>(0.0, 1.0, 0.0));
            let ahead = dot(d, u.block_way.xyz);
            if (d.y < SKIN && d.y > -0.12 && ahead > u.span.x && ahead < u.span.y && abs(dot(d, side)) < u.block_way.w) {
                up = SKIN - d.y;
            }
        }
        if (p.x.y < u.c.y + THICK) {
            up = u.c.y + THICK - p.x.y;
        }
        if (up > 0.0) {
            p.x.y += up;
            let slid = (p.x - p.q) * vec3<f32>(1.0, 0.0, 1.0);
            let l = length(slid);
            if (l > 1e-9) {
                p.x -= slid * min(u.b.y * max(up, 9.81 * h * h) / l, 1.0);
            }
        }
    }
    var v = (p.x - p.q) / h;
    let l = length(v);
    if (l > 8.0) {
        v *= 8.0 / l;
    }
    p.v = v * exp(-u.b.w * h);
    pts[i] = p;
}

// ---------------------------------------------------------------- what is drawn
@compute @workgroup_size(64)
fn finish(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= u.n.x) { return; }
    var n = vec3<f32>(0.0);
    var all = 0.0;
    for (var k = RING; k < STRIDE; k++) {
        let t = topo[i * STRIDE + k];
        if (t == NONE) { break; }
        let v = own(t);
        let c = cross(pts[v.y].x - pts[v.x].x, pts[v.z].x - pts[v.x].x);
        all += length(c);
        // (where a pleat is sewn in, one layer lies face down: it does not count)
        if (dot(c, n) < -0.3 * length(c) * length(n)) { continue; }
        n += c;
    }
    // (its length: how much all sides of it face the same way. In a sharp fold there is no room for a thickness)
    n *= smoothstep(0.45, 0.95, length(n) / max(all, 1e-12)) / max(length(n), 1e-12) * 0.999 + 0.001 / max(length(n), 1e-12);
    let at = 16u + u.n.x * 16u + i * 3u;
    work[at] = bitcast<u32>(n.x);
    work[at + 1u] = bitcast<u32>(n.y);
    work[at + 2u] = bitcast<u32>(n.z);
}
fn faces(i: u32) -> vec3<f32> {
    let at = 16u + u.n.x * 16u + i * 3u;
    return vec3<f32>(bitcast<f32>(work[at]), bitcast<f32>(work[at + 1u]), bitcast<f32>(work[at + 2u]));
}
// Somebody near by, whose clothes are not worked out: their bones carry every point
struct Hung {
    p: vec3<f32>, // on the body as it is modelled
    r0: f32,
    on: vec4<u32>,
    by: vec4<f32>,
}
@group(0) @binding(13) var<storage, read> hung: array<Hung>;
@group(0) @binding(14) var<storage, read> bones: array<vec4<f32>>; // three rows each
@compute @workgroup_size(64)
fn hang(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= u.n.x) { return; }
    let h = hung[id.x];
    let p = vec4<f32>(h.p, 1.0);
    var to = vec3<f32>(0.0);
    for (var k = 0u; k < 4u; k++) {
        let b = h.on[k] * 3u;
        to += h.by[k] * vec3<f32>(dot(bones[b], p), dot(bones[b + 1u], p), dot(bones[b + 2u], p));
    }
    pts[id.x].x = to;
}
// Somewhere else all at once: everything is where the body carries it, at rest
@compute @workgroup_size(64)
fn place(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= u.n.x) { return; }
    let to = carried[id.x * 2u + 1u].xyz;
    pts[id.x].x = to;
    pts[id.x].q = to;
    pts[id.x].v = vec3<f32>(0.0);
}
// every point that is drawn, from the triangle it hangs on (the same in dress.rs, for those that are not worked out here)
@compute @workgroup_size(64)
fn dress(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= arrayLength(&spots)) { return; }
    let s = spots[i];
    let a = pts[s.v.x].x;
    let b = pts[s.v.y].x;
    let c = pts[s.v.z].x;
    let w0 = 1.0 - s.w1 - s.w2;
    var out = faces(s.v.x) * w0 + faces(s.v.y) * s.w1 + faces(s.v.z) * s.w2;
    if (s.flat_ > 0.5) { out = normalize(cross(b - a, c - a) + vec3<f32>(0.0, 1e-20, 0.0)); }
    let room = min(length(out), 1.0);
    out /= max(length(out), 1e-9);
    var t = (b - a) * s.m0 + (c - a) * s.m1;
    t -= out * dot(t, out);
    t /= max(length(t), 1e-9);
    let x = cross(out, t);
    let p = a * w0 + b * s.w1 + c * s.w2 + t * s.off.x + x * s.off.y + out * (s.off.z * room);
    let n = t * s.out.x + x * s.out.y + out * s.out.z;
    let o = i * 10u;
    // taken up just now (all still nothing there): no place before this one
    var was = vec3<f32>(vout[o], vout[o + 1u], vout[o + 2u]);
    if (dot(was, was) == 0.0) { was = p; }
    vold[i * 3u] = was.x;
    vold[i * 3u + 1u] = was.y;
    vold[i * 3u + 2u] = was.z;
    vout[o] = p.x;
    vout[o + 1u] = p.y;
    vout[o + 2u] = p.z;
    vout[o + 3u] = n.x;
    vout[o + 4u] = n.y;
    vout[o + 5u] = n.z;
    vout[o + 6u] = s.colour.x;
    vout[o + 7u] = s.colour.y;
    vout[o + 8u] = s.colour.z;
    vout[o + 9u] = s.made;
}
