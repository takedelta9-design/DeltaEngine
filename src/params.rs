// Live parameters. One table drives everything: the uniform the shaders read (`pv(P_NAME)`), the on-screen panel in `fly`,
// the `params.txt` file and the `P="name=value,..."` environment override. Add a row here and it shows up everywhere.
use glam::Vec3;

pub struct PDef {
    pub name: &'static str,
    pub group: &'static str,
    pub def: f32,
    pub min: f32,
    pub max: f32,
    pub regen: bool, // changes the shape of the world: trees and maps are regenerated
}
const fn p(name: &'static str, group: &'static str, def: f32, min: f32, max: f32) -> PDef {
    PDef { name, group, def, min, max, regen: false }
}
const fn w(name: &'static str, def: f32, min: f32, max: f32) -> PDef {
    PDef { name, group: "World (regenerates)", def, min, max, regen: true }
}
pub const PARAMS: &[PDef] = &[
    p("sun_elev", "Sun and sky", 38.0, -6.0, 90.0),
    p("sun_azim", "Sun and sky", 38.0, 0.0, 360.0),
    p("sun_power", "Sun and sky", 1.0, 0.0, 3.0),
    p("sky_power", "Sun and sky", 1.0, 0.0, 3.0),
    p("bounce", "Sun and sky", 1.5, 0.0, 3.0),
    p("air", "Atmosphere", 1.0, 0.0, 4.0),
    p("haze", "Atmosphere", 1.0, 0.0, 12.0),
    p("haze_height", "Atmosphere", 1200.0, 100.0, 6000.0),
    p("fog", "Atmosphere", 0.0, 0.0, 6.0),
    p("fog_height", "Atmosphere", 60.0, 5.0, 600.0),
    p("mist", "Atmosphere", 1.0, 0.0, 6.0),
    p("cloud_cover", "Clouds", 0.42, 0.0, 1.0),
    p("cloud_scale", "Clouds", 1.0, 0.3, 4.0),
    p("cloud_speed", "Clouds", 1.0, 0.0, 30.0),
    p("cloud_shadow", "Clouds", 0.6, 0.0, 1.0),
    p("exposure", "Camera", 0.0, -4.0, 4.0),
    p("auto_exposure", "Camera", 0.7, 0.0, 1.0),
    p("local_exposure", "Camera", 0.35, 0.0, 0.8),
    p("contrast", "Camera", 1.0, 0.6, 1.6),
    p("saturation", "Camera", 1.0, 0.0, 2.0),
    p("warmth", "Camera", 0.0, -1.0, 1.0),
    p("vignette", "Camera", 0.25, 0.0, 1.0),
    p("hour_colour", "Camera", 1.0, 0.0, 1.5), // how far morning, noon, evening and night get colours of their own (post.wgsl)
    p("bloom", "Camera", 0.35, 0.0, 1.5),
    p("fov", "Camera", 60.0, 20.0, 110.0),
    p("leaf_hue", "Trees", 0.0, -1.0, 1.0),
    p("leaf_sat", "Trees", 0.70, 0.0, 2.0),
    p("leaf_bright", "Trees", 1.0, 0.3, 2.5),
    p("leaf_glow", "Trees", 1.0, 0.0, 4.0),
    p("tree_ao", "Trees", 1.0, 0.0, 1.5),
    p("colour_var", "Trees", 1.0, 0.0, 2.0),
    p("wind", "Trees", 1.0, 0.0, 3.0),
    p("shadow_strength", "Shadows", 1.0, 0.0, 1.0),
    p("shadow_soft", "Shadows", 1.0, 0.3, 4.0),
    p("contact_ao", "Shadows", 1.0, 0.0, 1.5),
    p("waves", "Ground and water", 1.0, 0.0, 4.0),
    p("water_clarity", "Ground and water", 1.0, 0.15, 6.0),
    p("dryness", "Ground and water", 0.0, 0.0, 1.0),
    p("wetness", "Ground and water", 0.0, 0.0, 1.0),
    p("grass_green", "Ground and water", 1.0, 0.0, 2.0),
    p("grass_height", "Ground and water", 0.42, 0.0, 2.5),
    p("grass_density", "Ground and water", 1.0, 0.0, 1.0),
    p("grass_detail", "Ground and water", 1.0, 0.0, 1.0),
    p("ground_detail", "Ground and water", 1.0, 0.0, 3.0),
    p("debris", "Ground and water", 1.0, 0.0, 3.0),
    p("spom", "Ground and water", 1.0, 0.0, 1.0),
    p("tessellation", "Ground and water", 1.0, 0.0, 1.0),
    p("tex_scale", "Ground and water", 1.0, 0.3, 10.0),
    p("snow_line", "Ground and water", 620.0, 0.0, 2000.0),
    w("sea_level", 0.0, -150.0, 300.0),
    w("mountains", 1.0, 0.0, 2.5),
    w("hills", 1.0, 0.2, 2.5),
    w("forest_cover", 0.5, 0.0, 1.0),
    w("tree_line", 330.0, 40.0, 1500.0),
    w("rivers", 1.0, 0.0, 1.0),
    w("lakes", 1.0, 0.0, 1.5),
    w("cliffs", 1.0, 0.0, 1.1),
    w("bumps", 1.0, 0.0, 2.5),    // hummocks, hollows and banks of 1 to 10 m
    w("temperature", 0.0, -0.6, 0.6),
    w("moisture", 0.0, -0.6, 0.6),
    p("refl_scale", "Ray Tracing", 1.0, 0.5, 4.0),
    p("rt_gi", "Ray Tracing", 1.0, 0.0, 2.5),
    p("cloud_vol", "Clouds", 1.0, 0.3, 2.0),
    p("underwater_rays", "Ground and water", 1.0, 0.0, 2.5),
    w("stands", 1.0, 0.0, 1.0),   // how much a wood is a patchwork of stands of different age (0: the even wood of before)
];
pub const NP: usize = 68;
const fn count_regen() -> usize {
    let mut i = 0;
    let mut n = 0;
    while i < PARAMS.len() {
        if PARAMS[i].regen {
            n += 1;
        }
        i += 1;
    }
    n
}
pub const WORLD_KEY_LEN: usize = count_regen();

#[inline]
pub fn index(name: &str) -> Option<usize> {
    PARAMS.iter().position(|d| d.name == name)
}
// `const P_SUN_ELEV: u32 = 0u;` for every row, prepended to every shader
pub fn wgsl_prelude() -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(PARAMS.len() * 32);
    for (i, d) in PARAMS.iter().enumerate() {
        let _ = writeln!(s, "const P_{}: u32 = {}u;", d.name.to_uppercase(), i);
    }
    s += &format!("const P_GEN: u32 = {}u;\n", NP - 1); // not a setting: counts how often the world was made anew
    s
}

#[derive(Clone, Copy, PartialEq)]
pub struct Params {
    pub v: [f32; NP],
}
impl Default for Params {
    fn default() -> Self {
        let mut v = [0.0; NP];
        for (i, d) in PARAMS.iter().enumerate() {
            v[i] = d.def;
        }
        Params { v }
    }
}
#[test]
fn params_take_numbers_only() {
    let mut p = Params::default();
    let was = (p.get("hills"), p.get("fov"));
    p.apply_text("hills = nan\nfov = inf");
    p.set("hills", f32::NEG_INFINITY);
    assert_eq!((p.get("hills"), p.get("fov")), was);
}
impl Params {
    #[inline]
    pub fn get(&self, name: &str) -> f32 {
        self.v[index(name).unwrap_or_else(|| panic!("no parameter {}", name))]
    }
    #[inline]
    pub fn set(&mut self, name: &str, x: f32) -> bool {
        match index(name) {
            Some(i) => {
                // ("nan" and "inf" read as numbers, and clamp lets the first through)
                if x.is_finite() {
                    self.v[i] = x.clamp(PARAMS[i].min, PARAMS[i].max);
                }
                true
            }
            None => false,
        }
    }
    // "name=value" pairs separated by commas or newlines; '#' starts a comment. Returns the names it set.
    pub fn apply_text(&mut self, text: &str) -> Vec<String> {
        let mut done = Vec::new();
        // the comment goes first: it may have commas in it
        for item in text.lines().flat_map(|l| l.split('#').next().unwrap_or("").split([',', ';'])) {
            let item = item.trim();
            if let Some((k, val)) = item.split_once('=') {
                if let Ok(x) = val.trim().parse::<f32>() {
                    let key = k.trim();
                    if self.set(key, x) {
                        done.push(key.to_string());
                    } else {
                        eprintln!("unknown parameter '{}'", key);
                    }
                }
            }
        }
        done
    }
    pub fn to_text(&self) -> String {
        use std::fmt::Write;
        let mut s = String::with_capacity(PARAMS.len() * 28 + 160);
        s.push_str("# treeworld parameters (edit by hand or with the panel in `fly`; F5 saves, F9 loads)\n");
        let mut group = "";
        for (i, d) in PARAMS.iter().enumerate() {
            if d.group != group {
                group = d.group;
                let _ = write!(s, "\n# {}\n", group);
            }
            let _ = writeln!(s, "{} = {}", d.name, self.v[i]);
        }
        s
    }
    pub fn relief_diff(&self, other: &Params) -> bool {
        for (i, d) in PARAMS.iter().enumerate() {
            if self.v[i] == other.v[i] {
                continue;
            }
            if matches!(d.group, "Sun and sky" | "Atmosphere" | "Clouds" | "Camera" | "Shadows" | "Ray Tracing")
                || matches!(d.name, "waves" | "water_clarity" | "underwater_rays" | "wind" | "leaf_glow" | "tree_ao" | "tessellation")
            {
                continue;
            }
            return true;
        }
        false
    }
    // does the other one change what grows and lies on the land and moves on the sea; does it change the light, apart from where the sun stands
    pub fn differs(&self, other: &Params) -> (bool, bool) {
        let mut o = (false, false);
        for (_, d) in PARAMS.iter().enumerate().filter(|(i, _)| self.v[*i] != other.v[*i]) {
            match d.group {
                "Camera" => {}
                _ if matches!(d.name, "sun_elev" | "sun_azim") => {}
                "Sun and sky" | "Atmosphere" | "Clouds" | "Shadows" | "Ray Tracing" => o.1 = true,
                _ => o.0 = true,
            }
        }
        o
    }
    // is its sun somewhere else, more than a step along its way
    pub fn sun_jumps(&self, other: &Params) -> bool {
        self.sun_dir().normalize().dot(other.sun_dir().normalize()) < 0.9996
    }
    pub fn world_key(&self) -> [f32; WORLD_KEY_LEN] {
        let mut out = [0.0f32; WORLD_KEY_LEN];
        let mut k = 0;
        for (i, d) in PARAMS.iter().enumerate() {
            if d.regen {
                out[k] = self.v[i];
                k += 1;
            }
        }
        out
    }
    #[inline]
    pub fn sun_dir(&self) -> Vec3 {
        let (se, ce) = self.get("sun_elev").to_radians().sin_cos();
        let (sa, ca) = self.get("sun_azim").to_radians().sin_cos();
        Vec3::new(ce * ca, se, ce * sa)
    }
}

// ---------------------------------------------------------------- atmosphere on the CPU
// The same model as common.wgsl (`scatter`), used once per frame to work out how bright the sun and the sky are for the surfaces.
const BETA_R: Vec3 = Vec3::new(5.8e-6, 13.5e-6, 33.1e-6);
const H_R: f32 = 8000.0;
const BETA_M: f32 = 8.0e-6;
const BETA_F: f32 = 4.0e-4;
pub const SUN_E: f32 = 20.0;
const OZONE_K: Vec3 = Vec3::new(0.0098, 0.0282, 0.0013);

#[derive(Clone, Copy, PartialEq)]
struct Atm {
    air: f32,
    haze: f32,
    fog: f32,
    hm: f32,
    hf: f32,
    sun_pow: f32,
    sky_pow: f32,
}
impl Atm {
    #[inline]
    fn from(p: &Params) -> Self {
        Self {
            air: p.get("air"),
            haze: p.get("haze"),
            fog: p.get("fog"),
            hm: p.get("haze_height"),
            hf: p.get("fog_height"),
            sun_pow: p.get("sun_power"),
            sky_pow: p.get("sky_power"),
        }
    }
}

#[inline]
fn phi(x: f32) -> f32 {
    if x < 1e-3 { 1.0 - 0.5 * x } else { (1.0 - (-x).exp()) / x }
}
#[inline]
fn dens_int(ya: f32, yb: f32, l: f32, h: f32) -> f32 {
    let lo = ya.min(yb).max(0.0);
    l * (-lo / h).exp() * phi((yb - ya).abs() / h)
}
#[inline]
fn airmass(sy: f32) -> f32 {
    if sy < 0.0 {
        return 38.0 * (-sy * 30.0).exp();
    }
    let z = sy.clamp(0.0, 1.0).acos().to_degrees();
    1.0 / (sy + 0.50572 * (96.07995 - z).powf(-1.6364))
}
#[inline]
fn vexp(v: Vec3) -> Vec3 {
    Vec3::new(v.x.exp(), v.y.exp(), v.z.exp())
}
#[inline]
fn sun_trans_atm(a: Atm, am: f32, ozone_term: Vec3, y: f32) -> Vec3 {
    let yy = y.max(0.0);
    let od = BETA_R * (a.air * H_R * (-yy / H_R).exp()) + Vec3::splat(BETA_M * 1.1 * a.haze * a.hm * (-yy / a.hm).exp());
    // the ozone high above takes orange and green out of a low sun: that is what keeps the evening sky blue overhead and not green
    vexp(-od * am - ozone_term)
}
pub fn sun_trans(p: &Params, sun_y: f32, y: f32) -> Vec3 {
    let a = Atm::from(p);
    let am = airmass(sun_y);
    let ozone = OZONE_K * (a.air * am.min(14.0));
    sun_trans_atm(a, am, ozone, y)
}
pub fn frame_atmo(p: &Params, sun_y: f32) -> ([f32; 4], [f32; 4], [f32; 4], [f32; 4]) {
    let a = Atm::from(p);
    let am = airmass(sun_y);
    let ozone = OZONE_K * (a.air * am.min(14.0));
    let tr_r = BETA_R * (a.air * H_R);
    let tr_m = BETA_M * 1.1 * a.haze * a.hm;
    let e_sun = SUN_E * a.sun_pow;
    let cloud_tr = sun_trans_atm(a, am, ozone, 2600.0); // CLOUD_Y in common.wgsl
    (
        [am, tr_m, 1.0 / a.hm, 1.0 / a.hf],
        [ozone.x, ozone.y, ozone.z, e_sun],
        [tr_r.x, tr_r.y, tr_r.z, a.air],
        [cloud_tr.x, cloud_tr.y, cloud_tr.z, 0.0],
    )
}
fn sky_air_atm(a: Atm, sun: Vec3, am: f32, ozone: Vec3, ms: Vec3, y0: f32, d: Vec3, n: usize) -> Vec3 {
    let d = Vec3::new(d.x, d.y.max(0.0), d.z).normalize();
    let top = 60000.0f32;
    let y0 = y0.clamp(0.0, top - 100.0);
    let tmax = ((top - y0) / d.y.max(1e-5)).min(4.0e6);
    let cs = d.dot(sun);
    let pr = 0.0597 * (1.0 + cs * cs);
    let gm = 0.76f32;
    let pm = (1.0 - gm * gm) / (4.0 * std::f32::consts::PI * (1.0 + gm * gm - 2.0 * gm * cs).powf(1.5));
    let pf = 0.6 * pm + 0.4 * 0.0796;
    let e_sun = SUN_E * a.sun_pow;
    let inv_n = 1.0 / n as f32;
    let (mut tr, mut ins, mut t0) = (Vec3::ONE, Vec3::ZERO, 0.0f32);
    for i in 1..=n {
        let f = i as f32 * inv_n;
        let t1 = tmax * f * f;
        let l = t1 - t0;
        let (ya, yb) = (y0 + d.y * t0, y0 + d.y * t1);
        let sr = BETA_R * (a.air * dens_int(ya, yb, l, H_R));
        let sm = BETA_M * a.haze * dens_int(ya, yb, l, a.hm);
        let sf = BETA_F * a.fog * dens_int(ya, yb, l, a.hf);
        let tau = sr + Vec3::splat(sm * 1.1 + sf);
        let ys = ya + (yb - ya) * 0.3;
        let src = e_sun * sun_trans_atm(a, am, ozone, ys) * (sr * pr + Vec3::splat(sm * pm + sf * pf)) + ms * (sr + Vec3::splat(sm + sf));
        let e = vexp(-tau);
        ins += tr * src * (Vec3::ONE - e) / tau.max(Vec3::splat(1e-7));
        tr *= e;
        t0 = t1;
    }
    ins
}
pub fn sky_air(p: &Params, sun: Vec3, ms: Vec3, y0: f32, d: Vec3, n: usize) -> Vec3 {
    let a = Atm::from(p);
    let am = airmass(sun.y);
    let ozone = OZONE_K * (a.air * am.min(14.0));
    sky_air_atm(a, sun, am, ozone, ms, y0, d, n)
}
#[derive(Clone, Copy)]
pub struct Light {
    pub sun_rad: Vec3,
    pub amb_sky: Vec3,
    pub amb_gnd: Vec3,
    pub ms: Vec3,
    pub exposure: f32,
}
#[derive(Clone, Copy, PartialEq)]
struct LightKey {
    a: Atm,
    sun: Vec3,
    y: f32,
    auto_exp: f32,
    exp_p: f32,
}
#[inline]
fn luma(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}
fn light_raw_atm(a: Atm, sun: Vec3, y: f32) -> (Vec3, Vec3, Vec3, Vec3) {
    let e_sun = SUN_E * a.sun_pow;
    let am = airmass(sun.y);
    let ozone = OZONE_K * (a.air * am.min(14.0));
    let am_hi = airmass(sun.y.max(0.02));
    let ozone_hi = OZONE_K * (a.air * am_hi.min(14.0));
    // light scattered more than once: it fills the sky and the shade, and keeps twilight from going black
    let high = sun_trans_atm(a, am_hi, ozone_hi, 9000.0);
    let twilight = (1.0 - (sun.y * 6.0).clamp(0.0, 1.0)) * ((sun.y + 0.20) * 5.0).clamp(0.0, 1.0);
    let ms = (e_sun * sun_trans_atm(a, am, ozone, 1500.0) * 0.10 + e_sun * high * Vec3::new(0.010, 0.016, 0.034) * twilight) * a.sky_pow + Vec3::new(0.0010, 0.0016, 0.0035);
    let sun_rad = e_sun * sun_trans_atm(a, am, ozone, y) / std::f32::consts::PI * (sun.y * 12.0 + 0.4).clamp(0.0, 1.0);
    // mean sky radiance over the upper hemisphere, cosine weighted
    let flat = Vec3::new(sun.x, 0.0, sun.z).normalize_or_zero();
    let side = Vec3::new(-flat.z, 0.0, flat.x);
    let mut acc = sky_air_atm(a, sun, am, ozone, ms, y, Vec3::Y, 8);
    let mut wsum = 1.0;
    for (dir, wt) in [(flat, 0.5), (-flat, 0.5), (side, 0.5), (-side, 0.5)] {
        acc += sky_air_atm(a, sun, am, ozone, ms, y, (dir * 0.80 + Vec3::Y * 0.60).normalize(), 8) * wt;
        wsum += wt;
    }
    let amb_sky = acc / wsum * 1.35 * a.sky_pow;
    // light that has bounced between clouds, land and leaves has lost part of the blue of the open sky
    let amb_sky = amb_sky.lerp(Vec3::splat(luma(amb_sky)), 0.35) * 1.20;
    let amb_gnd = (sun_rad * sun.y.max(0.0) + amb_sky) * Vec3::new(0.11, 0.12, 0.06) * 0.95;
    (sun_rad, amb_sky, amb_gnd, ms)
}
// 0 by day, 1 in the night, from the sine of the sun's height (post.wgsl has the same line)
pub fn night(sun_y: f32) -> f32 {
    let t = ((sun_y + 0.08) / 0.12).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}
pub fn light(p: &Params, sun: Vec3, cam_y: f32) -> Light {
    static K_REF: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    let y = cam_y.clamp(0.0, 3000.0);
    let a = Atm::from(p);
    let auto_exp = p.get("auto_exposure");
    let exp_p = p.get("exposure");
    let lkey = LightKey { a, sun, y, auto_exp, exp_p };
    thread_local! {
        static CACHE: std::cell::RefCell<Option<(LightKey, Light)>> = const { std::cell::RefCell::new(None) };
    }
    if let Some(hit) = CACHE.with(|c| c.borrow().as_ref().and_then(|&(k, v)| (k == lkey).then_some(v))) {
        return hit;
    }
    let key = |sr: Vec3, sy: f32, a: Vec3| luma(sr) * sy.max(0.0) * 0.6 + luma(a);
    let k_ref = *K_REF.get_or_init(|| {
        let rs = Vec3::new(0.62, 0.62, 0.48).normalize();
        let (r0, r1, _, _) = light_raw_atm(Atm::from(&Params::default()), rs, 0.0);
        key(r0, rs.y, r1)
    });
    let (sun_rad, amb_sky, amb_gnd, ms) = light_raw_atm(a, sun, y);
    // exposure follows the light: a reference midday keeps its look, dusk and dawn are lifted part of the way
    let k_now = if (a.sun_pow - 1.0).abs() < 1e-6 && (a.sky_pow - 1.0).abs() < 1e-6 {
        key(sun_rad, sun.y, amb_sky)
    } else {
        let mut q = a;
        q.sun_pow = 1.0;
        q.sky_pow = 1.0;
        let (c0, c1, _, _) = light_raw_atm(q, sun, y);
        key(c0, sun.y, c1)
    }
    .max(1e-4);
    let auto = (k_ref / k_now).powf(auto_exp).min(400.0);
    // the eye does not make day of the night: once the sun is under, less is made up for it. Lamps are set against the exposure and keep their strength
    let out = Light { sun_rad, amb_sky, amb_gnd, ms, exposure: 0.38 * auto * 2f32.powf(exp_p) * (1.0 - 0.26 * night(sun.y)) };
    CACHE.with(|c| *c.borrow_mut() = Some((lkey, out)));
    out
}

#[test]
fn params_comment_runs_to_the_end_of_the_line() {
    let mut p = Params::default();
    let was = p.get("fov");
    assert_eq!(p.apply_text("# note, fov = 100; fov = 101\nhills = 2, bumps = 1 # fov = 102"), ["hills", "bumps"]);
    assert_eq!(p.get("fov"), was);
}
