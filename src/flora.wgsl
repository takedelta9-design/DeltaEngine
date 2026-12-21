// Draws the small plants. After propscom.wgsl, props.wgsl (whose light they share) and floracom.wgsl.
@group(0) @binding(180) var<storage, read> fslots: array<vec4<u32>>;
@group(0) @binding(181) var<storage, read> finfo: array<Flora>;
@group(0) @binding(182) var<storage, read> flist: array<u32>;
@group(0) @binding(183) var<uniform> fsel: vec4<u32>;                // x: number of species, y: sun map (2 = the view)
@group(0) @binding(185) var falb: texture_2d_array<f32>;
@group(0) @binding(186) var fnrm: texture_2d_array<f32>;
@group(0) @binding(187) var fsmp: sampler;
struct FIn { @location(0) pos: vec3<f32>, @location(1) nor: vec3<f32>, @location(2) tan: vec3<f32>, @location(3) uv: vec2<f32>, @location(4) col: vec4<f32> }
struct FV {
    @invariant @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,                            // from the camera
    @location(1) n: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) col: vec3<f32>,
    @location(4) hy: f32,
    @location(5) @interpolate(flat) year: vec4<f32>,
    @location(6) @interpolate(flat) env: vec4<f32>,        // species, a number of its own, snow, 0
    @location(7) @interpolate(flat) misc: vec4<f32>,       // fade, forest, sunlight past hills and clouds, size
}
struct FP { p: vec3<f32>, q: vec3<f32>, n: vec3<f32>, r: f32, sc: f32, sp: u32, rnd: f32, year: vec4<f32>, under: f32 }
// solid parts (material 0) read the sheet directly, cards as the leaves of trees do: here both the second way
fn fl_uv(v: FIn) -> vec2<f32> { return select(v.uv, vec2<f32>(2.0 * v.uv.x - 1.0, 1.0 - v.uv.y), v.col.a < 0.002); }
fn fl_point(v: FIn, slot: u32) -> FP {
    let a = fslots[slot * 2u];
    let b = fslots[slot * 2u + 1u];
    var o: FP;
    o.sp = a.w & 255u;
    let f = finfo[o.sp];
    o.sc = bitcast<f32>(b.x);
    o.rnd = bitcast<f32>(b.y);
    o.under = f32((a.w >> 20u) & 255u) / 255.0;
    o.p = bitcast<vec3<f32>>(a.xyz);
    o.year = fl_year(f, o.rnd, o.p.y);
    o.r = max(f.size.x, 0.5 * f.size.y) * o.sc;
    let yaw = f32((a.w >> 8u) & 4095u) * (6.2831853 / 4096.0);
    let s = sin(yaw);
    let c = cos(yaw);
    let rot = mat3x3<f32>(vec3<f32>(c, 0.0, -s), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(s, 0.0, c));
    let up = o.year.x;
    o.q = rot * (v.pos * vec3<f32>(0.55 + 0.45 * up, up, 0.55 + 0.45 * up)) * o.sc;
    o.n = rot * v.nor;
    if (u32(f.land.w) != 6u) {
        let gr = unpack2x16snorm(b.z);
        o.q.y += dot(gr, o.q.xz) * exp(-max(o.q.y, 0.0) / max(0.25 * f.size.y * o.sc, 0.02));       // the foot follows the slope
    }
    // wind: a tall stalk bends from the foot, and everything trembles a little
    let k = pv(P_WIND) * f.tint.w;
    if (k > 0.0) {
        let gu = gust_at(o.p.xz);
        let tm = g.cam_pos.w;
        let tall = max(f.size.y * o.sc, 0.05);
        let h = clamp(o.q.y / tall, 0.0, 1.2);
        let ph = dot(o.p.xz, vec2<f32>(1.7, 2.3)) + o.rnd * 6.28;
        let beat = 3.4 / sqrt(0.4 + tall);
        o.q += (vec3<f32>(0.92, 0.0, 0.39) * (0.05 + 0.26 * gu) + vec3<f32>(sin(tm * beat + ph), 0.0, cos(tm * beat * 0.83 + ph)) * (0.018 + 0.05 * gu)) * (h * h * tall * k);
        o.q += vec3<f32>(sin(tm * 5.1 + o.q.x * 9.0 + ph), 0.5 * sin(tm * 6.3 + o.q.z * 11.0), cos(tm * 4.7 + o.q.z * 9.0 + ph)) * (h * 0.010 * k * (0.4 + gu) * min(tall, 1.0));
    }
    // feet and legs push it aside
    if (u32(f.land.w) != 5u) {
        for (var ti = 0u; ti < 4u; ti++) {
            let sp = g.touch[ti];
            if (sp.w <= 0.01) { continue; }
            let d3 = o.p + o.q - sp.xyz;
            let dl = length(d3.xz);
            let rad = sp.w + 0.30;
            if (dl < rad && abs(d3.y) < 1.1) {
                let w = (1.0 - smoothstep(0.0, rad, dl)) * (1.0 - smoothstep(0.3, 1.1, abs(d3.y))) * min(max(o.q.y, 0.0) * 1.8, 1.0);
                let out = select(vec2<f32>(1.0, 0.0), d3.xz / dl, dl > 0.005);
                o.q += vec3<f32>(out.x * 0.36, -0.20 * max(o.q.y, 0.0), out.y * 0.36) * w;
            }
        }
    }
    return o;
}
@vertex
fn vs_flora(v: FIn, @builtin(instance_index) ii: u32) -> FV {
    let slot = flist[ii];
    let f = fl_point(v, slot);
    var o: FV;
    let dist = length(f.p - g.cam_pos.xyz);
    o.wp = (f.p - g.cam_pos.xyz) + f.q;
    o.pos = to_clip(o.wp);
    if (f.year.x < 0.03) { o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0); }
    o.n = f.n;
    o.uv = fl_uv(v);
    o.col = v.col.rgb;
    o.hy = max(f.q.y, 0.0);
    o.year = f.year;
    let sl = lw_lines(f.p.xz).y;
    o.env = vec4<f32>(f32(f.sp), f.rnd, smoothstep(sl - 40.0, sl + 90.0, f.p.y), 0.0);
    let l = fl_near(f.r, fl_big(slot));
    let k = fade_out(l, l * 1.35, dist);               // floraimp.wgsl goes on from there
    let land = land_light(f.p);
    o.misc = vec4<f32>(k, f.under, land.x * land.y, f.r);
    return o;
}
struct Leaf { c: vec4<f32>, petal: f32 }
// the picture of the plant as it is on this day. uv as in the meshes of trees: -1..1 across, 0..1 up
fn fl_leaf(uv: vec2<f32>, sp: u32, year: vec4<f32>, rnd: f32, dux: vec2<f32>, duy: vec2<f32>) -> Leaf {
    let f = finfo[sp];
    let kind = u32(f.land.w);
    let st = vec2<f32>((uv.x + 1.0) * 0.5, 1.0 - uv.y);
    var o: Leaf;
    o.c = textureSampleGrad(falb, fsmp, st, i32(sp), dux, duy);
    if (f.more.y >= 0.0 && year.w < 1.0) {
        // leaf by leaf: each patch of the sheet goes on a day of its own
        let t = textureSampleGrad(falb, fsmp, st, i32(f.more.y), dux, duy);
        if (vnoise(uv * 23.0 + vec2<f32>(rnd * 40.0, 3.0)) * 0.98 + 0.01 > year.w) { o.c = t; return o; }
    }
    let c = o.c.rgb;
    let m = max(c.r, max(c.g, c.b));
    let green = max(c.g, 1.0e-3) / max(max(c.r, c.b), 1.0e-3);
    o.petal = 0.0;
    if (f.when.z >= 0.0 && kind != 4u) {
        o.petal = (1.0 - smoothstep(0.90, 1.04, green)) * smoothstep(0.10, 0.22, m);
        if (kind == 0u && f.size.y < 2.0) {
            o.c = vec4<f32>(mix(c, vec3<f32>(0.105, 0.085, 0.045) * (0.5 + 1.5 * m), o.petal * (1.0 - year.z) * step(0.15, max(c.b, c.r) - c.g)), o.c.a);
        } else if (kind != 5u && kind != 0u) { o.c.a *= 1.0 - o.petal * (1.0 - year.z); }
    }
    let l = luma(o.c.rgb);
    o.c = vec4<f32>(mix(o.c.rgb, f.tint.rgb * mix(vec3<f32>(0.85, 0.95, 0.9), vec3<f32>(1.1, 1.0, 0.9), rnd) * clamp(l / 0.11, 0.25, 1.7), year.y * (1.0 - o.petal * 0.8)), o.c.a);
    if (f.more.y < 0.0 && year.w < 1.0) {
        // no picture of the bare twigs: the leaves thin out and leave brown stalks
        o.c = vec4<f32>(mix(vec3<f32>(0.085, 0.062, 0.045) * (0.4 + 4.0 * l), o.c.rgb, year.w), o.c.a * mix(0.55, 1.0, smoothstep(year.w - 0.2, year.w + 0.2, 1.0 - vnoise(uv * 31.0 + vec2<f32>(rnd * 17.0, 9.0)))));
    }
    return o;
}
@fragment
fn fs_flora(in: FV) -> @location(0) vec4<f32> {
    let dux = dpdx(in.uv);
    let duy = dpdy(in.uv);
    let qx = dpdx(in.wp);
    let qy = dpdy(in.wp);
    let sp = u32(in.env.x + 0.5);
    let sx = dux * vec2<f32>(0.5, -1.0);
    let sy = duy * vec2<f32>(0.5, -1.0);
    let lf = fl_leaf(in.uv, sp, in.year, in.env.y, sx, sy);
    let dw = in.wp;
    let dist = length(dw);
    let dd = dw / dist;
    var n = normalize(in.n);
    if (dot(n, dd) > 0.0) { n = -n; }
    let ng = n;
    let nm = textureSampleGrad(fnrm, fsmp, vec2<f32>((in.uv.x + 1.0) * 0.5, 1.0 - in.uv.y), i32(sp), sx, sy).xyz;
    let near = 1.0 - smoothstep(12.0, 45.0, dist);
    let tu = cross(qy, n) * dux.x + cross(n, qx) * duy.x;
    let tv = cross(qy, n) * dux.y + cross(n, qx) * duy.y;
    let tl = max(dot(tu, tu), dot(tv, tv));
    if (near > 0.0 && tl > 1.0e-20) {
        let m = (nm.xy * 2.0 - 1.0) * near;
        let det = sign(dot(cross(qx, qy), n));
        let front = sign(dot(n, cross(tu, tv)));
        n = normalize((tu * m.x + tv * m.y) * (det * front / sqrt(tl)) + n * sqrt(max(1.0 - dot(m, m), 0.04)));
    }
    // seen from afar a low plant is lit like the ground it covers
    n = normalize(mix(n, vec3<f32>(0.0, 1.0, 0.0), 0.55 * (1.0 - near)));
    let alb = in.col * lf.c.rgb * finfo[sp].more.w;
    let env = vec4<f32>(0.0, 0.0, in.env.z * smoothstep(0.0, 0.3, n.y), 0.25 + 0.5 * in.env.y);
    return vec4<f32>(fl_shade(in.wp, in.hy, ng, n, alb, mix(0.75, nm.z, near), env, in.misc, dist, dd), 1.0);
}
// first pass: what of a pixel a plant covers. fs_flora then lights only what is left in front
@fragment
fn fs_flora_pre(in: FV) -> @location(0) vec4<f32> {
    let s = vec2<f32>(0.5, -1.0);
    let a = fl_leaf(in.uv, u32(in.env.x + 0.5), in.year, in.env.y, dpdx(in.uv) * s, dpdy(in.uv) * s).c.a;
    let k = smoothstep(4.0, 30.0, length(in.wp));
    let cover = smoothstep(mix(0.30, 0.14, k), mix(0.62, 0.40, k), a);
    let fade = fade_alpha(in.pos.xy, in.misc.x * cut_k(in.wp));
    if (fade <= 0.0 || cover <= 0.0) { discard; }
    return vec4<f32>(0.0, 0.0, 0.0, cover * fade);
}
// prop_shade for a plant that keeps its own colours
fn fl_shade(rel: vec3<f32>, hy0: f32, ng: vec3<f32>, n: vec3<f32>, tint: vec3<f32>, rough0: f32, env: vec4<f32>, misc: vec4<f32>, dist: f32, dd: vec3<f32>) -> vec3<f32> {
    let wp = world_of(rel);
    let hy = max(hy0, 0.0);                  // a leaf may reach below the ground: exp(-hy) must not grow without end there
    var alb = tint * (0.80 + 0.40 * env.w);
    alb = mix(alb, vec3<f32>(0.80, 0.83, 0.88), env.z);
    let wet = pv(P_WETNESS);
    alb *= mix(1.0, 0.72, wet);
    let rough = mix(max(rough0, 0.35), 0.28, wet * 0.8);
    var ao = mix(0.50, 1.0, smoothstep(0.0, 0.10 + 0.30 * min(misc.w, 1.0), hy));
    ao *= 1.0 - 0.45 * (0.5 - 0.5 * n.y) * exp(-hy / (0.10 + 0.22 * min(misc.w, 1.2)));
    let sun = g.sun.xyz;
    let fq = wp.xz - sun.xz / max(sun.y, 0.2) * (9.0 + hy);
    let fleck = smoothstep(0.50, 0.78, vnoise(fq * 1.1) * 0.55 + vnoise(fq * 2.9 + vec2<f32>(31.0, 7.0)) * 0.45) * smoothstep(0.35, 0.65, vnoise(fq * 0.23));
    var ray = 1.0;
    if (dist < 14.0) { ray = sun_vis(wp + ng * 0.06, wp.xz * 19.3); } else { ray = sun_vis_cheap(wp + ng * 0.06); }
    let sv_rt = max(ray, (0.07 + 0.55 * fleck) * misc.y);
    let vis = shadow_k(min(sv_rt, near_sun(rel + ng * 0.015))) * misc.z;
    let gi = gi_at(wp, max(hy, 0.1) + 0.3, n);
    let ndl = max(dot(n, sun), 0.0);
    let sss = max(dot(dd, sun), 0.0);
    var col = alb * ((sun_col() * leaf_sun(n, sun) + sun_col() * albedo_glow() * (sss * sss * sss * pv(P_LEAF_GLOW))) * vis + leaf_amb_of(gi, n) * ao);
    let hv = normalize(sun - dd);
    let ndh = max(dot(n, hv), 0.0);
    let a2 = max(rough * rough, 0.05);
    let a4 = a2 * a2;
    let den = ndh * ndh * (a4 - 1.0) + 1.0;
    col += sun_col() * (min(a4 / (den * den) * 0.25 * 0.04, 1.0) * ndl * vis * ao);
    return fogged(col, dist, dd);
}
// its shadow on the ground close by
struct FS { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) @interpolate(flat) sp: u32, @location(2) @interpolate(flat) year: vec4<f32>, @location(3) @interpolate(flat) rnd: f32 }
@vertex
fn vs_fsun(v: FIn, @builtin(instance_index) ii: u32) -> FS {
    let f = fl_point(v, flist[ii]);
    var o: FS;
    o.pos = near_at(fsel.y, f.p, f.q);
    if (f.year.x < 0.03) { o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0); }
    o.uv = fl_uv(v);
    o.sp = f.sp;
    o.year = f.year;
    o.rnd = f.rnd;
    return o;
}
@fragment
fn fs_fsun(in: FS) {
    let s = vec2<f32>(0.5, -1.0);
    if (fl_leaf(in.uv, in.sp, in.year, in.rnd, dpdx(in.uv) * s, dpdy(in.uv) * s).c.a < 0.35) { discard; }
}
