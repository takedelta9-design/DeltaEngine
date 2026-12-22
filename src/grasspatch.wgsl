// Which cells of the grass grids are to be looked at (blades.rs). After sward.wgsl.
//   n: how many rectangles, how many cells in all     at: first cell x z, width, height     of_: cells up to the end of this one, level
struct Patches { n: vec4<i32>, at: array<vec4<i32>, 16>, of_: array<vec4<i32>, 16> };
@group(0) @binding(200) var<uniform> patches: Patches;
// the slot of the i-th of them; past the last one there is none
fn patch_slot(i: u32) -> u32 {
    let j = i32(i);
    if (j >= patches.n.y) { return 0xffffffffu; }
    var start = 0;
    for (var k = 0; k < patches.n.x; k++) {
        let end = patches.of_[k].x;
        if (j < end) {
            let p = patches.at[k];
            let q = j - start;
            let c = vec2<i32>(p.x + q % p.z, p.y + q / p.z);
            let n = i32(GN);
            let w = ((c % n) + n) % n;
            return (GL - 1u - u32(patches.of_[k].y)) * GN * GN + u32(w.y * n + w.x);
        }
        start = end;
    }
    return 0xffffffffu;
}
