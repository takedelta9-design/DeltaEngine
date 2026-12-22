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
const MASS_CORNERS: u32 = 36u;                                // towns.rs draws so many for each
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
// corner vi of a piece. A corner a shape has no use for is left at 0, so its triangle has no area
fn mass_point(vi: u32, m: MIn) -> HP {
    var o = HP(vec3<f32>(0.0), vec3<f32>(0.0, 1.0, 0.0), 9u);
    let c = corner(vi % 6u);
    if (m.shape == WALLS) {
        if (vi < 24u) { o = box_side(vi / 6u, c, m.lo, m.hi); }
    } else if (m.shape == ROOF) {
        if (vi < 6u) {                                        // the gables
            let e = select(-1.0, 1.0, vi < 3u);
            let k = vi % 3u;
            o.q = vec3<f32>(e * m.hi.x, select(m.lo.y, m.hi.y, k == 2u), select(select(m.lo.z, m.hi.z, k == 1u), 0.0, k == 2u));
            o.n = vec3<f32>(e, 0.0, 0.0);
            o.f = select(3u, 2u, vi < 3u);
        } else if (vi < 18u) {                                // the slopes
            let b = select(-1.0, 1.0, vi >= 12u);
            let k = (m.hi.y - m.lo.y) / m.hi.z;
            o.q = vec3<f32>((c.x * 2.0 - 1.0) * (m.hi.x + OVER), mix(m.lo.y - OVER * k, m.hi.y, c.y) + 0.03, mix(b * (m.hi.z + OVER), 0.0, c.y));
            o.n = normalize(vec3<f32>(0.0, 1.0, b * k));
            o.f = 4u;
        }
    } else if (m.shape == CHIMNEY) {
        if (vi < 24u) { o = box_side(vi / 6u, c, m.lo, m.hi); o.f = 6u; }
        else if (vi < 30u) { o.q = vec3<f32>(mix(m.lo.x, m.hi.x, c.x), m.hi.y, mix(m.lo.z, m.hi.z, c.y)); o.f = 6u; }
    } else {                                                  // a plank, seen from below as well
        if (vi < 24u) { o = box_side(vi / 6u, c, m.lo, m.hi); }
        else if (vi < 30u) { o.q = vec3<f32>(mix(m.lo.x, m.hi.x, c.x), m.hi.y, mix(m.lo.z, m.hi.z, c.y)); o.f = 4u; }
        else { o.q = vec3<f32>(mix(m.lo.x, m.hi.x, c.x), m.lo.y, mix(m.lo.z, m.hi.z, c.y)); o.n = vec3<f32>(0.0, -1.0, 0.0); o.f = 5u; }
    }
    return o;
}
