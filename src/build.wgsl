// The building kit on the card (build.rs says what a building is made of): the triangles of its solid pieces, and its openings in the walls.
// Before homes.wgsl.
// what is known about a building (build::Facts, packed; homes.wgsl has it as Building.facts)
fn wealth_of(f: u32) -> f32 { return f32(f & 255u) / 255.0; }
fn year_of(f: u32) -> u32 { return (f >> 8u) & 511u; }
fn rock_of(f: u32) -> u32 { return (f >> 17u) & 7u; }
fn warm_of(f: u32) -> f32 { return f32((f >> 20u) & 63u) - 20.0; }
fn rain_of(f: u32) -> f32 { return f32(f >> 26u) * 50.0; }
const OVER: f32 = 0.35;                                       // how far a roof stands out (build.rs has the same)
struct Opening { at: f32, y: f32, high: f32, tag: u32 }       // along the wall, up, half as high; build::packed
@group(0) @binding(254) var<storage, read> openings: array<Opening>;   // of every building: wall by wall
const DOOR: u32 = 1u;
const DOUBLE: u32 = 2u;
const SIGN: u32 = 3u;
// a solid piece of a building (build::Mass), one instance
struct MIn {
    @location(0) lo: vec3<f32>,
    @location(1) shape: u32,                                  // 0 walls, 1 roof with gables, 2 chimney, 3 plank
    @location(2) hi: vec3<f32>,
    @location(3) owner: u32,                                    // which building
}
const WALLS: u32 = 0u;
const ROOF: u32 = 1u;
const CHIMNEY: u32 = 2u;
const PLANK: u32 = 3u;
const BOX: u32 = 4u;
const FRAME: u32 = 5u;
const DORMER: u32 = 6u;
const SKIRT: u32 = 7u;
const CROSS: u32 = 8u;
const EAVES: u32 = 9u;
const SHED: u32 = 10u;
const WHEEL: u32 = 11u;
const SAW: u32 = 12u;
const PAINT: u32 = 0u;
const COVER: u32 = 1u;
const BRICK: u32 = 2u;
const TRIM: u32 = 3u;
const DARK: u32 = 4u;
const STONE: u32 = 5u;
const JOINERY: u32 = 6u;
const MASS_CORNERS: u32 = 42u;                                // towns.rs draws so many for each
struct HP { q: vec3<f32>, n: vec3<f32>, f: u32 }              // along, up, towards the back; which side
fn corner(i: u32) -> vec2<f32> {
    return vec2<f32>(select(0.0, 1.0, i == 1u || i == 2u || i == 4u), select(0.0, 1.0, i == 2u || i == 4u || i == 5u));
}
// side f of a box from lo to hi: 0 front, 1 back, 2 the end at +x, 3 at -x
fn box_side(f: u32, c: vec2<f32>, lo: vec3<f32>, hi: vec3<f32>) -> HP {
    var o = HP(vec3<f32>(0.0), vec3<f32>(0.0, 0.0, -1.0), f);
    let y = mix(lo.y, hi.y, c.y);
    if (f == 0u) { o.q = vec3<f32>(mix(lo.x, hi.x, c.x), y, lo.z); }
    else if (f == 1u) { o.q = vec3<f32>(mix(lo.x, hi.x, c.x), y, hi.z); o.n = vec3<f32>(0.0, 0.0, 1.0); }
    else if (f == 2u) { o.q = vec3<f32>(hi.x, y, mix(lo.z, hi.z, c.x)); o.n = vec3<f32>(1.0, 0.0, 0.0); }
    else { o.q = vec3<f32>(lo.x, y, mix(lo.z, hi.z, c.x)); o.n = vec3<f32>(-1.0, 0.0, 0.0); }
    return o;
}
// the side a material is painted as (homes.wgsl): 4 roof, 5 the wall's colour, 6 brick, 10 trim, 11 dark, 12 stone
fn face_of(mat: u32) -> u32 {
    if (mat == PAINT) { return 5u; }
    if (mat == COVER) { return 4u; }
    if (mat == BRICK) { return 6u; }
    return 7u + mat;
}
fn tri(k: u32, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    if (k == 0u) { return a; }
    if (k == 1u) { return b; }
    return c;
}
fn quad(k: u32, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>) -> vec3<f32> {  // a b c d in turn round it
    if (k < 3u) { return tri(k, a, b, c); }
    return tri(k - 3u, a, c, d);
}
fn face_n(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    let n = cross(b - a, c - a);
    return n / max(length(n), 1.0e-6);
}
fn up_n(n: vec3<f32>) -> vec3<f32> { return select(n, -n, n.y < 0.0); }
// the roof: hip 0 a gable, 1 slopes over the ends as well
fn roof_point(vi: u32, m: MIn, hip: f32) -> HP {
    let cx = (m.lo.x + m.hi.x) * 0.5;
    let cz = (m.lo.z + m.hi.z) * 0.5;
    let X = (m.hi.x - m.lo.x) * 0.5;
    let Z = (m.hi.z - m.lo.z) * 0.5;
    let H = m.hi.y - m.lo.y;
    let y0 = m.lo.y;
    let k = H / Z;
    let run = min(Z, X * 0.85) * hip;                         // how far in the ridge ends
    let yk = y0 + H * (1.0 - hip);                            // where the slope over an end begins
    let zk = max(Z * hip, 0.0);
    var o = HP(vec3<f32>(cx, y0, cz), vec3<f32>(0.0, 1.0, 0.0), 9u);
    if (vi < 12u) {                                           // the walls at the ends
        let e = select(-1.0, 1.0, vi < 6u);
        let t = vi % 6u;
        o.q = quad(t, vec3<f32>(e * X, y0, -Z), vec3<f32>(e * X, y0, Z), vec3<f32>(e * X, yk, zk), vec3<f32>(e * X, yk, -zk)) + vec3<f32>(cx, 0.0, cz);
        o.n = vec3<f32>(e, 0.0, 0.0);
        o.f = select(3u, 2u, vi < 6u);
    } else if (vi < 36u) {                                    // the two long slopes
        let b = select(-1.0, 1.0, vi >= 24u);
        let j = (vi - 12u) % 12u;
        let xo = X + OVER;
        let A = vec3<f32>(-xo, y0 - OVER * k + 0.03, b * (Z + OVER));
        let B = vec3<f32>(xo, A.y, A.z);
        let lift = select(0.0, 0.03, hip < 0.999);
        let C = select(vec3<f32>(xo, yk + lift, b * zk), B, hip > 0.999);
        let D = vec3<f32>(X - run, y0 + H + 0.03, 0.0);
        let E = vec3<f32>(-D.x, D.y, 0.0);
        let F = vec3<f32>(-C.x, C.y, C.z);
        var q = A;
        if (j < 3u) { q = tri(j, A, B, C); }
        else if (j < 6u) { q = tri(j - 3u, A, C, D); }
        else if (j < 9u) { q = tri(j - 6u, A, D, E); }
        else { q = tri(j - 9u, A, E, F); }
        o.q = q + vec3<f32>(cx, 0.0, cz);
        o.n = normalize(vec3<f32>(0.0, 1.0, b * k));
        o.f = 4u;
    } else if (hip > 0.001) {                                 // the slopes over the ends
        let e = select(-1.0, 1.0, vi < 39u);
        let full = hip > 0.999;                               // then it comes down to the eaves, and stands out as far as they do
        let a = vec3<f32>(e * (X + OVER), select(yk + 0.03, y0 - OVER * k + 0.03, full), -select(zk, Z + OVER, full));
        let b = vec3<f32>(a.x, a.y, -a.z);
        let c = vec3<f32>(e * (X - run), y0 + H + 0.03, 0.0);
        o.q = tri((vi - 36u) % 3u, a, b, c) + vec3<f32>(cx, 0.0, cz);
        o.n = up_n(face_n(a, b, c));
        o.f = 4u;
    }
    return o;
}
// corner vi of a piece. A corner a shape has no use for is left at one place, so its triangle has no area
fn mass_point(vi: u32, m: MIn) -> HP {
    var o = HP(m.lo, vec3<f32>(0.0, 1.0, 0.0), 9u);
    let c = corner(vi % 6u);
    let shape = m.shape & 255u;
    let mat = (m.shape >> 8u) & 255u;
    let mid = (m.lo + m.hi) * 0.5;
    let size = m.hi - m.lo;
    let k = vi % 6u;
    if (shape == WALLS) {
        if (vi < 24u) { o = box_side(vi / 6u, c, m.lo, m.hi); }
    } else if (shape == ROOF) {
        o = roof_point(vi, m, f32((m.shape >> 16u) & 255u) / 255.0);
    } else if (shape == CHIMNEY) {
        if (vi < 24u) { o = box_side(vi / 6u, c, m.lo, m.hi); o.f = 6u; }
        else if (vi < 30u) { o.q = vec3<f32>(mix(m.lo.x, m.hi.x, c.x), m.hi.y, mix(m.lo.z, m.hi.z, c.y)); o.f = 6u; }
    } else if (shape == PLANK || shape == BOX) {              // seen from below as well
        if (vi < 24u) { o = box_side(vi / 6u, c, m.lo, m.hi); }
        else if (vi < 30u) { o.q = vec3<f32>(mix(m.lo.x, m.hi.x, c.x), m.hi.y, mix(m.lo.z, m.hi.z, c.y)); o.f = 4u; }
        else if (vi < 36u) { o.q = vec3<f32>(mix(m.lo.x, m.hi.x, c.x), m.lo.y, mix(m.lo.z, m.hi.z, c.y)); o.n = vec3<f32>(0.0, -1.0, 0.0); o.f = 5u; }
        if (shape == BOX && vi < 36u) { o.f = face_of(mat); }
    } else if (shape == FRAME) {                              // u along the wall, v up, w out of it
        let ends = size.x < size.z;                           // in an end wall
        let out = select(sign(mid.z), sign(mid.x), ends);
        let U = select(size.x, size.z, ends) * 0.5;
        let V = size.y * 0.5;
        let T = select(size.z, size.x, ends);
        let in_ = vec2<f32>(U - 0.10, V - 0.10);
        var p = vec3<f32>(0.0);
        var n = vec3<f32>(0.0, 0.0, 1.0);
        if (vi < 24u) {
            let s = vi / 6u;
            var a = vec2<f32>(-U, in_.y);                     // over it
            var b = vec2<f32>(U, V);
            if (s == 1u) { a = vec2<f32>(-U, -V); b = vec2<f32>(U, -in_.y); }
            else if (s == 2u) { a = vec2<f32>(-U, -in_.y); b = vec2<f32>(-in_.x, in_.y); }
            else if (s == 3u) { a = vec2<f32>(in_.x, -in_.y); b = vec2<f32>(U, in_.y); }
            p = vec3<f32>(mix(a, b, c), T * 0.5);
        } else if (vi < 36u) {                                // its depth at the sides
            let s = select(1.0, -1.0, vi < 30u);
            p = vec3<f32>(s * in_.x, mix(-in_.y, in_.y, c.y), (c.x - 0.5) * T);
            n = vec3<f32>(-s, 0.0, 0.0);
        }
        if (vi < 36u) {
            o.q = mid + select(vec3<f32>(p.x, p.y, p.z * out), vec3<f32>(p.z * out, p.y, p.x), ends);
            o.n = select(vec3<f32>(n.x, 0.0, n.z * out), vec3<f32>(n.z * out, 0.0, n.x), ends);
            o.f = face_of(mat);
        }
    } else if (shape == DORMER) {
        let side = sign(mid.z);
        let zf = select(m.lo.z, m.hi.z, side > 0.0);
        let zb = select(m.hi.z, m.lo.z, side > 0.0);
        let ym = m.lo.y + size.y * 0.66;
        let W = size.x * 0.5;
        let za = mix(zf, zb, 1.0);
        if (vi < 6u) {
            o.q = quad(k, vec3<f32>(m.lo.x, m.lo.y, zf), vec3<f32>(m.hi.x, m.lo.y, zf), vec3<f32>(m.hi.x, ym, zf), vec3<f32>(m.lo.x, ym, zf));
            o.n = vec3<f32>(0.0, 0.0, side); o.f = 5u;
        } else if (vi < 12u) {                                // its window
            let a = vec3<f32>(mid.x - W * 0.62, m.lo.y + 0.16, zf + side * 0.02);
            let b = vec3<f32>(mid.x + W * 0.62, ym - 0.04, a.z);
            o.q = quad(k, a, vec3<f32>(b.x, a.y, a.z), b, vec3<f32>(a.x, b.y, a.z));
            o.n = vec3<f32>(0.0, 0.0, side); o.f = 11u;
        } else if (vi < 18u) {                                // cheeks
            let e = select(-1.0, 1.0, vi < 15u);
            let x = mid.x + e * W;
            o.q = tri(vi % 3u, vec3<f32>(x, m.lo.y, zf), vec3<f32>(x, ym, zf), vec3<f32>(x, ym, zb));
            o.n = vec3<f32>(e, 0.0, 0.0); o.f = 5u;
        } else if (vi < 21u) {
            o.q = tri(vi % 3u, vec3<f32>(m.lo.x, ym, zf), vec3<f32>(m.hi.x, ym, zf), vec3<f32>(mid.x, m.hi.y, zf));
            o.n = vec3<f32>(0.0, 0.0, side); o.f = 5u;
        } else if (vi < 33u) {                                // its roof
            let e = select(-1.0, 1.0, vi < 27u);
            let front = zf + side * 0.16;
            let a = vec3<f32>(mid.x + e * (W + 0.14), ym - 0.04, front);
            let b = vec3<f32>(mid.x, m.hi.y + 0.03, front);
            let d = vec3<f32>(a.x, a.y, za);
            o.q = quad((vi - 21u) % 6u, a, b, vec3<f32>(b.x, b.y, za), d);
            o.n = up_n(face_n(a, b, d)); o.f = 4u;
        }
    } else if (shape == SKIRT) {                              // from the eaves steeply up to where the upper roof sits
        let Z = m.hi.z;
        let in_ = Z * 0.62;
        let low = m.lo.y - 0.12;
        if (vi < 12u) {
            let b = select(-1.0, 1.0, vi >= 6u);
            let a0 = vec3<f32>(m.lo.x - 0.2, low, b * (Z + 0.22));
            let a1 = vec3<f32>(m.hi.x + 0.2, low, a0.z);
            let t0 = vec3<f32>(m.lo.x - 0.2, m.hi.y, b * in_);
            o.q = quad(k, a0, a1, vec3<f32>(a1.x, t0.y, t0.z), t0);
            o.n = up_n(face_n(a0, a1, t0)); o.n.z = abs(o.n.z) * b; o.f = 4u;
        } else if (vi < 24u) {
            let e = select(-1.0, 1.0, vi < 18u);
            let x = select(m.lo.x, m.hi.x, e > 0.0);
            o.q = quad(k, vec3<f32>(x, m.lo.y, -Z), vec3<f32>(x, m.lo.y, Z), vec3<f32>(x, m.hi.y, in_), vec3<f32>(x, m.hi.y, -in_));
            o.n = vec3<f32>(e, 0.0, 0.0); o.f = select(3u, 2u, e > 0.0);
        }
    } else if (shape == CROSS) {                              // lo.z..hi.z from its front to where it runs into the roof
        let zf = m.lo.z;
        if (vi < 3u) {
            o.q = tri(vi, vec3<f32>(m.lo.x, m.lo.y, zf), vec3<f32>(m.hi.x, m.lo.y, zf), vec3<f32>(mid.x, m.hi.y, zf));
            o.n = vec3<f32>(0.0, 0.0, -1.0); o.f = 5u;
        } else if (vi < 9u) {
            let e = select(-1.0, 1.0, vi < 6u);
            let a = vec3<f32>(mid.x + e * (size.x * 0.5 + 0.18), m.lo.y - 0.12, zf - 0.2);
            let b = vec3<f32>(mid.x, m.hi.y + 0.05, zf - 0.2);
            let d = vec3<f32>(mid.x, m.hi.y + 0.05, m.hi.z);
            o.q = tri(vi % 3u, a, b, d);
            o.n = up_n(face_n(a, b, d)); o.f = 4u;
        }
    } else if (shape == EAVES) {
        if (vi < 24u) { o = box_side(vi / 6u, c, m.lo, m.hi); o.f = face_of(mat); }
    } else if (shape == SHED) {                               // high at the wall, low at its outer edge
        let ends = size.x < size.z && abs(mid.x) > abs(mid.z);
        let out = select(sign(mid.z), sign(mid.x), ends);
        let U = select(size.x, size.z, ends) * 0.5;
        let D = select(size.z, size.x, ends) * 0.5;
        var p = vec3<f32>(-U, m.lo.y, D);
        if (vi < 6u) { p = quad(k, vec3<f32>(-U, m.hi.y, -D), vec3<f32>(U, m.hi.y, -D), vec3<f32>(U, m.lo.y + 0.09, D), vec3<f32>(-U, m.lo.y + 0.09, D)); o.f = face_of(mat); }
        else if (vi < 12u) { p = quad(k, vec3<f32>(-U, m.lo.y, D), vec3<f32>(U, m.lo.y, D), vec3<f32>(U, m.lo.y + 0.09, D), vec3<f32>(-U, m.lo.y + 0.09, D)); o.f = 10u; }
        else if (vi < 18u) { let e = select(-1.0, 1.0, vi < 15u); p = tri(vi % 3u, vec3<f32>(e * U, m.hi.y, -D), vec3<f32>(e * U, m.lo.y + 0.09, D), vec3<f32>(e * U, m.lo.y, -D)); o.f = 10u; }
        var n = vec3<f32>(0.0, 2.0 * D, m.hi.y - m.lo.y);
        if (vi >= 6u) { n = vec3<f32>(0.0, 0.0, 1.0); }
        if (vi >= 12u) { n = vec3<f32>(select(-1.0, 1.0, vi < 15u), 0.0, 0.0); }
        n = normalize(n);
        o.q = vec3<f32>(mid.x, 0.0, mid.z) + select(vec3<f32>(p.x, p.y, p.z * out), vec3<f32>(p.z * out, p.y, p.x), ends);
        o.n = select(vec3<f32>(n.x, n.y, n.z * out), vec3<f32>(n.z * out, n.y, n.x), ends);
    } else if (shape == WHEEL) {                              // six spokes of rim
        if (vi < 36u) {
            let a = f32(vi / 6u) * 1.0471976;
            let R = size.x * 0.5;
            let p0 = vec2<f32>(cos(a), sin(a));
            let p1 = vec2<f32>(cos(a + 1.0471976), sin(a + 1.0471976));
            let q = quad(k, vec3<f32>(p0 * R, 0.0), vec3<f32>(p1 * R, 0.0), vec3<f32>(p1 * (R - 0.22), 0.0), vec3<f32>(p0 * (R - 0.22), 0.0));
            o.q = mid + q;
            o.n = vec3<f32>(0.0, 0.0, -1.0); o.f = face_of(mat);
        }
    } else if (shape == SAW) {
        let a = vec3<f32>(m.lo.x, m.lo.y, m.lo.z - 0.15);
        let b = vec3<f32>(m.hi.x, m.hi.y, a.z);
        let z1 = m.hi.z + 0.15;
        if (vi < 6u) { o.q = quad(k, a, b, vec3<f32>(b.x, b.y, z1), vec3<f32>(a.x, a.y, z1)); o.n = up_n(face_n(a, b, vec3<f32>(a.x, a.y, z1))); o.f = face_of(mat); }
        else if (vi < 12u) { o.q = quad(k, vec3<f32>(m.hi.x, m.lo.y, m.lo.z), vec3<f32>(m.hi.x, m.lo.y, m.hi.z), vec3<f32>(m.hi.x, m.hi.y, m.hi.z), vec3<f32>(m.hi.x, m.hi.y, m.lo.z)); o.n = vec3<f32>(1.0, 0.0, 0.0); o.f = 11u; }
        else if (vi < 18u) {
            let e = select(-1.0, 1.0, vi < 15u);
            let z = select(m.lo.z, m.hi.z, e > 0.0);
            o.q = tri(vi % 3u, vec3<f32>(m.lo.x, m.lo.y, z), vec3<f32>(m.hi.x, m.lo.y, z), vec3<f32>(m.hi.x, m.hi.y, z));
            o.n = vec3<f32>(0.0, 0.0, e); o.f = 5u;
        }
    }
    return o;
}
