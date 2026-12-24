// Hair styles. A thousand guide hairs start on the scalp, run the way the style combs them, lie on the head, the neck and the shoulders and
// hang where nothing holds them. Every strand that is drawn (comb.wgsl) is rooted in the scalp too and runs between its three nearest guides.
use crate::human::{Data, Rest};
use glam::Vec3;

#[derive(Clone, Copy, PartialEq)]
pub enum Way {
    Fall,       // away from the parting, then down
    Whorl,      // out from the crown, the way it grows
    Back,
    Up,
    Out,        // straight away from the skin
    Pony,
    Bun,
    Braid,
    TwinPony,   // pigtails
    TwinBun,    // space buns
    TwinBraid,  // twin braids
    HalfUp,     // upper half tied back into a pony, lower half flows free
    SideBraid,  // asymmetric braid swept over the left shoulder
}
pub const WAYS: [(&str, Way); 13] = [
    ("falls", Way::Fall), ("crown", Way::Whorl), ("back", Way::Back), ("up", Way::Up),
    ("out", Way::Out), ("ponytail", Way::Pony), ("bun", Way::Bun), ("braid", Way::Braid),
    ("pigtails", Way::TwinPony), ("space buns", Way::TwinBun), ("twin braids", Way::TwinBraid),
    ("half-up", Way::HalfUp), ("side braid", Way::SideBraid),
];
#[derive(Clone, Copy, PartialEq)]
pub struct Style {
    pub name: &'static str,
    pub way: Way,
    len: [f32; 4],    // metres: top, front, sides, back
    fade: f32,        // how much the sides go down to nothing
    strip: f32,       // only this far from the middle is long
    cut: f32,         // cut level at this height on the modelled head
    bangs: f32,       // how long the fringe is, 0 none
    part: f32,        // where the parting lies, metres to the left of the middle
    vol: f32,         // how high it lies on the head
    stand: f32,       // how steeply it leaves the skin
    grav: f32,
    tie: f32,         // how high it is tied, on the modelled head
    wave: [f32; 2],   // how wide, how long
    curl: [f32; 2],
    clump: f32,
    frizz: f32,
    loose: f32,       // how freely it swings
    tube: f32,        // radius of a lock that stays together
    thick: f32,       // how many strands
    width: f32,
}
const S: Style = Style { name: "", way: Way::Fall, len: [0.05; 4], fade: 0.0, strip: 0.1, cut: 0.56, bangs: 0.0, part: 0.0, vol: 0.008, stand: 0.5, grav: 0.35, tie: 0.82, wave: [0.0, 0.1], curl: [0.0, 0.03], clump: 0.35, frizz: 1.0, loose: 1.0, tube: 0.0, thick: 1.0, width: 0.000125 };
pub const STYLES: [Style; 38] = [
    Style { name: "buzz cut", way: Way::Whorl, len: [0.007, 0.007, 0.005, 0.005], vol: 0.003, stand: 1.2, grav: 0.0, clump: 0.0, frizz: 0.4, ..S },
    Style { name: "crew cut", way: Way::Whorl, len: [0.020, 0.024, 0.009, 0.008], fade: 1.0, vol: 0.012, stand: 1.3, grav: 0.0, clump: 0.25, frizz: 0.6, ..S },
    Style { name: "textured crop", way: Way::Whorl, len: [0.045, 0.055, 0.012, 0.010], fade: 1.0, vol: 0.010, stand: 0.6, grav: 0.18, clump: 0.65, ..S },
    Style { name: "side part", len: [0.085, 0.095, 0.026, 0.020], part: 0.036, vol: 0.013, stand: 0.7, grav: 0.16, clump: 0.35, frizz: 0.6, loose: 0.6, ..S },
    Style { name: "slicked back", way: Way::Back, len: [0.13, 0.15, 0.07, 0.05], vol: 0.007, stand: 0.35, grav: 0.20, clump: 0.55, frizz: 0.3, loose: 0.4, ..S },
    Style { name: "quiff", way: Way::Up, len: [0.042, 0.062, 0.013, 0.010], fade: 1.0, vol: 0.02, stand: 0.5, grav: 0.0, clump: 0.55, frizz: 0.7, loose: 0.4, ..S },
    Style { name: "mohawk", way: Way::Up, len: [0.075, 0.070, 0.004, 0.004], fade: 1.0, strip: 0.024, vol: 0.02, stand: 1.4, grav: 0.0, clump: 0.6, frizz: 0.5, loose: 0.35, ..S },
    Style { name: "pixie", len: [0.080, 0.095, 0.042, 0.034], part: 0.034, vol: 0.011, stand: 0.6, grav: 0.22, clump: 0.6, ..S },
    Style { name: "curly top", way: Way::Out, len: [0.060, 0.065, 0.010, 0.008], fade: 1.0, vol: 0.02, grav: 0.0, curl: [0.0055, 0.022], clump: 0.85, frizz: 1.2, loose: 0.5, ..S },
    Style { name: "bowl cut", way: Way::Whorl, len: [0.19; 4], cut: 0.750, bangs: 0.10, vol: 0.010, stand: 0.4, clump: 0.2, frizz: 0.4, ..S },
    Style { name: "bob", len: [0.24; 4], cut: 0.640, part: 0.030, vol: 0.012, clump: 0.28, frizz: 0.42, ..S },
    Style { name: "bob, fringe", len: [0.24; 4], cut: 0.634, bangs: 0.098, vol: 0.012, clump: 0.25, frizz: 0.35, ..S },
    Style { name: "layers", len: [0.25, 0.24, 0.24, 0.22], part: 0.012, vol: 0.016, stand: 0.8, wave: [0.006, 0.13], clump: 0.55, ..S },
    Style { name: "long straight", len: [0.44, 0.40, 0.38, 0.34], vol: 0.010, grav: 0.4, frizz: 0.42, ..S },
    Style { name: "long waves", len: [0.42, 0.38, 0.36, 0.33], part: 0.026, vol: 0.016, stand: 0.8, wave: [0.011, 0.10], clump: 0.65, frizz: 0.65, ..S },
    Style { name: "long curls", len: [0.34, 0.30, 0.30, 0.27], part: 0.020, vol: 0.024, stand: 1.0, grav: 0.3, curl: [0.0085, 0.038], clump: 0.90, frizz: 0.90, ..S },
    Style { name: "afro", way: Way::Out, len: [0.085, 0.080, 0.070, 0.065], vol: 0.02, grav: 0.0, curl: [0.0028, 0.011], frizz: 1.85, loose: 0.25, ..S },
    Style { name: "short coils", way: Way::Out, len: [0.028, 0.026, 0.020, 0.018], vol: 0.02, grav: 0.0, curl: [0.0022, 0.009], clump: 0.65, loose: 0.2, ..S },
    Style { name: "locs", len: [0.28, 0.26, 0.26, 0.24], vol: 0.014, stand: 0.9, clump: 0.0, frizz: 0.45, loose: 0.8, tube: 0.0036, ..S },
    Style { name: "ponytail", way: Way::Pony, len: [0.30; 4], tie: 0.822, vol: 0.004, stand: 0.25, clump: 0.22, frizz: 0.45, ..S },
    Style { name: "bun", way: Way::Bun, len: [0.34; 4], tie: 0.835, vol: 0.004, stand: 0.25, clump: 0.20, frizz: 0.48, ..S },
    Style { name: "long braid", way: Way::Braid, len: [0.40; 4], tie: 0.700, vol: 0.004, stand: 0.25, clump: 0.20, frizz: 0.35, ..S },
    // --- new hairstyles ---
    Style { name: "french bob", len: [0.22; 4], cut: 0.668, bangs: 0.076, vol: 0.015, stand: 0.55, grav: 0.32, wave: [0.003, 0.14], clump: 0.38, frizz: 0.35, ..S },
    Style { name: "wolf cut", len: [0.30, 0.24, 0.27, 0.29], bangs: 0.095, part: 0.006, vol: 0.022, stand: 0.95, grav: 0.32, wave: [0.009, 0.095], clump: 0.72, frizz: 0.95, loose: 1.15, ..S },
    Style { name: "curtain bangs", len: [0.40, 0.36, 0.35, 0.33], bangs: 0.125, part: 0.0, vol: 0.016, stand: 0.72, grav: 0.36, wave: [0.007, 0.13], clump: 0.58, frizz: 0.50, ..S },
    Style { name: "shoulder shag", len: [0.27, 0.23, 0.25, 0.25], part: 0.022, vol: 0.020, stand: 0.85, wave: [0.010, 0.088], clump: 0.74, frizz: 0.85, loose: 1.10, ..S },
    Style { name: "long sleek", len: [0.49, 0.46, 0.44, 0.42], part: 0.0, vol: 0.007, stand: 0.32, grav: 0.50, clump: 0.48, frizz: 0.22, loose: 0.95, width: 0.000130, ..S },
    Style { name: "beach waves", len: [0.38, 0.34, 0.34, 0.32], part: 0.018, vol: 0.019, stand: 0.80, wave: [0.014, 0.082], clump: 0.68, frizz: 0.78, loose: 1.12, ..S },
    Style { name: "spiral ringlets", len: [0.32, 0.28, 0.28, 0.26], part: 0.012, vol: 0.026, stand: 1.05, grav: 0.28, curl: [0.0095, 0.032], clump: 0.94, frizz: 0.65, loose: 0.85, ..S },
    Style { name: "afro puff", way: Way::Bun, len: [0.30; 4], tie: 0.842, vol: 0.008, stand: 0.45, curl: [0.0052, 0.014], clump: 0.55, frizz: 1.45, loose: 0.45, ..S },
    Style { name: "high ponytail", way: Way::Pony, len: [0.42; 4], tie: 0.845, vol: 0.004, stand: 0.22, wave: [0.006, 0.14], clump: 0.30, frizz: 0.42, loose: 1.25, ..S },
    Style { name: "low ponytail", way: Way::Pony, len: [0.34; 4], tie: 0.708, vol: 0.009, stand: 0.38, wave: [0.004, 0.15], clump: 0.38, frizz: 0.48, loose: 0.95, ..S },
    Style { name: "messy bun", way: Way::Bun, len: [0.38; 4], tie: 0.828, vol: 0.011, stand: 0.52, wave: [0.006, 0.08], clump: 0.52, frizz: 1.05, loose: 0.65, ..S },
    Style { name: "space buns", way: Way::TwinBun, len: [0.30; 4], tie: 0.838, vol: 0.006, stand: 0.35, clump: 0.28, frizz: 0.55, loose: 0.45, ..S },
    Style { name: "pigtails", way: Way::TwinPony, len: [0.30; 4], tie: 0.795, vol: 0.006, stand: 0.35, wave: [0.005, 0.13], clump: 0.32, frizz: 0.50, loose: 1.18, ..S },
    Style { name: "twin braids", way: Way::TwinBraid, len: [0.36; 4], tie: 0.715, vol: 0.005, stand: 0.30, clump: 0.24, frizz: 0.38, loose: 1.05, ..S },
    Style { name: "half-up pony", way: Way::HalfUp, len: [0.38, 0.34, 0.34, 0.34], tie: 0.818, vol: 0.011, stand: 0.55, grav: 0.36, wave: [0.007, 0.12], clump: 0.45, frizz: 0.52, loose: 1.08, ..S },
    Style { name: "side braid", way: Way::SideBraid, len: [0.42; 4], tie: 0.692, vol: 0.006, stand: 0.32, clump: 0.22, frizz: 0.36, loose: 1.05, ..S },
];
// the sliders of a style: name, group, smallest, largest, how much finer it is at the small end, and how to say it
pub struct Knob {
    pub name: &'static str,
    pub group: usize,
    pub lo: f32,
    pub hi: f32,
    pub bend: f32,
    unit: (f32, &'static str),
}
pub const GROUPS: [&str; 5] = ["length and cut", "shape", "waves and curls", "strands", "movement"];
const fn k(name: &'static str, group: usize, lo: f32, hi: f32, bend: f32, scale: f32, unit: &'static str) -> Knob {
    Knob { name, group, lo, hi, bend, unit: (scale, unit) }
}
pub const KNOBS: [Knob; 22] = [
    k("length top", 0, 0.002, 0.50, 2.4, 100.0, " cm"),
    k("length front", 0, 0.002, 0.50, 2.4, 100.0, " cm"),
    k("length sides", 0, 0.001, 0.50, 2.4, 100.0, " cm"),
    k("length back", 0, 0.001, 0.50, 2.4, 100.0, " cm"),
    k("level cut", 0, 0.56, 0.80, 1.0, 0.0, ""),
    k("fringe", 0, 0.0, 0.14, 1.0, 100.0, " cm"),
    k("fade", 0, 0.0, 1.0, 1.0, 100.0, "%"),
    k("strip", 0, 0.010, 0.10, 1.0, 0.0, ""),
    k("parting", 1, -0.06, 0.06, 1.0, 100.0, " cm"),
    k("volume", 1, 0.0, 0.06, 1.6, 1000.0, " mm"),
    k("lift at roots", 1, 0.0, 1.6, 1.0, 100.0, "%"),
    k("weight", 1, 0.0, 0.8, 1.0, 125.0, "%"),
    k("tie height", 1, 0.69, 0.848, 1.0, 0.0, ""),
    k("wave size", 2, 0.0, 0.022, 1.0, 1000.0, " mm"),
    k("wave length", 2, 0.03, 0.20, 1.0, 100.0, " cm"),
    k("curl size", 2, 0.0, 0.014, 1.4, 1000.0, " mm"),
    k("curl length", 2, 0.008, 0.08, 1.4, 1000.0, " mm"),
    k("clumps", 2, 0.0, 1.0, 1.0, 100.0, "%"),
    k("frizz", 2, 0.0, 3.0, 1.0, 33.4, "%"),
    k("locs", 2, 0.0, 0.007, 1.0, 1000.0, " mm"),
    k("amount", 3, 0.15, 1.5, 1.0, 100.0, "%"),
    k("thickness", 3, 0.00006, 0.00026, 1.0, 1e6, " um"),
];
pub const LOOSE: (f32, f32) = (0.0, 1.5);
impl Style {
    // long enough to reach neck or shoulders
    pub fn falls(&self) -> bool {
        self.len.iter().any(|l| *l > 0.08)
    }
    pub fn knob(&mut self, i: usize) -> &mut f32 {
        match i {
            0..=3 => &mut self.len[i],
            4 => &mut self.cut,
            5 => &mut self.bangs,
            6 => &mut self.fade,
            7 => &mut self.strip,
            8 => &mut self.part,
            9 => &mut self.vol,
            10 => &mut self.stand,
            11 => &mut self.grav,
            12 => &mut self.tie,
            13 => &mut self.wave[0],
            14 => &mut self.wave[1],
            15 => &mut self.curl[0],
            16 => &mut self.curl[1],
            17 => &mut self.clump,
            18 => &mut self.frizz,
            19 => &mut self.tube,
            20 => &mut self.thick,
            21 => &mut self.width,
            _ => &mut self.loose,
        }
    }
    pub fn say(mut self, i: usize) -> String {
        let (v, n) = (*self.knob(i), &KNOBS[i]);
        match i {
            4 if v < 0.565 => "off".into(),
            7 if v > 0.095 => "off".into(),
            5 | 13 | 15 | 19 if v < n.hi * 0.01 => "none".into(),
            4 | 7 | 12 => format!("{:.0}%", (v - n.lo) / (n.hi - n.lo) * 100.0),
            _ => format!("{:.*}{}", (n.unit.1 == " cm" || i == 15) as usize, v * n.unit.0, n.unit.1),
        }
    }
    // guides, points on a strand, strands: enough points for its curls, no more strands than the card can carry
    pub fn size(&self) -> (usize, usize, usize) {
        let long = self.len.iter().fold(0.0f32, |a, b| a.max(*b));
        let mut p = if long < 0.010 { 5.0 } else if long < 0.030 { 9.0 } else if long < 0.14 { 17.0 } else if long < 0.28 { 25.0 } else { 29.0f32 };
        if self.curl[0] > 0.0002 {
            p = p.max(long / self.curl[1] * 6.5);
        }
        if self.wave[0] > 0.0005 {
            p = p.max(long / self.wave[1] * 7.0);
        }
        if matches!(self.way, Way::Braid | Way::Bun | Way::TwinBun | Way::TwinBraid | Way::SideBraid) {
            p = 65.0;
        }
        let per = [5, 9, 17, 25, 33, 49, 65].into_iter().find(|x| *x as f32 >= p).unwrap_or(65);
        let count = (90000.0f32.min(1.9e6 / per as f32) * self.thick) as usize / 1000 * 1000;
        (if self.tube > 0.0003 { 230 } else { 1024 }, per, count.max(1000))
    }
}

// ---------------------------------------------------------------- brushes
pub const TOOLS: [&str; 10] = ["look", "comb", "cut", "grow", "shorten", "puff", "flatten", "smooth", "add roots", "shave"];
pub const OPPOSITE: [usize; 10] = [0, 1, 2, 4, 3, 6, 5, 7, 9, 8]; // with Shift
// one touch of a brush. Places are measured from the joint of the head, so it fits another head too
#[derive(Clone, Copy, PartialEq)]
pub struct Dab {
    pub tool: u8, // as in TOOLS
    pub even: bool,
    pub at: Vec3,
    pub by: Vec3, // comb: how far it was drawn; cut: the way the scissors look
    pub r: f32,
    pub force: f32,
}
type Hair = [[f32; 4]; GPER];
fn place(p: &[f32; 4]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}
impl Dab {
    // roots: does this place on the skin get hair (8) or lose it (9)?
    fn covers(&self, p: Vec3) -> bool {
        let r = self.r * self.r;
        p.distance_squared(self.at) < r || self.even && p.distance_squared(self.at * Vec3::new(-1.0, 1.0, 1.0)) < r
    }
    // how near the line from a to b passes, and where on it. Scissors cut through all that lies behind each other, not only a ball
    pub fn meets(&self, a: Vec3, b: Vec3, side: f32) -> (f32, f32) {
        let flip = Vec3::new(side, 1.0, 1.0);
        let (at, way) = (self.at * flip, self.by * flip);
        let (mut v, mut d) = (at - a, b - a);
        if self.tool == 2 && way.length_squared() > 0.5 {
            let deep = (v + d * 0.5 - d).dot(way);
            if !(-0.08..0.04).contains(&deep) {
                return (f32::MAX, 0.0);
            }
            v -= way * v.dot(way);
            d -= way * d.dot(way);
        }
        let u = (v.dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
        ((v - d * u).length(), u)
    }
    fn touch(&self, h: &mut Hair, skin: &Skin, head: Vec3) {
        self.once(h, skin, head, 1.0);
        if self.even {
            self.once(h, skin, head, -1.0);
        }
    }
    fn once(&self, h: &mut Hair, skin: &Skin, head: Vec3, side: f32) {
        if self.tool > 7 {
            return;
        }
        let flip = Vec3::new(side, 1.0, 1.0);
        let (at, by) = (self.at * flip, self.by * flip);
        let _ = at;
        let mut p = h.map(|p| place(&p));
        // every piece between two points counts, or a small brush would fall through a long hair
        let met: [(f32, f32); GPER] = std::array::from_fn(|i| if i > 0 { self.meets(p[i - 1], p[i], side) } else { (f32::MAX, 0.0) });
        let inv_r = 1.0 / self.r;
        let near = |d: f32| { let q = d * inv_r; let q2 = q * q; if q2 < 1.0 { let t = 1.0 - q2; t * t } else { 0.0 } };
        if met.iter().all(|m| m.0 >= self.r) {
            return;
        }
        let seg: [f32; GPER] = std::array::from_fn(|i| if i > 0 { p[i].distance(p[i - 1]) } else { 0.0 });
        let w: [f32; GPER] = std::array::from_fn(|i| if i == 0 { 0.0 } else { near(met[i].0).max(if i + 1 < GPER { near(met[i + 1].0) } else { 0.0 }) });
        let most = w.iter().copied().fold(0.0, f32::max);
        let mut long = 1.0;
        match self.tool {
            1 => (1..GPER).for_each(|i| p[i] += by * (w[i] * 1.6).min(1.0) * self.force.max(0.3)),
            2 => {
                // scissors: what hangs past the middle of the brush falls off
                let i = (1..GPER).min_by(|a, b| met[*a].0.total_cmp(&met[*b].0)).unwrap();
                long = ((i as f32 - 1.0 + met[i].1) / (GPER - 1) as f32).max(0.012);
            }
            3 => long = 1.0 + most * self.force * (0.06 + 0.0025 / seg.iter().sum::<f32>().max(0.004)), // short hair grows by the millimetre
            4 => long = 1.0 - 0.09 * most * self.force,
            5 | 6 => {
                let k = if self.tool == 5 { 0.006 } else { -0.006 } * self.force;
                for i in 1..GPER {
                    if let Some((_, n)) = skin.near(p[i] + head) {
                        p[i] += n * k * w[i];
                    }
                }
            }
            _ => {}
        }
        if self.tool == 2 || self.tool == 4 {
            // the same line, only shorter
            let q = p;
            for i in 1..GPER {
                let f = i as f32 * long;
                let k = (f as usize).min(GPER - 2);
                p[i] = q[k].lerp(q[k + 1], f - k as f32);
            }
        } else {
            let grown = if self.tool == 3 { long } else { 1.0 };
            for i in 1..GPER {
                // as long as it was, and outside the skin
                let d = if self.tool == 3 { place(&h[i]) - place(&h[i - 1]) } else { p[i] - p[i - 1] };
                let mut e = p[i - 1] + d.normalize_or(Vec3::NEG_Y) * seg[i] * grown;
                if let Some((out, n)) = skin.near(e + head) {
                    let high = 0.0012 + 0.0015 * (i as f32 / 4.0).min(1.0);
                    if out < high {
                        e += n * (high - out).min(0.02);
                    }
                }
                p[i] = e;
            }
        }
        for i in 1..GPER {
            h[i] = [p[i].x, p[i].y, p[i].z, h[i][3]];
        }
    }
}
pub const GPER: usize = 17; // points on a guide

// a strand as comb.wgsl reads it. Places are measured from the joint of the head
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Kid {
    g: [u32; 4],    // three guides, its number
    w: [f32; 4],    // their shares, its length
    root: [f32; 4], // w: how much of the guides' length it has
    n: [f32; 4],    // w: a random number
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Info {
    per: u32,
    kind: u32,
    width: f32,
    v0: u32,
    count: u32,
    a: u32,
    b: u32,
    pub guides: u32,
    gper: u32,
    braid: u32,
    clump: f32,
    frizz: f32,
    wave: [f32; 2],
    curl: [f32; 2],
    tube: f32,
    loose: f32,
    pub finish: [f32; 2],
}

struct Root {
    t: [u32; 3],
    b: Vec3,
    q: Vec3, // on the modelled head
    r: [f32; 3],
}
pub struct Groom {
    s: Style,
    pub size: (usize, usize, usize),
    guides: Vec<Root>,
    kids: Vec<Root>,     // first those of a usual hairline, then places elsewhere on the head that can be planted
    usual: [usize; 2],   // how many kids and guides belong to the hairline
    on: Vec<bool>,       // which kids have hair
    pub shown: Vec<bool>, // and which guides
    pub count: usize,    // strands now
    near: Vec<[u32; 8]>, // the guides nearest to each kid
    roots: Vec<Vec3>,    // where the kids stand on this head, from its joint
    skin: Vec<u32>, // what hair can lie on
    ears: Vec<u32>,
    seen: Vec<Vec3>,
    dabs: Vec<Dab>,      // brushed so far
    hat: Option<std::sync::Arc<super::cloth_dress::HatMesh>>, // what it was combed under
    pub hair: Vec<Hair>, // the guides as they are combed and brushed, from the joint of the head
    beside: Vec<[f32; 4]>, // four neighbours of every guide: hair moves together
}

struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16777216.0
    }
}
fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
const MID: Vec3 = Vec3::new(0.0, 0.765, 0.05);
// how far above the hairline a place on the modelled head is: forehead, temples, in front of the ears and round them, nape
fn above(q: Vec3) -> f32 {
    const LINE: [(f32, f32); 21] = [(0.0, 0.788), (10.0, 0.7895), (24.0, 0.789), (33.0, 0.784), (40.0, 0.774), (45.5, 0.761), (50.0, 0.746), (54.5, 0.731), (59.0, 0.718), (65.0, 0.708), (72.0, 0.703), (78.0, 0.705), (82.0, 0.726), (87.0, 0.738), (96.0, 0.737), (101.0, 0.718), (107.0, 0.700), (119.0, 0.682), (145.0, 0.660), (165.0, 0.654), (181.0, 0.652)];
    let a = q.x.abs().atan2(q.z - MID.z).to_degrees();
    let k = LINE.iter().rposition(|l| l.0 <= a).unwrap_or(0).min(LINE.len() - 2);
    let ((a0, y0), (a1, y1)) = (LINE[k], LINE[k + 1]);
    q.y - y0 - (y1 - y0) * ((a - a0) / (a1 - a0)).clamp(0.0, 1.0)
}
// cheeks, chin and neck; the forehead grows what the head grows
fn bearded(q: Vec3) -> bool {
    above(q) < -0.030 && q.y < 0.735
}
// the hair in front of the ears: 1 at its lower end, 0 where the hair of the head begins
fn burns(q: Vec3) -> f32 {
    let a = q.x.abs().atan2(q.z - MID.z).to_degrees();
    if (50.0..86.0).contains(&a) { 1.0 - step(0.718, 0.755, q.y) } else { 0.0 }
}
// how much of the skin's colour the roots hide, for every point of the body
pub fn scalp(d: &Data, s: &Style, r: &Rest, dabs: &[Dab]) -> Vec<f32> {
    let head = r.j[d.bone("head")];
    let dabs: Vec<&Dab> = dabs.iter().filter(|d| d.tool > 7).collect();
    let ear = ears(d);
    (0..d.nb)
        .map(|v| {
            let q = d.pos[v];
            if q.y < 0.575 || ear[v] {
                return 0.0;
            }
            let thin = 0.8 - 0.45 * s.fade * (1.0 - step(0.715, 0.775, q.y));
            let base = step(0.005, 0.020, above(q)) * thin;
            if dabs.is_empty() {
                return base;
            }
            let p = r.p[v] - head;
            let mut full = -1.0f32;
            // soft at the rim of the brush, or a planted patch looks like a stain
            dabs.iter().fold(base, |c, b| {
                let d2_a = p.distance_squared(b.at);
                let d2 = if b.even { d2_a.min(p.distance_squared(b.at * Vec3::new(-1.0, 1.0, 1.0))) } else { d2_a };
                if d2 >= b.r * b.r {
                    return c;
                }
                let k = 1.0 - step(0.45, 1.0, d2.sqrt() / b.r);
                if b.tool == 8 {
                    if full < 0.0 {
                        full = if bearded(q) { 0.22 } else { 0.4 };
                    }
                    c.max(full * k)
                } else {
                    c * (1.0 - k)
                }
            })
        })
        .collect()
}
// the outside of head and body: the insides of mouth, eyes and nose point the wrong way
fn outside(d: &Data, ear: &[bool]) -> Vec<bool> {
    let dir = |q: Vec3| {
        let v = q - MID;
        ((v.x.atan2(v.z) * 14.0).round() as i32, ((v.y / v.length()) * 14.0).round() as i32, v.length())
    };
    let mut far: std::collections::HashMap<(i32, i32), f32> = Default::default();
    for i in (0..d.nb).filter(|i| d.pos[*i].y > 0.645 && !ear[*i]) {
        let (a, b, l) = dir(d.pos[i]);
        let m = far.entry((a, b)).or_default();
        *m = m.max(l);
    }
    (0..d.nb).map(|i| {
        let (a, b, l) = dir(d.pos[i]);
        !ear[i] && (d.pos[i].y <= 0.645 || l > far[&(a, b)] * 0.90)
    }).collect()
}
fn ears(d: &Data) -> Vec<bool> {
    let mut o = vec![false; d.nb];
    for n in ["l-ear-wing-incr", "r-ear-wing-incr"] {
        let m = d.moves(n);
        let most = m.iter().map(|q| q.1).fold(0.0, f32::max);
        m.iter().filter(|q| q.1 > most * 0.12 && (q.0 as usize) < d.nb).for_each(|q| o[q.0 as usize] = true);
    }
    for (v, o) in o.iter_mut().enumerate() {
        let q = d.pos[v];
        let (ey, ez) = ((q.y - 0.710) * (1.0 / 0.031), (q.z - 0.047) * (1.0 / 0.018));
        *o |= q.x.abs() > 0.045 && ey * ey + ez * ez < 1.0;
    }
    o
}

// the skin near a place: how far outside it that is, and the way out
struct Skin<'a> {
    p: &'a [Vec3],
    n: &'a [Vec3],
    lo: Vec3,
    dim: [usize; 3],
    head: Vec<u32>,
    items: Vec<u32>,
    ears: [Vec3; 2],
}
const CELL: f32 = 0.03;
const INV_CELL: f32 = 1.0 / CELL;
impl<'a> Skin<'a> {
    fn new(r: &'a Rest, of: &[u32], ears: [Vec3; 2]) -> Skin<'a> {
        let (lo, hi) = of.iter().fold((Vec3::MAX, Vec3::MIN), |a, i| (a.0.min(r.p[*i as usize]), a.1.max(r.p[*i as usize])));
        let dim = ((hi - lo) * INV_CELL).to_array().map(|x| x as usize + 1);
        let cells = dim[0] * dim[1] * dim[2];
        let mut head = vec![0u32; cells + 1];
        for &i in of {
            let c = ((r.p[i as usize] - lo) * INV_CELL).to_array().map(|x| x as usize);
            head[(c[2] * dim[1] + c[1]) * dim[0] + c[0] + 1] += 1;
        }
        for k in 1..=cells {
            head[k] += head[k - 1];
        }
        let mut cursor = head[..cells].to_vec();
        let mut items = vec![0u32; of.len()];
        for &i in of {
            let c = ((r.p[i as usize] - lo) * INV_CELL).to_array().map(|x| x as usize);
            let bin = (c[2] * dim[1] + c[1]) * dim[0] + c[0];
            let dst = cursor[bin] as usize;
            cursor[bin] += 1;
            items[dst] = i;
        }
        Skin { p: &r.p, n: &r.n, lo, dim, head, items, ears }
    }
    fn near(&self, p: Vec3) -> Option<(f32, Vec3)> {
        let c = ((p - self.lo) * INV_CELL).floor().to_array().map(|x| x as i32);
        let (mut h, mut n, mut sum) = (0.0, Vec3::ZERO, 0.0);
        let on = |k: usize| (c[k] - 1).max(0) as usize..(c[k] + 2).clamp(0, self.dim[k] as i32) as usize;
        for z in on(2) {
            for y in on(1) {
                let row = (z * self.dim[1] + y) * self.dim[0];
                for x in on(0) {
                    let b = row + x;
                    let (a, e) = (self.head[b] as usize, self.head[b + 1] as usize);
                    for &i in &self.items[a..e] {
                        let i = i as usize;
                        let d = p - self.p[i];
                        let w = d.length_squared() + 7e-5; // over a centimetre or so, or short hair shows the facets of the mesh
                        let w = 1.0 / (w * w);
                        h += d.dot(self.n[i]) * w;
                        n += self.n[i] * w;
                        sum += w;
                    }
                }
            }
        }
        (sum > 0.0).then(|| (h / sum, n.normalize_or(Vec3::Y)))
    }
}

struct ImpScalpCache {
    guides: Vec<Root>,
    skin: Vec<u32>,
    ears: Vec<u32>,
}

// Fast (<0.5 ms), zero-GPU-allocation guide hair polylines in head-local space for crowd impostor baking.
pub fn impostor_guides(d: &Data, r: &Rest, head: Vec3, style: &Style) -> Vec<Vec<Vec3>> {
    static CACHE: std::sync::OnceLock<ImpScalpCache> = std::sync::OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        let ear = ears(d);
        let mut tri: Vec<([u32; 3], f32)> = Vec::new();
        let mut sum = 0.0;
        for f in d.face.iter().filter(|f| {
            f.iter().filter(|i| ear[**i as usize]).count() < 2
                && f.iter().all(|i| d.pos[*i as usize].y > 0.632)
                && f.iter().any(|i| above(d.pos[*i as usize]) > -0.010)
        }) {
            for t in [[f[0], f[1], f[2]], [f[0], f[2], f[3]]] {
                let p = t.map(|i| d.pos[i as usize]);
                sum += (p[1] - p[0]).cross(p[2] - p[0]).length();
                tri.push((t, sum));
            }
        }
        let mut rng = Rng(0x9e3779b9);
        let sample_root = |rng: &mut Rng| loop {
            let x = rng.f() * sum;
            let t = tri[tri.partition_point(|t| t.1 < x).min(tri.len() - 1)].0;
            let (mut u, mut v) = (rng.f(), rng.f());
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            let b = Vec3::new(1.0 - u - v, u, v);
            let q = d.pos[t[0] as usize] * b.x + d.pos[t[1] as usize] * b.y + d.pos[t[2] as usize] * b.z;
            if above(q) > -0.002 {
                return Root { t, b, q, r: [rng.f(), rng.f(), rng.f()] };
            }
        };
        let mut guides: Vec<Root> = Vec::with_capacity(96);
        for _ in 0..96 {
            let best = (0..6)
                .map(|_| sample_root(&mut rng))
                .map(|c| (guides.iter().map(|g| g.q.distance_squared(c.q)).fold(1.0, f32::min), c))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap();
            guides.push(best.1);
        }
        let out = outside(d, &ear);
        let nb = d.nb as u32;
        let skin = (0..nb).filter(|i| {
            let p = d.pos[*i as usize];
            p.y > 0.30 && p.x.abs() < 0.24 && out[*i as usize]
        }).collect();
        let ears = (0..nb).filter(|i| ear[*i as usize]).collect();
        ImpScalpCache { guides, skin, ears }
    });

    let at = |o: &Root, v: &[Vec3]| v[o.t[0] as usize] * o.b.x + v[o.t[1] as usize] * o.b.y + v[o.t[2] as usize] * o.b.z;
    let shift = cache.guides.iter().map(|g| at(g, &r.p) - g.q).sum::<Vec3>() / cache.guides.len().max(1) as f32;
    let ears = [-1.0f32, 1.0].map(|side| {
        let l: Vec<Vec3> = cache.ears.iter().map(|i| r.p[*i as usize]).filter(|p| p.x * side > 0.0).collect();
        l.iter().copied().sum::<Vec3>() / l.len().max(1) as f32 - Vec3::X * side * 0.010
    });
    let skin = Skin::new(r, &cache.skin, ears);
    let dummy = Groom {
        s: *style,
        size: (0, 0, 0),
        usual: [0, 0],
        on: vec![],
        shown: vec![],
        count: 0,
        roots: vec![],
        guides: vec![],
        kids: vec![],
        near: vec![],
        skin: vec![],
        ears: vec![],
        seen: vec![],
        dabs: vec![],
        hat: None,
        hair: vec![],
        beside: vec![],
    };
    let axes = dummy.axes(&skin, shift);
    let knots = dummy.knots_for(&skin, shift);
    let sample_idx = [0usize, 3, 6, 9, 12, GPER - 1];
    cache
        .guides
        .iter()
        .map(|g| {
            let h = dummy.grow(g, at(g, &r.p), at(g, &r.n).normalize_or(Vec3::Y), &skin, shift, &axes, &knots);
            sample_idx
                .iter()
                .map(|&k| Vec3::new(h[k][0] - head.x, h[k][1] - head.y, h[k][2] - head.z))
                .collect()
        })
        .collect()
}

impl Groom {
    pub fn new(d: &Data, s: Style) -> Groom {
        let size = s.size();
        let ear = ears(d);
        let mut tri: Vec<([u32; 3], f32)> = Vec::new();
        let mut sum = 0.0;
        for f in d.face.iter().filter(|f| f.iter().filter(|i| ear[**i as usize]).count() < 2 && f.iter().all(|i| d.pos[*i as usize].y > 0.632) && f.iter().any(|i| above(d.pos[*i as usize]) > -0.010)) {
            for t in [[f[0], f[1], f[2]], [f[0], f[2], f[3]]] {
                let p = t.map(|i| d.pos[i as usize]);
                sum += (p[1] - p[0]).cross(p[2] - p[0]).length();
                tri.push((t, sum));
            }
        }
        let mut r = Rng(0x9e3779b9);
        let root = |r: &mut Rng, sure: bool| loop {
            let x = r.f() * sum;
            let t = tri[tri.partition_point(|t| t.1 < x).min(tri.len() - 1)].0;
            let (mut u, mut v) = (r.f(), r.f());
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            let b = Vec3::new(1.0 - u - v, u, v);
            let q = d.pos[t[0] as usize] * b.x + d.pos[t[1] as usize] * b.y + d.pos[t[2] as usize] * b.z;
            let ragged = ((q.x * 900.0).sin() + (q.z * 1300.0 + q.y * 700.0).sin()) * 0.0011 + ((q.x * 260.0).sin() + (q.z * 310.0 + q.y * 190.0).cos()) * 0.0012;
            let h = above(q) + ragged;
            let yes = if sure { h > -0.002 } else { r.f() < step(-0.005, 0.015, h) };
            if yes {
                return Root { t, b, q, r: [r.f(), r.f(), r.f()] };
            }
        };
        // the rest of the head: forehead, temples, cheeks, chin, neck; not eyes, lips, nostrils or ears
        let out = outside(d, &ear);
        let bare = |q: Vec3| {
            let (ex, ey) = ((q.x.abs() - 0.031) * (1.0 / 0.021), (q.y - 0.728) * (1.0 / 0.013));
            let eye = ex * ex + ey * ey < 1.0 && q.z > 0.08;
            let (lx, ly) = (q.x * (1.0 / 0.029), (q.y - 0.662) * (1.0 / 0.010));
            let lips = lx * lx + ly * ly < 1.0 && q.z > 0.10;
            let nose = q.x.abs() < 0.019 && (0.676..0.735).contains(&q.y) && q.z > 0.12;
            !eye && !lips && !nose
        };
        let mut free: Vec<([u32; 3], f32)> = Vec::new();
        let mut area = 0.0;
        for f in d.face.iter().filter(|f| f.iter().all(|i| out[*i as usize] && d.pos[*i as usize].y > 0.575 && d.pos[*i as usize].x.abs() < 0.10)) {
            for t in [[f[0], f[1], f[2]], [f[0], f[2], f[3]]] {
                let p = t.map(|i| d.pos[i as usize]);
                let c = (p[0] + p[1] + p[2]) * (1.0 / 3.0);
                if above(c) < 0.012 && bare(c) {
                    area += (p[1] - p[0]).cross(p[2] - p[0]).length();
                    free.push((t, area));
                }
            }
        }
        let wild = |r: &mut Rng| {
            let x = r.f() * area;
            let t = free[free.partition_point(|t| t.1 < x).min(free.len() - 1)].0;
            let (mut u, mut v) = (r.f(), r.f());
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            let b = Vec3::new(1.0 - u - v, u, v);
            Root { t, b, q: d.pos[t[0] as usize] * b.x + d.pos[t[1] as usize] * b.y + d.pos[t[2] as usize] * b.z, r: [r.f(), r.f(), r.f()] }
        };
        // guides keep away from each other: of some tries the one farthest from the rest
        let mut guides: Vec<Root> = Vec::new();
        for i in 0..size.0 + size.0 / 2 {
            let best = (0..7).map(|_| if i < size.0 { root(&mut r, true) } else { wild(&mut r) }).map(|c| (guides.iter().map(|g| g.q.distance_squared(c.q)).fold(1.0, f32::min), c)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
            guides.push(best.1);
        }
        let mut kids: Vec<Root> = (0..size.2).map(|_| root(&mut r, false)).collect();
        kids.extend((0..(size.2 as f32 * area / sum) as usize).map(|_| wild(&mut r)));
        let order: Vec<usize> = (0..kids.len()).collect();
        let near = split(&order, |&n| {
            let k = &kids[n];
            let mut best = [(f32::MAX, 0u32); 8];
            for (i, g) in guides.iter().enumerate().take(if n < size.2 { size.0 } else { guides.len() }) {
                let e = g.q.distance_squared(k.q);
                if e < best[7].0 {
                    best[7] = (e, i as u32);
                    best.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                }
            }
            best.map(|b| b.1)
        });
        let nb = d.nb as u32;
        let skin = (0..nb).filter(|i| {
            let p = d.pos[*i as usize];
            p.y > 0.30 && p.x.abs() < 0.24 && out[*i as usize]
        }).collect();
        let beside = guides.iter().map(|g| {
            let mut l: Vec<(f32, usize)> = guides.iter().enumerate().map(|(i, o)| (o.q.distance_squared(g.q), i)).collect();
            l.select_nth_unstable_by(4, |a, b| a.0.total_cmp(&b.0));
            let mut l = l.into_iter().take(5).filter(|q| q.0 > 0.0).map(|q| q.1 as f32);
            std::array::from_fn(|_| l.next().unwrap_or(0.0))
        }).collect();
        Groom { s, size, usual: [size.2, size.0], on: vec![], shown: vec![], count: size.2, roots: vec![], guides, kids, near, skin, ears: (0..nb).filter(|i| ear[*i as usize]).collect(), seen: vec![], dabs: vec![], hat: None, hair: vec![], beside }
    }
    // room for this many strands: a usual head of hair and half as much again
    pub fn room(&self) -> usize {
        self.size.2 + self.size.2 / 2
    }
    // is there no root near this place?
    pub fn bald(&self, at: Vec3) -> bool {
        !self.roots.iter().zip(&self.on).any(|(p, on)| *on && p.distance_squared(at) < 0.006 * 0.006)
    }
    pub fn info(&self) -> Info {
        let s = &self.s;
        let tube = match s.way {
            Way::Pony | Way::TwinPony | Way::HalfUp => 0.0052,
            Way::Bun | Way::TwinBun => 0.0055,
            Way::Braid | Way::TwinBraid | Way::SideBraid => 0.0080,
            _ => s.tube,
        };
        let braid = matches!(s.way, Way::Braid | Way::TwinBraid | Way::SideBraid) as u32;
        Info { per: self.size.1 as u32, kind: 0, width: s.width * (70000.0 / self.size.2 as f32).clamp(1.0, 2.2).powf(0.6), v0: 0, count: (self.count * self.size.1) as u32, a: 0, b: 0, guides: self.guides.len() as u32, gper: GPER as u32, braid, clump: s.clump, frizz: s.frizz, wave: s.wave, curl: s.curl, tube, loose: s.loose, finish: [0.36, 0.51] }
    }
    // comb it for this head; nothing if all is as it was. Guides (place, and in w how loose and how gathered it is there), strands
    // hat: what presses it flat
    pub fn comb(&mut self, r: &Rest, head: Vec3, style: &Style, dabs: &[Dab], hat: Option<&std::sync::Arc<super::cloth_dress::HatMesh>>) -> Option<(Vec<[f32; 4]>, Vec<Kid>)> {
        let same_shape = self.skin.len() == self.seen.len()
            && self.skin.iter().zip(&self.seen).all(|(&i, b)| (r.p[i as usize] - head).distance_squared(*b) < 1e-10);
        let same_hat = match (hat, &self.hat) { (None, None) => true, (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b), _ => false };
        let same = same_shape && same_hat && *style == self.s;
        if same && self.dabs == dabs {
            return None;
        }
        self.s = *style;
        self.seen.clear();
        self.seen.extend(self.skin.iter().map(|&i| r.p[i as usize] - head));
        let at = |o: &Root, v: &[Vec3]| v[o.t[0] as usize] * o.b.x + v[o.t[1] as usize] * o.b.y + v[o.t[2] as usize] * o.b.z;
        // from the modelled head to this one
        let shift = self.guides.iter().map(|g| at(g, &r.p) - g.q).sum::<Vec3>() / self.guides.len() as f32;
        let mut ear_sum = [Vec3::ZERO; 2];
        let mut ear_n = [0usize; 2];
        for &i in &self.ears {
            let p = r.p[i as usize];
            if p.x != 0.0 {
                let s_i = usize::from(p.x > 0.0);
                ear_sum[s_i] += p;
                ear_n[s_i] += 1;
            }
        }
        let ears = [
            ear_sum[0] / ear_n[0].max(1) as f32 + Vec3::X * 0.010,
            ear_sum[1] / ear_n[1].max(1) as f32 - Vec3::X * 0.010,
        ];
        let skin = Skin::new(r, &self.skin, ears);
        // new strokes go on top of what is there; everything else starts again
        let old = if same && dabs.starts_with(&self.dabs) { self.dabs.len() } else { 0 };
        let mut hair = std::mem::take(&mut self.hair);
        if old == 0 {
            let axes = self.axes(&skin, shift);
            let knots = self.knots_for(&skin, shift);
            hair = split(&self.guides, |g| self.grow(g, at(g, &r.p), at(g, &r.n).normalize(), &skin, shift, &axes, &knots).map(|p| [p[0] - head.x, p[1] - head.y, p[2] - head.z, p[3]]));
        }
        if old == 0 {
            self.roots = self.kids.iter().map(|k| at(k, &r.p) - head).collect();
            self.on = (0..self.kids.len()).map(|i| i < self.usual[0]).collect();
            self.shown = (0..self.guides.len()).map(|i| i < self.usual[1]).collect();
        }
        for d in dabs[old..].iter().filter(|d| d.tool > 7) {
            for (p, on) in self.roots.iter().zip(&mut self.on) {
                if d.covers(*p) {
                    *on = d.tool == 8;
                }
            }
            for (h, on) in hair.iter().zip(&mut self.shown) {
                if d.covers(place(&h[0])) {
                    *on = d.tool == 8;
                }
            }
        }
        for l in dabs[old..].chunk_by(|a, b| a.tool != 7 && b.tool != 7) {
            if l[0].tool != 7 {
                hair = split(&hair, |h| {
                    let mut h = *h;
                    l.iter().for_each(|d| d.touch(&mut h, &skin, head));
                    h
                });
                continue;
            }
            // smooth: every hair a little more like the four beside it
            let all: Vec<usize> = (0..hair.len()).collect();
            hair = split(&all, |&i| {
                let (d, mut h) = (&l[0], hair[i]);
                for k in 1..GPER {
                    let p = place(&h[k]);
                    let near = |at: Vec3| (1.0 - p.distance_squared(at) / (d.r * d.r)).max(0.0);
                    let w = near(d.at).max(if d.even { near(d.at * Vec3::new(-1.0, 1.0, 1.0)) } else { 0.0 }) * 0.5 * d.force;
                    if w > 0.0 {
                        let to = self.beside[i].iter().map(|b| { let o = &hair[*b as usize]; place(&o[k]) - place(&o[0]) }).sum::<Vec3>() / 4.0 + place(&h[0]);
                        let q = p.lerp(to, w);
                        h[k] = [q.x, q.y, q.z, h[k][3]];
                    }
                }
                h
            });
        }
        // Under a hat it lies inside the crown, whatever the haircut: pushed in on the way from the root to the brim
        if let Some(hat) = hat {
            for h in &mut hair {
                for p in &mut h[1..] {
                    let q = hat.tuck(place(p));
                    *p = [q.x, q.y, q.z, p[3]];
                }
            }
        }
        self.hat = hat.cloned();
        self.dabs = dabs.to_vec();
        self.hair = hair;
        let lens: Vec<f32> = self.hair.iter().map(|h| h.windows(2).map(|w| place(&w[0]).distance(place(&w[1]))).sum()).collect();
        let ends: Vec<Vec3> = self.hair.iter().map(|h| Vec3::from_slice(&h[GPER - 1]) - Vec3::from_slice(&h[0])).collect();
        let s = &self.s;
        // the planted ones are mixed evenly among the others: from afar only the first part of the list is drawn
        let on: Vec<usize> = (0..self.kids.len()).filter(|i| self.on[*i]).collect();
        let cut = on.partition_point(|i| *i < self.usual[0]);
        let (a, b) = on.split_at(cut);
        let most = a.len().max(1);
        let b = &b[..b.len().min(self.room() - a.len())];
        let mut all = Vec::with_capacity(a.len() + b.len());
        let mut n = 0;
        for (i, k) in a.iter().enumerate() {
            all.push(*k);
            let to = (i + 1) * b.len() / most;
            all.extend(&b[n..to]);
            n = to;
        }
        all.extend(&b[n..]);
        let count = all.len();
        let kids = split(&all, |&i| {
            let (k, mut g) = (&self.kids[i], self.near[i]);
            // beside a parting (or between twin ties) only guides of its own side: one from over there would comb it across
            let twin = matches!(s.way, Way::TwinPony | Way::TwinBun | Way::TwinBraid);
            let split_x = if twin { 0.0 } else { s.part };
            if (s.way == Way::Fall && k.q.z > -0.02 && (k.q.x - split_x).abs() < 0.025 * step(0.005, 0.045, k.q.z))
                || (twin && k.q.x.abs() < 0.032)
            {
                g.sort_by_key(|g| (self.guides[*g as usize].q.x > split_x) != (k.q.x > split_x));
            }
            let w = if s.tube > 0.0003 {
                [1.0, 0.0, 0.0]
            } else {
                let first = ends[g[0] as usize];
                let far = lens[g[0] as usize] * 0.22 + 0.004;
                let inv_far2 = 1.0 / (far * far);
                let raw = [0, 1, 2].map(|x| {
                    let gx = g[x] as usize;
                    let apart2 = if x == 0 { 0.0 } else { ends[gx].distance_squared(first) * inv_far2 };
                    (-apart2).exp() / (self.guides[gx].q.distance_squared(k.q) + 4e-6) // not across a parting
                });
                let inv_sum = 1.0 / (raw[0] + raw[1] + raw[2]);
                raw.map(|x| x * inv_sum)
            };
            let long = 1.0 - k.r[0] * k.r[0] * if s.cut > 0.565 || s.tube > 0.0003 { 0.04 } else { 0.32 };
            let len = (lens[g[0] as usize] * w[0] + lens[g[1] as usize] * w[1] + lens[g[2] as usize] * w[2]) * long;
            // along the hairline they are fine, and many are short
            let edge = if i < self.usual[0] { 1.0 - step(0.002, 0.016, above(k.q)) } else { 0.3 };
            let baby = edge > 0.15 && k.r[2] < 0.45 * edge && s.tube <= 0.0003;
            let (long, len) = if baby { let l = (0.010 + 0.035 * k.r[0]).min(len); (long * l / len.max(1e-4), l) } else { (long, len) };
            let n = at(k, &r.n).normalize();
            Kid { g: [g[0], g[1], g[2], (k.r[1] * 65535.0) as u32], w: [w[0], w[1], w[2], len], root: (at(k, &r.p) - n * 0.0008 - head).extend(long).into(), n: n.extend(k.r[2].min(0.999) + (edge * 3.0).round()).into() }
        });
        let rest = self.hair.iter().flatten().chain(&self.beside).copied().collect();
        self.count = count;
        Some((rest, kids))
    }
    // middle lines of what hangs from one tie (or two, for twin styles)
    fn axes(&self, skin: &Skin, shift: Vec3) -> [Vec<Vec3>; 2] {
        let s = &self.s;
        if !matches!(s.way, Way::Pony | Way::Braid | Way::TwinPony | Way::TwinBraid | Way::HalfUp | Way::SideBraid) {
            return [vec![], vec![]];
        }
        let make = |side: f32| {
            let (mut p, n) = self.knot_for(skin, shift, side);
            p += n * 0.003;
            let mut d = match s.way {
                Way::Pony | Way::HalfUp => (n + Vec3::new(0.0, 0.36, -0.58)).normalize(),
                Way::TwinPony => (n + Vec3::new(side * 0.52, 0.24, -0.25)).normalize(),
                Way::TwinBraid => (n * 0.45 + Vec3::new(side * 0.32, -0.92, 0.14)).normalize(),
                Way::SideBraid => (n * 0.45 + Vec3::new(0.42, -0.82, 0.52)).normalize(),
                _ => (n * 0.5 + Vec3::NEG_Y).normalize(),
            };
            let mut o = vec![p];
            for step_i in 0..96 {
                let fall = if s.way == Way::SideBraid && step_i < 24 {
                    Vec3::new(0.04, -0.14, 0.06)
                } else {
                    Vec3::NEG_Y * 0.13
                };
                d = (d + fall).normalize();
                p += d * 0.005;
                if let Some((h, m)) = skin.near(p) {
                    let off = match s.way {
                        Way::Pony | Way::TwinPony | Way::HalfUp => 0.024,
                        _ => 0.017,
                    };
                    if h < off {
                        p += m * (off - h).min(0.005);
                    }
                }
                o.push(p);
            }
            o
        };
        match s.way {
            Way::TwinPony | Way::TwinBraid => [make(-1.0), make(1.0)],
            Way::SideBraid => [make(1.0), make(1.0)],
            _ => {
                let a = make(0.0);
                [a.clone(), a]
            }
        }
    }
    // where it is tied: back middle, twin sides, or left-shoulder sweep for SideBraid
    fn knot_for(&self, skin: &Skin, shift: Vec3, side: f32) -> (Vec3, Vec3) {
        let s = &self.s;
        let base = match s.way {
            Way::TwinBun => Vec3::new(side * 0.056, s.tie, 0.006),
            Way::TwinPony => Vec3::new(side * 0.064, s.tie, -0.016),
            Way::TwinBraid => Vec3::new(side * 0.058, s.tie, -0.012),
            Way::SideBraid => Vec3::new(0.058, s.tie, 0.002),
            _ => Vec3::new(0.0, s.tie, if s.tie > 0.80 { -0.022 } else { -0.046 }),
        };
        let mut p = base + shift;
        let mut n = match s.way {
            Way::TwinBun | Way::TwinPony | Way::TwinBraid => Vec3::new(side * 0.65, 0.55, -0.45).normalize(),
            Way::SideBraid => Vec3::new(0.75, -0.25, 0.15).normalize(),
            _ => Vec3::NEG_Z,
        };
        for _ in 0..4 {
            if let Some((h, m)) = skin.near(p) {
                p += m * (0.009 - h);
                n = m;
            }
        }
        (p, n)
    }
    fn length(&self, q: Vec3) -> f32 {
        let s = &self.s;
        let top = step(0.772, 0.815, q.y);
        let mut side = s.len[2] + (s.len[3] - s.len[2]) * step(0.045, 0.0, q.z);
        side *= 1.0 - 0.80 * s.fade * (1.0 - step(0.715, 0.790, q.y));
        let up = s.len[0] + (s.len[1] - s.len[0]) * step(0.07, 0.115, q.z);
        let l = side + (up - side) * top;
        // brushed back, what grows in front of the ears is clipped short, or it would hang out from under them
        let l = if matches!(s.way, Way::Fall | Way::HalfUp) { l } else { l + (l.min(0.014) - l) * burns(q) };
        if s.strip < 0.095 && q.x.abs() > s.strip { s.len[2].min(l) } else { l }
    }
    fn knots_for(&self, skin: &Skin, shift: Vec3) -> [Vec3; 3] {
        match self.s.way {
            Way::TwinPony | Way::TwinBun | Way::TwinBraid => [self.knot_for(skin, shift, -1.0).0, Vec3::ZERO, self.knot_for(skin, shift, 1.0).0],
            Way::SideBraid => [Vec3::ZERO, Vec3::ZERO, self.knot_for(skin, shift, 1.0).0],
            Way::Pony | Way::Bun | Way::Braid | Way::HalfUp => [Vec3::ZERO, self.knot_for(skin, shift, 0.0).0, Vec3::ZERO],
            _ => [Vec3::ZERO; 3],
        }
    }
    fn grow(&self, g: &Root, root: Vec3, n0: Vec3, skin: &Skin, shift: Vec3, axes: &[Vec<Vec3>; 2], knots: &[Vec3; 3]) -> Hair {
        let s = &self.s;
        let q0 = g.q;
        let is_twin = matches!(s.way, Way::TwinPony | Way::TwinBun | Way::TwinBraid);
        let is_bun = matches!(s.way, Way::Bun | Way::TwinBun);
        let is_braid = matches!(s.way, Way::Braid | Way::TwinBraid | Way::SideBraid);
        // HalfUp only gathers the upper crown and temples; lower nape hair flows freely
        let upper_half = q0.y > 0.768 || (q0.y > 0.742 && q0.z > 0.010);
        let tied_style = matches!(s.way, Way::Pony | Way::Bun | Way::Braid | Way::TwinPony | Way::TwinBun | Way::TwinBraid | Way::SideBraid)
            || (s.way == Way::HalfUp && upper_half);
        // Widen bang zone slightly so fringe blends smoothly into temple hair with zero bald corner gap
        let curtain = s.name == "curtain bangs" || s.name == "wolf cut";
        let bang_w = if curtain { 0.068 } else { 0.062 };
        let bang = s.bangs > 0.002 && !tied_style && q0.z > 0.080 && q0.x.abs() < bang_w && q0.y > 0.785;
        // on the face and the neck a beard, not a mane
        let beard = bearded(q0);
        let tied = tied_style && !beard;
        let most = if beard {
            0.010 + 0.004 * g.r[0]
        } else if bang {
            let corner_r = q0.x.abs() / bang_w;
            let corner = corner_r * corner_r;
            s.bangs * if curtain { 0.78 + 0.42 * corner } else { 0.96 + 0.14 * corner }
        } else {
            self.length(q0) * (1.0 - 0.10 * g.r[0])
        };
        let cut = if bang && !curtain { 0.754 } else if bang { 0.720 } else { s.cut } + (g.r[1] - 0.5) * 0.004;
        let h = (most * (1.0 / 24.0)).clamp(0.0002, 0.006);
        let inv_most = if most > 0.0 { 1.0 / most } else { 0.0 };
        let mix = 1.0 - (-h * (1.0 / 0.006f32)).exp();
        let mix_w = mix * if tied { 1.0 } else { 0.7 };
        let (exp_20_step, exp_22_step) = ((-h * 50.0).exp(), (-h * (1.0 / 0.022f32)).exp());
        let (mut exp_20, mut exp_22) = (1.0f32, 1.0f32);
        let deep = 0.30 + 0.70 * g.r[2]; // some lie below, some on top
        let part_x = if is_twin { 0.0 } else { s.part };
        let side = if q0.x >= part_x { 1.0f32 } else { -1.0f32 };
        let tie_idx = if s.way == Way::SideBraid { 2 } else if is_twin { if side > 0.0 { 2 } else { 0 } } else { 1 };
        let tie = if tied { knots[tie_idx] } else { Vec3::ZERO };
        let (bun_out, bun_x, bun_y) = if is_bun && tied {
            let out = (tie - MID - shift).normalize();
            let (x, y) = out.any_orthonormal_pair();
            (out, x, y)
        } else {
            (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO)
        };
        let puff = if s.name == "afro puff" { 1.55 } else if s.name == "messy bun" { 1.18 } else if s.way == Way::TwinBun { 0.90 } else { 1.12 };
        let axis = &axes[if is_twin && side > 0.0 { 1 } else { 0 }];
        let (ta, tr) = (g.r[0] * std::f32::consts::TAU, g.r[2].sqrt());
        let (sta, cta) = ta.sin_cos();
        let b0 = g.r[1] * std::f32::consts::TAU;
        let flat = beard || !matches!(s.way, Way::Up | Way::Out) || s.strip < 0.095 && q0.x.abs() > s.strip;
        let parted = if bang {
            if curtain { 0.55 } else { 0.38 }
        } else if matches!(s.way, Way::Fall | Way::HalfUp) && !beard {
            1.0 - 0.75 * (1.0 - step(0.004, 0.020, (q0.x - part_x).abs())) * step(-0.02, 0.03, q0.z)
        } else {
            1.0
        };
        let check_ears = s.len[2] > 0.15 && !tied;
        let ear_data = [(skin.ears[0], skin.ears[0].x.signum()), (skin.ears[1], skin.ears[1].x.signum())];
        let (mut p, mut d, mut n, mut far) = (root, n0, n0, 0.0f32);
        let mut path = Vec::with_capacity(64); // place, looseness, gathered
        path.push((root, 0.0f32, 0.0f32));
        let mut lies = true;
        let mut caught: Option<f32> = None; // how far along it was when it reached the tie
        while far < most && path.len() < 400 {
            if let Some(at) = caught {
                // behind the tie all share one way
                let t = far - at;
                let u = (t * (1.0 / 0.028)).min(1.0);
                if is_bun {
                    let a = ta + t * (1.0 / 0.019);
                    let b = b0 + t * 9.0;
                    let (sa, ca) = a.sin_cos();
                    let (sb, cb) = b.sin_cos();
                    let ring = (0.020 + cb * 0.015 * tr) * puff;
                    let to = tie + bun_out * ((0.016 + sb * 0.015 * tr) * puff) + (bun_x * ca + bun_y * sa) * ring;
                    p = p.lerp(to, u.max(0.16));
                } else {
                    let k = t * 200.0;
                    let i = (k as usize).min(axis.len() - 2);
                    let c = axis[i].lerp(axis[i + 1], k - i as f32);
                    let left = (1.0 - far * inv_most).clamp(0.0, 1.0);
                    // natural ponytail: cinched tight at the band, full and airy through mid-length, softly tapered tip
                    let wide = if is_braid {
                        0.0
                    } else if s.way == Way::TwinPony {
                        0.007 + 0.017 * u * (0.58 + 0.42 * left.powf(0.45))
                    } else {
                        0.0085 + 0.022 * u * (0.55 + 0.45 * left.powf(0.45))
                    };
                    let (x, y) = (axis[i + 1] - axis[i]).normalize().any_orthonormal_pair();
                    p = p.lerp(c + (x * cta + y * sta) * (wide * tr), (u * 2.0).clamp(0.25, 1.0));
                }
                far += h;
                path.push((p, if is_bun { 0.0 } else { (t * (1.0 / 0.11)).min(1.0) }, 1.0));
                continue;
            }
            let q = p - shift;
            let k = far * inv_most;
            let way = match s.way {
                _ if beard => Vec3::new(q.x * 2.0, -1.0, 0.15),
                _ if bang && curtain => {
                    // soft center-parted swoop framing both temples
                    let sx = if q0.x >= 0.0 { 1.0 } else { -1.0 };
                    Vec3::new(sx * (0.80 + 0.55 * k), -0.62 - 0.55 * k, 0.56 - 0.45 * k)
                }
                _ if bang => {
                    // curve softly downward across the forehead instead of poking out like a visor
                    let edge = (q0.x.abs() / bang_w).clamp(0.0, 1.0);
                    Vec3::new(q.x * (1.8 + 1.4 * edge), -0.78 - 0.35 * k, 0.62 - 0.36 * edge - 0.25 * k)
                }
                // smooth shoulder drape (so lush side/front locks frame the face instead of skinny ropes)
                Way::Fall | Way::HalfUp if q.y < 0.635 => {
                    let fwd = step(-0.005, 0.055, q0.z) * 2.0 - 1.0;
                    Vec3::new(-q.x * 1.6, -1.0, fwd * 0.48)
                }
                // off the face: softer front pushback so forehead/temples stay naturally framed
                Way::Fall | Way::HalfUp => {
                    let fore = step(-0.015, 0.045, q.z);
                    let over = (1.0 - (q.x - part_x).abs() * (1.0 / 0.068)).clamp(0.0, 1.0);
                    let front = if most > 0.15 { ((q.z - 0.088) * 8.5).clamp(0.0, 0.95) } else { -0.12 * step(0.08, 0.12, q.z) };
                    let near_bang = if s.bangs > 0.002 { step(0.058, 0.095, q0.x.abs()) } else { 1.0 };
                    Vec3::new(side * (0.28 + over) * fore * fore * near_bang.max(0.25), -0.36 - 0.5 * (1.0 - fore), -front * near_bang - 0.10 * over * near_bang - 0.45 * (1.0 - fore))
                }
                Way::Whorl => q - Vec3::new(0.012, 0.850, 0.0),
                Way::Back => {
                    let over = step(0.69, 0.775, q.y).max(step(-0.02, 0.03, q.z));
                    Vec3::new(q.x * (6.0 * over - 4.0), if q.z < 0.0 { -0.9 } else { -0.05 }, -over)
                }
                Way::Up if q0.y > 0.780 + 0.6 * (q0.x.abs() - 0.040).max(0.0) => Vec3::new(q.x * 3.0, 1.0 - 0.5 * k, if s.strip < 0.095 { -0.4 * k } else { 0.25 - 1.6 * k }),
                Way::Up => Vec3::new(0.0, -1.0, -0.4),
                Way::Out => n0 + Vec3::Y * 0.25,
                Way::Pony | Way::Bun | Way::Braid | Way::TwinPony | Way::TwinBun | Way::TwinBraid | Way::SideBraid => {
                    (tie - p).normalize_or(Vec3::Y) + Vec3::Y * 0.9 * step(0.04, 0.11, q.z) * step(0.745, 0.785, q.y)
                }
            };
            let mut way = way.normalize_or(Vec3::NEG_Y);
            // subtle inward curve near the bottom of level bobs so ends tuck gracefully instead of hanging like rulers
            if s.cut > 0.60 && !tied && !bang && k > 0.65 && q.y < 0.71 {
                let tuck = (k - 0.65) * (1.0 / 0.35);
                let to_neck = Vec3::new(-q.x, 0.0, -0.01 - q.z).normalize_or_zero();
                way = (way + to_neck * (0.28 * tuck)).normalize_or(way);
            }
            let way = if flat && lies { (way - n * way.dot(n)).normalize_or(way) } else { way };
            // at the parting it bends over at once, or one looks down between the roots
            let rise = parted * s.stand * if most < 0.05 { let t = 1.0 - k; t * t } else { exp_20 };
            let pull = s.grav * if lies { 1.0 } else { 3.0 };
            let comb = if lies || !flat { 1.0 } else { 0.10 };
            let want = (way * comb + n * rise + Vec3::NEG_Y * pull).normalize_or(d);
            d = d.lerp(want, mix_w).normalize_or(want);
            let mut e = p + d * h;
            far += h;
            exp_20 *= exp_20_step;
            exp_22 *= exp_22_step;
            lies = false;
            if let Some((out, m)) = skin.near(e) {
                n = m;
                let high = deep * (s.vol * (1.0 - exp_22) + 0.03 * far.min(0.25)) + 0.0006;
                lies = out < high + 0.012;
                if out < high {
                    e += m * (high - out).min(0.010);
                } else if tied {
                    e -= m * (out - high).min(0.004);
                } else if flat && q.y > if most < 0.18 { 0.625 } else { 0.705 } {
                    e -= m * ((out - high) * 0.5).min(h * 0.9); // it falls along the head, not off it
                }
            }
            if check_ears {
                // over the ears
                for (c, sgn) in ear_data {
                    // outwards only, or it would part around the ear; fading out all round, or it would show a step
                    let v = e - c;
                    // it begins to stand off well above the ear, as hair drapes
                    let high = if v.y > 0.0 { 1.0 / 0.095 } else { 1.0 / 0.055 };
                    let (vy, vz) = (v.y * high, v.z * (1.0 / 0.062));
                    let k = (1.0 - vy * vy - vz * vz).max(0.0);
                    let out = -0.030 + (0.041 + 0.005 * deep + 0.013 * (far * (1.0 / 0.13)).min(1.0)) * k; // what comes from above lies on top
                    let is = v.x * sgn;
                    if is < out && is > -0.030 {
                        e.x = c.x + sgn * out;
                    }
                }
            }
            d = (e - p).normalize_or(d);
            p = e;
            if tied && (p.distance_squared(tie) < 0.000121 || far > most * 0.75) {
                caught = Some(far);
            }
            let free = (far * (1.0 / 0.16)).min(1.0) * if lies && p.y - shift.y > 0.66 { 0.45 } else { 1.0 };
            let held = if s.tube > 0.0003 {
                (far * (1.0 / 0.012)).min(1.0)
            } else if tied {
                let d2 = p.distance_squared(tie);
                if d2 <= 0.0001 { 1.0 } else if d2 >= 0.0025 { 0.0 } else { step(0.05, 0.010, d2.sqrt()) }
            } else {
                0.0
            };
            path.push((p, if tied { 0.0 } else { free }, held));
            if cut > 0.565 && p.y - shift.y < cut && far > 0.01 {
                break;
            }
        }
        // even steps along it
        let mut sum = Vec::with_capacity(path.len());
        sum.push(0.0f32);
        path.windows(2).for_each(|w| sum.push(sum[sum.len() - 1] + w[0].0.distance(w[1].0)));
        let len = sum[sum.len() - 1].max(1e-4);
        let inv_g = 1.0 / (GPER - 1) as f32;
        let mut hair: Hair = std::array::from_fn(|i| {
            let to = len * i as f32 * inv_g;
            let k = sum.partition_point(|x| *x < to).clamp(1, path.len() - 1);
            let f = ((to - sum[k - 1]) / (sum[k] - sum[k - 1]).max(1e-9)).clamp(0.0, 1.0);
            let (a, b) = (path[k - 1], path[k]);
            let p = a.0.lerp(b.0, f);
            let loose = ((a.1 + (b.1 - a.1) * f) * s.loose).clamp(0.0, 0.99);
            [p.x, p.y, p.z, ((a.2 + (b.2 - a.2) * f) * 255.0).round() + loose]
        });
        if s.len[2] > 0.15 && !tied && !beard {
            // the ear pushes it out all at once: it goes round in a bow, not with a corner that sticks out when it swings
            let step_len = len * inv_g;
            let it_r = 0.030 / step_len;
            for _ in 0..((it_r * it_r) as usize).clamp(2, 8) {
                let was = hair;
                for i in 2..GPER - 1 {
                    let [a, b, c] = [i - 1, i, i + 1].map(|k| Vec3::new(was[k][0], was[k][1], was[k][2]));
                    let near2 = skin.ears[0].distance_squared(b).min(skin.ears[1].distance_squared(b));
                    if near2 < 0.005625 {
                        let m = b.lerp((a + c) * 0.5, 0.6 * (1.0 - step(0.035, 0.075, near2.sqrt())));
                        hair[i][..3].copy_from_slice(&m.to_array());
                    }
                }
            }
        }
        hair
    }
}
fn split<T: Sync, R: Send>(l: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    if l.len() <= 32 {
        return l.iter().map(f).collect();
    }
    static THREADS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let n = *THREADS.get_or_init(|| std::thread::available_parallelism().map_or(4, |n| n.get().min(8)));
    std::thread::scope(|s| {
        let f = &f;
        let jobs: Vec<_> = l.chunks(l.len().div_ceil(n).max(1)).map(|c| s.spawn(move || c.iter().map(f).collect::<Vec<R>>())).collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    })
}
