// ---- occlusion: the depth of the frame before this one, reduced to the farthest value per block (hiz.wgsl)
struct Prev {
    vp: mat4x4<f32>,     // its camera
    move_: vec4<f32>,    // x = metres the camera has moved since, y = 1 if there is a usable frame, z = 1 if the camera has not changed at all
}
@group(0) @binding(48) var<uniform> prev: Prev;
@group(0) @binding(49) var hiz0: texture_2d<f32>;
@group(0) @binding(51) var hiz1: texture_2d<f32>;
// Is the whole sphere behind what that frame showed? When the camera moves, near things slide over far ones; the sphere is grown by how
// far anything 8 m away or more can have slid, so a tree about to come into view is already drawn.
fn occluded(c: vec3<f32>, rad: f32, dist: f32) -> bool {
    if (prev.move_.y < 0.5) { return false; }
    let r = rad + prev.move_.x * max(dist * 0.125, 1.0);
    let q = prev.vp * vec4<f32>(c, 1.0);
    if (q.w - r < 0.5) { return false; }
    let inv_w = 1.0 / q.w;
    let inv_wr = 1.0 / (q.w - r);
    let zn = 0.1 * inv_wr;                                           // reversed depth of the nearest point of the sphere
    let cr = vec2<f32>(g.cam_right.w, g.cam_up.w);
    let k = 1.0 / cr;
    let ndc = q.xy * inv_w;
    let ta = ndc * cr;
    let ext = (r * sqrt(1.0 + dot(ta, ta)) * inv_wr * 0.5) * k;      // half size on the screen, 0..1
    let mid = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    var lo = mid - ext;
    var hi = mid + ext;
    if (prev.move_.z < 0.5 && (any(lo < vec2<f32>(0.0)) || any(hi > vec2<f32>(1.0)))) { return false; }   // part of it was off the screen
    lo = clamp(lo, vec2<f32>(0.0), vec2<f32>(1.0));
    hi = clamp(hi, vec2<f32>(0.0), vec2<f32>(1.0));
    if (any(hi <= lo)) { return false; }
    let size8 = floor(g.cam_fwd.w * vec2<f32>(g.cam_right.w / g.cam_up.w, 1.0) + 0.5) * 0.125;
    let n0 = vec2<i32>(textureDimensions(hiz0));
    var a = clamp(vec2<i32>(lo * size8), vec2<i32>(0), n0 - 1);
    var b = clamp(vec2<i32>(hi * size8), vec2<i32>(0), n0 - 1);
    let coarse = max(b.x - a.x, b.y - a.y) > 3;
    if (coarse) {
        let n1 = vec2<i32>(textureDimensions(hiz1));
        a = clamp(a >> vec2<u32>(2u), vec2<i32>(0), n1 - 1);
        b = clamp(b >> vec2<u32>(2u), vec2<i32>(0), n1 - 1);
        if (max(b.x - a.x, b.y - a.y) > 8) { return false; }
    }
    if (coarse) {
        for (var y = a.y; y <= b.y; y++) {
            for (var x = a.x; x <= b.x; x++) {
                if (textureLoad(hiz1, vec2<i32>(x, y), 0).r <= zn) { return false; }
            }
        }
    } else {
        for (var y = a.y; y <= b.y; y++) {
            for (var x = a.x; x <= b.x; x++) {
                if (textureLoad(hiz0, vec2<i32>(x, y), 0).r <= zn) { return false; }
            }
        }
    }
    return true;
}

