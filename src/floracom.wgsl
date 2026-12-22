// The small plants of the library (library/plants): flowers, ferns, heath, reeds, shrubs, cacti. Shared by the passes that place, pick and
// draw them (flora.rs). The life of the world (worldsim/src/life.rs) says which of them grow in a place, this says where each one stands.
//   small grids: one slot per FC0 m cell; large grids: shrubs and other large ones, one per FC1 m. Of each there are FLEV, every next one with
//   cells twice as wide, all toruses around the camera. A cell of a wider grid shows the plant of one of the four cells it covers, at the very same
//   place: so further out there are fewer of them, but always the ones that stand there when one arrives
//   slot a: f32 x, y, z; species 8 bits, turn 12, forest 8, up to which grid it is known 4        b: f32 scale (0 = empty), a number of its own 0..1, warmth left over, tag
const FN0: u32 = 256u;
const FC0: f32 = 0.5;
const FN1: u32 = 128u;
const FC1: f32 = 2.5;
const FLEV: u32 = 4u;
const FBIG: u32 = 262144u;         // FLEV * FN0^2: here the large grids begin
const FSLOTS: u32 = 327680u;       // and FLEV * FN1^2 more
const FIMPS: u32 = 131072u;        // at most this many impostors
const FNEAR: u32 = 1024u;          // at most this many of a species in full detail, ...
const FFAR: u32 = 6144u;           // ... and in the simple shape (for the sun maps)
struct Flora {
    size: vec4<f32>,   // radius, height, how many on a square metre, forest -1..1
    when: vec4<f32>,   // day the leaves come, day they go, blossom from, to (from < 0: none)
    tint: vec4<f32>,   // colour of the dying leaves, sway
    land: vec4<f32>,   // steepest ground, depth of water least and most, kind
    more: vec4<f32>,   // evergreen, layer of the bare twigs (-1: none), large (far grid), what the colour of a corner counts for
    mid: vec4<f32>,    // middle of the mesh, layer of its impostor without leaves (-1: none)
    half: vec4<f32>,   // what it has to be divided by to fill a ball, layer of its impostor without blossom (-1: none)
}
// kinds: 0 shrub, 1 flower, 2 fern, 3 grass, 4 reed, 5 cactus, 6 water, 7 moss
fn fl_big(slot: u32) -> bool { return slot >= FBIG; }
fn fl_lev(slot: u32) -> u32 { return select(slot / (FN0 * FN0), (slot - FBIG) / (FN1 * FN1), slot >= FBIG); }
// the cell of its own grid a slot stands for
fn fl_cell(slot: u32) -> vec2<i32> {
    let big = fl_big(slot);
    let n = i32(select(FN0, FN1, big));
    let sl = i32(select(slot, slot - FBIG, big)) % (n * n);
    let base = vec2<i32>(floor(g.cam_pos.xz / (select(FC0, FC1, big) * f32(1u << fl_lev(slot))))) - vec2<i32>(n / 2);
    let dd = vec2<i32>(sl % n, sl / n) - base;
    return base + vec2<i32>(((dd.x % n) + n) % n, ((dd.y % n) + n) % n);
}
// which of the four cells under a cell of grid k it shows
fn fl_pick(c: vec2<i32>, k: u32, big: bool) -> vec2<i32> {
    let h = hash_u(cell_key(c.x, c.y) ^ (k * 0x9e3779b1u) ^ select(0x1b56c4e9u, 0x7ed55d16u, big));
    return vec2<i32>(i32((h >> 5u) & 1u), i32((h >> 11u) & 1u));
}
fn fl_fine(cell: vec2<i32>, lev: u32, big: bool) -> vec2<i32> {
    var c = cell;
    for (var k = lev; k > 0u; k--) { c = c * 2 + fl_pick(c, k, big); }
    return c;
}
// the widest grid that still shows the plant of this cell of the finest
fn fl_rank(cell: vec2<i32>, big: bool) -> u32 {
    var c = cell;
    for (var k = 1u; k < FLEV; k++) {
        let p = c >> vec2<u32>(1u);
        if (any(p * 2 + fl_pick(p, k, big) != c)) { return k - 1u; }
        c = p;
    }
    return FLEV - 1u;
}
// full detail to here, from 1.35 times that on impostors alone. Those are for far away: a plant is then less than a hundred pixels high
fn fl_near(r: f32, big: bool) -> f32 { return select(clamp(r * 9.0, 3.5, 20.0), clamp(r * 11.0, 12.0, 60.0), big); }
// a grid shows its plants from here on, the one before it up to here
fn fl_start(lev: u32, big: bool) -> f32 { return select(0.0, select(31.0, 77.5, big) * f32(1u << lev), lev > 0u); }
// how far one is seen: as far as its widest grid goes, and to about two pixels. Each ends at a distance of its own, so that there is no edge
fn fl_reach(r: f32, big: bool, rank: u32, rnd: f32) -> f32 {
    let x = fract(rnd * 61.803 + 0.37);
    return min(fl_start(rank + 1u, big) * (0.66 + 0.34 * x), clamp(r * 450.0, 45.0, 1240.0) * (0.75 + 0.25 * x));
}
// where fewer stand for all, each is a little broader
fn fl_wide(d: f32, big: bool) -> f32 { return 1.0 + min(0.16 * log2(max(d / select(43.0, 108.0, big), 1.0)), 0.5); }
// x: how far it has grown this year, y: how far its leaves have turned, z: how much of it is in blossom, w: leaves on the twigs
fn fl_year(f: Flora, r: f32, y: f32) -> vec4<f32> {
    let late = (y - g.year.z) * 0.026 - g.year.y + (r - 0.5) * 16.0;
    let d = g.year.x;
    var o = vec4<f32>(1.0, 0.0, 1.0, 1.0);
    if (f.when.z >= 0.0) { o.z = smoothstep(f.when.z + late - 4.0, f.when.z + late + 9.0, d) * (1.0 - smoothstep(f.when.w + late - 6.0, f.when.w + late + 12.0, d)); }
    let kind = u32(f.land.w);
    if (f.more.x > 0.5) {
        // (what is left of the summer's height at the new year goes down slowly, not all at once)
        if (kind == 1u || kind == 3u) { o.x = max(mix(0.55, 1.0, smoothstep(70.0 + late, 150.0 + late, d) * (1.0 - 0.6 * smoothstep(275.0, 335.0, d))), mix(0.73, 0.55, smoothstep(1.0, 60.0, d))); }
        return o;
    }
    let out = f.when.x + late;
    let fall = f.when.y - late * 0.5;
    let come = smoothstep(out - 12.0, out + 32.0, d);
    let go = smoothstep(fall - 18.0, fall + 14.0, d);
    if (kind == 1u || kind == 6u) {
        // dies back to the ground
        o.x = come * (1.0 - smoothstep(fall - 4.0, fall + 30.0, d));
        o.y = go;
    } else if (kind == 3u || kind == 4u) {
        // the dry stalks stand through the winter until new ones come up between them
        o.x = select(mix(0.30, 1.0, come), mix(1.0, 0.80, go), d > out + 32.0);
        if (d < out - 12.0) { o.x = mix(0.80, 0.72, smoothstep(1.0, 40.0, d)); }
        o.y = max(go, 1.0 - step(out - 12.0, d));
    } else {
        o.y = go;
        o.w = come * (1.0 - smoothstep(fall + 2.0, fall + 26.0, d));
    }
    return o;
}
