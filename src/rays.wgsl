// PHOTON WEAVE — Hardware Vulkan Ray Query core (rays.rs).
// Injected after common.wgsl in every world shader when VK_KHR_ray_query is active.
@group(0) @binding(120) var world_as: acceleration_structure;
@group(0) @binding(121) var char_as: acceleration_structure;

const RT_CHAR_TAG: u32 = 0x800000u;
const RT_HOME_TAG: u32 = 0x400000u;        // a house or a bridge (towns.rs): below it its colour, and in bit 21 whether it is the roof
// the side of it that was hit, by the order its triangles are in (towns.rs: shapes)
fn home_side(prim: u32, top: bool) -> vec3<f32> {
    if (top) {
        if (prim < 2u) { return vec3<f32>(0.0, 1.0, -1.0); }
        if (prim < 4u) { return vec3<f32>(0.0, 1.0, 1.0); }
        return vec3<f32>(select(1.0, -1.0, prim > 4u), 0.0, 0.0);
    }
    let f = prim >> 1u;
    let s = select(1.0, -1.0, f == 0u || f == 3u || f == 5u);
    if (f < 2u) { return vec3<f32>(0.0, 0.0, s); }
    if (f < 4u) { return vec3<f32>(s, 0.0, 0.0); }
    return vec3<f32>(0.0, s, 0.0);
}

// Trust factor inside the 384 m live TLAS block around the camera
fn ray_trust(q: vec3<f32>) -> f32 {
    let e = g.rt.z - max(abs(q.x - g.rt.x), abs(q.z - g.rt.y));
    return g.rt.w * smoothstep(8.0, 32.0, e);
}

fn ray_seed(px: vec2<f32>) -> vec2<f32> {
    let f = vec2<f32>(g.jit.x * g.cam_right.w, g.jit.y * g.cam_up.w) * 9000.0;
    return vec2<f32>(ign(px + f * 13.7), ign(px.yx + f.yx * 7.3 + 61.0));
}

fn tlas_any_hit(q: vec3<f32>, d: vec3<f32>, tmin: f32, tmax: f32, mask: u32) -> bool {
    if ((mask & 0x01u) != 0u) {
        var rq: ray_query;
        rayQueryInitialize(&rq, world_as, RayDesc(0x5u, mask, tmin, tmax, q, d));
        while (rayQueryProceed(&rq)) {}
        if (rayQueryGetCommittedIntersection(&rq).kind != RAY_QUERY_INTERSECTION_NONE) { return true; }
    }
    if ((mask & 0x02u) != 0u) {
        var rq_c: ray_query;
        rayQueryInitialize(&rq_c, char_as, RayDesc(0x5u, mask, tmin, tmax, q, d));
        while (rayQueryProceed(&rq_c)) {}
        if (rayQueryGetCommittedIntersection(&rq_c).kind != RAY_QUERY_INTERSECTION_NONE) { return true; }
    }
    return false;
}

// Soft physical sun-disc shadow ray against static trees + dynamic character TLASes.
// Uses 2 antithetic opposing rays across the sun disc when soft shadows are active so penumbras stay smooth even without TAA.
fn sun_ray_mask(q: vec3<f32>, seed: vec2<f32>, mask: u32) -> f32 {
    let sd = g.sun.xyz;
    if (sd.y <= -0.01) { return 0.0; }
    let soft = pv(P_SHADOW_SOFT);
    if (soft < 0.08) {
        return select(1.0, 0.0, tlas_any_hit(q, sd, 0.03, 480.0, mask));
    }
    let ref_v = select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), abs(sd.z) > 0.92);
    let t1 = normalize(cross(sd, ref_v));
    let t2 = cross(sd, t1);
    let a = seed.x * 6.2831853;
    let r = sqrt(seed.y) * 0.0054 * soft;
    let off = (t1 * cos(a) + t2 * sin(a)) * r;
    // sd is unit length and orthogonal to off, so |sd +/- off| = sqrt(1 + r^2)
    let inv_len = inverseSqrt(1.0 + r * r);
    let dir0 = (sd + off) * inv_len;
    let v0 = select(1.0, 0.0, tlas_any_hit(q, dir0, 0.03, 480.0, mask));
    if (g.jit.z > 0.5 && g.jit.w < 0.5) {
        return v0;
    }
    let dir1 = (sd - off) * inv_len;
    let v1 = select(1.0, 0.0, tlas_any_hit(q, dir1, 0.03, 480.0, mask));
    return 0.5 * (v0 + v1);
}

fn sun_ray(q: vec3<f32>, seed: vec2<f32>) -> f32 {
    return sun_ray_mask(q, seed, 0xffu);
}

// Ultra-fast single-ray sun visibility for grass, volumetric mist god-rays, impostors, and RT GI bounce hits
fn sun_ray_fast(q: vec3<f32>) -> f32 {
    let sd = g.sun.xyz;
    if (sd.y <= -0.01) { return 0.0; }
    return select(1.0, 0.0, tlas_any_hit(q, sd, 0.04, 480.0, 0xffu));
}

// Mist god-ray shadow check: static tree TLAS only (skip char_as) and capped at 180 m
fn sun_ray_mist(q: vec3<f32>) -> f32 {
    let sd = g.sun.xyz;
    if (sd.y <= -0.01) { return 0.0; }
    return select(1.0, 0.0, tlas_any_hit(q, sd, 0.04, 180.0, 0x01u));
}

// whether leaves or branches are above a place, the way the rain comes: 1 under a crown
fn roof(q: vec3<f32>, up: vec3<f32>) -> f32 {
    let w = ray_trust(q);
    if (w <= 0.001) { return 0.0; }
    var rq: ray_query;
    rayQueryInitialize(&rq, world_as, RayDesc(0x4u, 0xffu, 0.3, 40.0, q, up));
    while (rayQueryProceed(&rq)) {}
    return select(0.0, w, rayQueryGetCommittedIntersection(&rq).kind != RAY_QUERY_INTERSECTION_NONE);
}

// Primary sun shadow visibility: 100% hardware Vulkan RT inside TLAS (zero cascaded shadow maps)
fn sun_vis(q: vec3<f32>, px: vec2<f32>) -> f32 {
    if (g.sun.y <= -0.01) { return 0.0; }
    if (pv(P_SHADOW_STRENGTH) <= 0.001) { return 1.0; }
    let w = ray_trust(q);
    if (w <= 0.001) { return 1.0; }
    let r = sun_ray(q, ray_seed(px));
    return mix(1.0, r, w);
}

// The same for the ground's own pixels, which come with their rays already followed (rt_sun.wgsl): one block of 2x2 pixels has two rays, and a
// pixel takes the four blocks around it, as far as they lie on the same ground
@group(0) @binding(139) var gsun_t: texture_2d<f32>;      // how much of the sun, depth
fn gsun_off() -> vec2<i32> { return select(vec2<i32>(0), vec2<i32>(1), g.jit.xy > vec2<f32>(0.0)); }       // which pixel of a block it is this time
fn ground_sun(q: vec3<f32>, px: vec2<f32>, z: f32) -> f32 {
    let most = vec2<i32>(textureDimensions(gsun_t)) - 1;
    let p = vec2<i32>(px) - gsun_off();
    let b = p >> vec2<u32>(1u);
    let f = vec2<f32>(p - b * 2) * 0.5;
    let inv_z = 1.0 / max(z, 1.0e-7);
    var s = 0.0;
    var w = 0.0;
    for (var i = 0; i < 4; i++) {
        let o = vec2<i32>(i & 1, i >> 1u);
        let v = textureLoad(gsun_t, clamp(b + o, vec2<i32>(0), most), 0).xy;
        let wb = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1) + 0.02;
        let k = wb * (exp2(-abs(1.0 - v.y * inv_z) * 24.0) + 1.0e-3);
        s += v.x * k;
        w += k;
    }
    return s / w;
}

// Fast sun shadow visibility for secondary receivers (grass, props, mist, far canopies)
fn sun_vis_cheap(q: vec3<f32>) -> f32 {
    if (g.sun.y <= -0.01) { return 0.0; }
    if (pv(P_SHADOW_STRENGTH) <= 0.001) { return 1.0; }
    let w = ray_trust(q);
    if (w <= 0.001) { return 1.0; }
    return mix(1.0, sun_ray_fast(q), w);
}

fn sun_vis_mist(q: vec3<f32>) -> f32 {
    if (g.sun.y <= -0.01) { return 0.0; }
    if (pv(P_SHADOW_STRENGTH) <= 0.001) { return 1.0; }
    let w = ray_trust(q);
    if (w <= 0.001) { return 1.0; }
    return mix(1.0, sun_ray_mist(q), w);
}

// Closest-hit hardware RT intersection result against world_as (trees) + char_as (dynamic characters)
struct RtTlasHit {
    hit: bool,
    t: f32,
    kind: u32, // 0 = miss, 1 = tree crown, 2 = character, 3 = tree bark
    pos: vec3<f32>,
    alb: vec3<f32>,
    nrm: vec3<f32>,
}

fn trace_tlas_ray(o: vec3<f32>, d: vec3<f32>, tmin: f32, tmax: f32, mask: u32) -> RtTlasHit {
    var res = RtTlasHit(false, tmax, 0u, o + d * tmax, vec3<f32>(0.0), vec3<f32>(0.0, 1.0, 0.0));
    if (g.rt.w < 0.5) { return res; }
    var hit_char = false;
    var best_t = tmax;
    var custom = 0u;
    var o2w1y = 1.0;
    var o2w3 = vec3<f32>(0.0);
    var side = vec3<f32>(0.0);
    if ((mask & 0x01u) != 0u) {
        var rq: ray_query;
        rayQueryInitialize(&rq, world_as, RayDesc(0x1u, mask, tmin, best_t, o, d));
        while (rayQueryProceed(&rq)) {}
        let isect = rayQueryGetCommittedIntersection(&rq);
        if (isect.kind != RAY_QUERY_INTERSECTION_NONE) {
            res.hit = true;
            best_t = isect.t;
            custom = isect.instance_custom_data;
            o2w1y = isect.object_to_world[1].y;
            o2w3 = isect.object_to_world[3];
            if ((custom & RT_HOME_TAG) != 0u) {
                let s = home_side(isect.primitive_index, (custom & 0x200000u) != 0u);
                let m = isect.world_to_object;
                side = vec3<f32>(dot(m[0], s), dot(m[1], s), dot(m[2], s));
            }
        }
    }
    if ((mask & 0x02u) != 0u) {
        var rq_c: ray_query;
        rayQueryInitialize(&rq_c, char_as, RayDesc(0x1u, mask, tmin, best_t, o, d));
        while (rayQueryProceed(&rq_c)) {}
        let isect_c = rayQueryGetCommittedIntersection(&rq_c);
        if (isect_c.kind != RAY_QUERY_INTERSECTION_NONE) {
            res.hit = true;
            hit_char = true;
            best_t = isect_c.t;
            custom = isect_c.instance_custom_data;
        }
    }
    if (!res.hit) { return res; }
    res.t = best_t;
    res.pos = o + d * best_t;
    if (hit_char) {
        res.kind = 2u;
        // Character silhouette proxy: warm skin/cloth blend with subtle limb variation
        let ci = f32(custom & 7u);
        let cloth = mix(vec3<f32>(0.18, 0.24, 0.34), vec3<f32>(0.42, 0.28, 0.20), fract(ci * 0.37));
        let skin = vec3<f32>(0.48, 0.33, 0.24);
        let face_mix = smoothstep(0.65, 0.95, fract(res.pos.y * 0.55));
        res.alb = mix(cloth, skin, face_mix * 0.45);
        res.nrm = normalize(vec3<f32>(-d.x, 0.35, -d.z));
    } else if ((custom & RT_HOME_TAG) != 0u) {
        res.kind = 3u;
        let c = vec3<f32>(f32(custom & 127u), f32((custom >> 7u) & 127u), f32((custom >> 14u) & 127u)) * (1.0 / 127.0);
        res.alb = c * c;
        let n = side * inverseSqrt(max(dot(side, side), 1.0e-12));
        res.nrm = select(n, -n, dot(n, d) > 0.0);
    } else {
        let v = custom & 15u;
        let sc = o2w1y;
        let root_y = o2w3.y;
        // Approximate bark vs crown using scale-normalized local height above tree root
        let h_rel = (res.pos.y - root_y) * (1.0 / max(sc, 0.1));
        let is_crown = select(smoothstep(1.8, 4.8, h_rel), 1.0, g.vcol[v].w > 6.5);
        res.kind = select(3u, 1u, is_crown > 0.5);
        let bark_c = vec3<f32>(0.14, 0.105, 0.075);
        if (is_crown > 0.001) {
            lg_v = v;
            lg_y = res.pos.y;
            let tint = f32((custom >> 4u) & 511u) * (1.0 / 511.0);
            let leaf_c = leaf_grade(g.vcol[v].rgb * 0.88, tint, res.pos.xz);
            res.alb = mix(bark_c, leaf_c, is_crown);
        } else {
            res.alb = bark_c;
        }
        // Outward crown normal estimate biased upward for realistic bounce/sky capture
        let center = vec3<f32>(o2w3.x, root_y + max(g.variants[v].y * 0.7, 3.0) * sc, o2w3.z);
        let out_v = res.pos - center;
        let out_l2 = dot(out_v, out_v);
        var crown_n = vec3<f32>(0.0, 1.0, 0.0);
        if (out_l2 > 0.04) { crown_n = out_v * inverseSqrt(out_l2); }
        let mn = mix(-d, crown_n, 0.65) + vec3<f32>(0.0, 0.28, 0.0);
        res.nrm = mn * inverseSqrt(max(dot(mn, mn), 1.0e-12));
    }
    return res;
}

