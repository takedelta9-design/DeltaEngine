// The small plants beyond their meshes: one quad each, showing a blend of the three baked views around the direction it is seen from, each shifted
// by its own baked depth so they agree. Lit by fl_shade like the mesh. After propscom.wgsl, floracom.wgsl and flora.wgsl; florabake.wgsl makes
// the pictures. Two passes like the meshes: what each covers, then the light for what is left in front. Their depth is that of the quad, so the
// card can tell before it runs the second one.
@group(0) @binding(188) var<storage, read> fimps: array<u32>;
@group(0) @binding(190) var fia: texture_2d_array<f32>;                    // colour, coverage: the kinds, then those without blossom and bare
@group(0) @binding(191) var fib: texture_2d_array<f32>;                    // normal, depth, petals; half as large
@group(0) @binding(189) var fis: sampler;
const FV_T: f32 = 96.0;            // texels per side of a view
struct FI {
    @invariant @builtin(position) pos: vec4<f32>,
    @location(0) q: vec4<f32>,                              // on the quad, from the middle, in the ball of the pictures; w: metres above its foot
    @location(1) uv01: vec4<f32>,
    @location(2) uv2: vec2<f32>,
    @location(3) wp: vec3<f32>,                             // from the camera
    @location(4) @interpolate(flat) par01: vec4<f32>,       // how far a view shifts per unit of depth
    @location(5) @interpolate(flat) par2: vec4<f32>,        // and the turn of the plant: cos, sin
    @location(6) @interpolate(flat) w: vec3<f32>,
    @location(7) @interpolate(flat) cells: vec3<u32>,
    @location(8) @interpolate(flat) v: vec3<f32>,           // towards the camera, in the ball
    @location(9) @interpolate(flat) out: vec3<f32>,         // the same way in metres of the world, one unit of depth long
    @location(10) @interpolate(flat) year: vec4<f32>,
    @location(11) @interpolate(flat) env: vec4<f32>,        // species, a number of its own, snow, 0
    @location(12) @interpolate(flat) misc: vec4<f32>,       // fade, forest, sunlight past hills and clouds, size
}
@vertex
fn vs_fimp(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> FI {
    let slot = fimps[ii];
    let a = fslots[slot * 2u];
    let b = fslots[slot * 2u + 1u];
    let sp = a.w & 255u;
    let f = finfo[sp];
    let big = fl_big(slot);
    let sc = bitcast<f32>(b.x);
    let rnd = bitcast<f32>(b.y);
    let p = bitcast<vec3<f32>>(a.xyz);
    let cq = g.cam_pos.xyz - p;
    let dist = length(cq);
    let year = fl_year(f, rnd, p.y);
    let r = max(f.size.x, 0.5 * f.size.y) * sc;
    let yaw = f32((a.w >> 8u) & 4095u) * (6.2831853 / 4096.0);
    let s = sin(yaw);
    let c = cos(yaw);
    // grown as far as fl_point lets it, and a little broader where fewer of them stand for all
    let up = max(year.x, 0.02);
    let wide = (0.55 + 0.45 * up) * fl_wide(dist, big);
    let grow = vec3<f32>(wide, up, wide) * sc;
    let S = f.half.xyz * grow;
    let mid = f.mid.xyz * grow;
    let v = normalize((vec3<f32>(c * cq.x - s * cq.z, cq.y, s * cq.x + c * cq.z) - mid) / S);
    let Q = pview_frame(v);
    let corner = vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    let q = Q.x * corner.x + Q.y * corner.y;
    var o: FI;
    // the cell of the view grid the direction falls in, and its nearer triangle
    let gp = pview_grid(v);
    let c0 = min(floor(gp), vec2<f32>(f32(PV_N) - 2.0));
    let fr = gp - c0;
    let side = select(vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), fr.x >= fr.y);
    o.w = vec3<f32>(1.0 - max(fr.x, fr.y), abs(fr.x - fr.y), min(fr.x, fr.y));
    let cs = array<vec2<f32>, 3>(c0, c0 + side, c0 + 1.0);
    var uv = array<vec2<f32>, 3>();
    var pr = array<vec2<f32>, 3>();
    for (var k = 0; k < 3; k++) {
        let F = pview_frame(pview_dir(cs[k]));
        let vf = max(dot(v, F.z), 0.3);
        pr[k] = vec2<f32>(dot(v, F.x), dot(v, F.y)) * (1.0 / vf);
        uv[k] = vec2<f32>(dot(q, F.x), dot(q, F.y)) - dot(q, F.z) * pr[k];
    }
    o.uv01 = vec4<f32>(uv[0], uv[1]);
    o.uv2 = uv[2];
    o.par01 = vec4<f32>(pr[0], pr[1]);
    o.par2 = vec4<f32>(pr[2], c, s);
    o.cells = vec3<u32>(u32(cs[0].x + cs[0].y * f32(PV_N)), u32(cs[1].x + cs[1].y * f32(PV_N)), u32(cs[2].x + cs[2].y * f32(PV_N)));
    o.v = v;
    let lo = S * v;
    o.out = vec3<f32>(c * lo.x + s * lo.z, lo.y, c * lo.z - s * lo.x);
    // the corner in the world, with the slope and the wind of fl_point
    let l = mid + S * q;
    o.q = vec4<f32>(q, l.y);
    var w = vec3<f32>(c * l.x + s * l.z, l.y, c * l.z - s * l.x);
    let gr = unpack2x16snorm(b.z);
    let water = u32(f.land.w) == 6u;
    // (half of it at the foot: it runs evenly to the top here, and a fern on a steep slope must not lie down along it)
    if (!water) { w.y += 0.5 * dot(gr, w.xz) * exp(-max(l.y, 0.0) / max(0.5 * f.size.y * sc, 0.02)); }
    let kw = pv(P_WIND) * f.tint.w;
    if (kw > 0.0) {
        let gu = gust_at(p.xz);
        let tm = g.cam_pos.w;
        let tall = max(f.size.y * sc, 0.05);
        let h = clamp(l.y / tall, 0.0, 1.2);
        let ph = dot(p.xz, vec2<f32>(1.7, 2.3)) + rnd * 6.28;
        let beat = 3.4 / sqrt(0.4 + tall);
        w += (vec3<f32>(0.92, 0.0, 0.39) * (0.05 + 0.26 * gu) + vec3<f32>(sin(tm * beat + ph), 0.0, cos(tm * beat * 0.83 + ph)) * (0.018 + 0.05 * gu)) * (h * h * tall * kw);
    }
    o.wp = w - cq;
    o.pos = to_clip(o.wp);
    // The lower corners lie under the ground. There the depth is that of the ground in front of it, no further than the plant reaches, and
    // between them and the upper ones it runs evenly: so the quad leans against the plant and the ground never cuts it off
    let lift = 0.04 + 0.0006 * dist;
    let gs = select(gr, vec2<f32>(0.0), water);
    let gw = w.y - dot(gs, w.xz) - lift;
    let gc = cq.y - dot(gs, cq.xz) - lift;
    if (gw < 0.0) {
        let least = 1.0 - min(1.5 * S.x / dist, 0.6);
        let t = select(least, max(gc / max(gc - gw, 1.0e-4), least), gc > 0.0);
        o.pos.z /= t;                                                      // (z of the clip space is the same everywhere: the depth goes as 1 / w)
    }
    if (year.x < 0.03) { o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0); }
    o.year = year;
    let sl = lw_lines(p.xz).y;
    o.env = vec4<f32>(f32(sp), rnd, smoothstep(sl - 40.0, sl + 90.0, p.y), 0.0);
    let ln = fl_near(r, big);
    let reach = fl_reach(r, big, a.w >> 28u, rnd);
    let land = land_light(p);
    o.misc = vec4<f32>(min(1.0 - smoothstep(0.86 * reach, reach, dist), fade_in(ln, ln * 1.35, dist)), f32((a.w >> 20u) & 255u) / 255.0, land.x * land.y, r);
    return o;
}
fn fimp_at(c: vec2<f32>, cell: u32, edge: f32) -> vec2<f32> {
    return (vec2<f32>(f32(cell & 7u), f32(cell >> 3u)) + clamp(pview_uv(c), vec2<f32>(edge), vec2<f32>(1.0 - edge))) * 0.125;
}
fn fimp_col(at: vec2<f32>, layer: i32, lod: f32) -> vec4<f32> {
    let t = textureSampleLevel(fia, fis, at, layer, lod);
    return vec4<f32>(t.rgb * t.a, t.a);
}
// texels per pixel, in the middle between across and up: a plant seen from the side is squeezed more one way than the other
fn fimp_lod(dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    return clamp(0.25 * log2(max(dot(dx, dx) * dot(dy, dy), 1.0e-16)) + log2(FV_T * 0.5 * PV_PAD) - 0.5, 0.0, 5.0);
}
struct FSee { c: vec3<f32>, cov: f32, n: vec3<f32>, up: f32, petal: f32 }
fn fimp_see(in: FI, lod: f32, all: bool) -> FSee {
    let sp = i32(in.env.x + 0.5);
    let plain = i32(finfo[sp].half.w);
    let bare = i32(finfo[sp].mid.w);
    var base = array<vec2<f32>, 3>(in.uv01.xy, in.uv01.zw, in.uv2);
    var par = array<vec2<f32>, 3>(in.par01.xy, in.par01.zw, in.par2.xy);
    // the nearest view counts for more than its share: three halves of a flower are a blur
    var wk = in.w * in.w;
    wk /= wk.x + wk.y + wk.z;
    var cl = in.cells;
    // a dozen pixels of plant: the nearest view will do
    if (lod > 2.6) {
        let m = max(wk.x, max(wk.y, wk.z));
        wk = select(select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 1.0, 0.0), wk.y == m), vec3<f32>(1.0, 0.0, 0.0), wk.x == m);
    }
    let lb = max(lod - 1.0, 0.0);
    let edge = min(0.5 * exp2(ceil(max(lod, 1.0))) / FV_T, 0.45);
    var o: FSee;
    for (var k = 0; k < 3; k++) {
        if (wk[k] < 0.02) { continue; }
        var uv = base[k];
        if (lod < 2.6 && dot(par[k], par[k]) > 1.0e-4) {
            uv += par[k] * (textureSampleLevel(fib, fis, fimp_at(uv, cl[k], edge), sp, lb).z * 2.0 - 1.0);
        }
        let at = fimp_at(uv, cl[k], edge);
        var t = fimp_col(at, sp, lod);
        if (plain >= 0 && in.year.z < 0.999) { t = mix(fimp_col(at, plain, lod), t, in.year.z); }
        if (bare >= 0 && in.year.w < 0.999) { t = mix(fimp_col(at, bare, lod), t, in.year.w); }
        if (t.a <= 0.001) { continue; }
        o.cov += t.a * wk[k];
        if (!all) { continue; }
        let tb = textureSampleLevel(fib, fis, at, sp, lb);
        let w = wk[k] * t.a;
        let fz = pview_dir(vec2<f32>(f32(cl[k] & 7u), f32(cl[k] >> 3u)));
        o.c += t.rgb * wk[k];
        o.n += poct_dec(tb.xy * 2.0 - 1.0) * w;
        o.petal += tb.w * w;
        o.up += (tb.z * 2.0 - 1.0 - dot(in.q.xyz, fz)) / max(dot(in.v, fz), 0.3) * w;
    }
    return o;
}
@fragment
fn fs_fimp_pre(in: FI) -> @location(0) vec4<f32> {
    let lod = fimp_lod(dpdx(in.uv01.xy), dpdy(in.uv01.xy));
    var cov = fimp_see(in, lod, false).cov;
    if (finfo[u32(in.env.x + 0.5)].mid.w < 0.0) { cov *= mix(0.55, 1.0, in.year.w); }
    // close by the edge of a leaf, far off the share of the pixel that is plant
    let k = clamp(lod * 0.4, 0.0, 1.0);
    let cover = clamp((cov - mix(0.36, 0.02, k)) / mix(0.28, 0.60, k), 0.0, 1.0);
    let al = fade_alpha(in.pos.xy, cover * in.misc.x);
    if (al <= 0.0) { discard; }
    return vec4<f32>(0.0, 0.0, 0.0, al);
}
@fragment
fn fs_fimp(in: FI) -> @location(0) vec4<f32> {
    let lod = fimp_lod(dpdx(in.uv01.xy), dpdy(in.uv01.xy));
    let see = fimp_see(in, lod, true);
    if (see.cov <= 0.0) { discard; }
    let k = 1.0 / see.cov;
    let sp = u32(in.env.x + 0.5);
    let f = finfo[sp];
    // the colours of the day, as in fl_leaf
    var c = see.c * k;
    let l = luma(c);
    c = mix(c, f.tint.rgb * mix(vec3<f32>(0.85, 0.95, 0.9), vec3<f32>(1.1, 1.0, 0.9), in.env.y) * clamp(l / 0.11, 0.25, 1.7), in.year.y * (1.0 - see.petal * k * 0.8));
    if (f.mid.w < 0.0) { c = mix(vec3<f32>(0.085, 0.062, 0.045) * (0.4 + 4.0 * l), c, in.year.w); }
    let up = clamp(see.up * k, -1.0, 1.0);
    let dw = in.wp + in.out * up;
    let hy = max(in.q.w + in.out.y * up, 0.0);
    let dist = length(dw);
    let nl = see.n;
    var n = vec3<f32>(in.par2.z * nl.x + in.par2.w * nl.z, nl.y, in.par2.z * nl.z - in.par2.w * nl.x);
    n *= inverseSqrt(max(dot(n, n), 1.0e-12));
    let ng = n;
    n = normalize(mix(n, vec3<f32>(0.0, 1.0, 0.0), 0.55 * smoothstep(12.0, 45.0, dist)) + vec3<f32>(0.0, 1.0e-4, 0.0));
    let env = vec4<f32>(0.0, 0.0, in.env.z * smoothstep(0.0, 0.3, n.y), 0.25 + 0.5 * in.env.y);
    return vec4<f32>(fl_shade(dw, hy, ng, n, c * f.more.w, 0.75, env, in.misc, dist, dw / dist), 1.0);
}
