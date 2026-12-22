// Who wears what. A townsperson's clothes follow from their trade, how well off their household is, their age, and how warm the day is, in
// the dyes of the time (about 1930, northern Europe): nobody gets a colour from the whole wheel. The same dice give the same clothes.
use super::cloth::Garment;
use glam::{Vec2, Vec3};
use worldsim::people::trades::*;

// what is known about somebody who is to be dressed
#[derive(Clone, Copy, Debug)]
pub struct Wearer {
    pub woman: bool,
    pub age: f32,
    pub trade: Option<usize>, // none: at home, or nobody has said
    pub wealth: f32,          // of the household, 0 poor .. 1 rich (build::Facts)
    pub warm: f32,            // degrees where they are, that day and hour
}
impl Wearer {
    // somebody of whom only the sex and the age are known: a household in the middle, a mild day
    pub fn plain(woman: bool, age: f32) -> Wearer {
        Wearer { woman, age, trade: None, wealth: 0.4, warm: 14.0 }
    }
}

// a dye: hue, shade and strength, as a garment's sliders take them
type Dye = [f32; 3];
const WHITE: Dye = [0.60, 0.98, 0.09];
const LINEN: Dye = [0.56, 0.88, 0.14];
const ECRU: Dye = [0.33, 0.72, 0.10];
const WALNUT: Dye = [0.07, 0.40, 0.55];
const TAN: Dye = [0.09, 0.62, 0.48];
const OCHRE: Dye = [0.11, 0.66, 0.68];
const RUST: Dye = [0.04, 0.54, 0.66];
const MADDER: Dye = [0.01, 0.52, 0.66];
const WINE: Dye = [0.97, 0.36, 0.56];
const PLUM: Dye = [0.89, 0.36, 0.38];
const LODEN: Dye = [0.23, 0.40, 0.45];
const BOTTLE: Dye = [0.41, 0.34, 0.50];
const INDIGO: Dye = [0.62, 0.42, 0.58];
const FADED: Dye = [0.59, 0.60, 0.34];
const NAVY: Dye = [0.63, 0.24, 0.42];
const GREY: Dye = [0.60, 0.56, 0.06];
const CHARCOAL: Dye = [0.62, 0.28, 0.08];
const BLACK: Dye = [0.65, 0.13, 0.05];
pub const DYES: [Dye; 18] = [WHITE, LINEN, ECRU, WALNUT, TAN, OCHRE, RUST, MADDER, WINE, PLUM, LODEN, BOTTLE, INDIGO, FADED, NAVY, GREY, CHARCOAL, BLACK];

// of cloth::CLOTHS
const COTTON: usize = 0;
const FLAX: usize = 1;
const DENIM: usize = 3;
const WOOL: usize = 4;
const LEATHER: usize = 5;

// of cloth::WEARS
const WAISTCOAT: usize = 1; // the vest, worn over a shirt
const LONG_SLEEVE: usize = 3;
const SHIRT: usize = 4;
const BLOUSE: usize = 5;
const SWEATER: usize = 6;
const JACKET: usize = 8;
const DRESS: usize = 9;
const COAT: usize = 10;
const TROUSERS: usize = 15;
const WIDE_TROUSERS: usize = 16;
const SKIRT: usize = 20;
const LONG_SKIRT: usize = 21;

// What somebody wears to work
struct Work {
    shirt: &'static [Dye],
    legs: &'static [Dye],
    over: &'static [Dye],
    top: usize,       // what is on the upper body
    outer: usize,     // what goes over it
    often: f32,       // how often that is worn on a mild day
    top_cloth: usize,
    over_cloth: usize,
}
const fn work(shirt: &'static [Dye], legs: &'static [Dye], over: &'static [Dye], top: usize, outer: usize, often: f32, top_cloth: usize, over_cloth: usize) -> Work {
    Work { shirt, legs, over, top, outer, often, top_cloth, over_cloth }
}
fn work_of(trade: usize) -> Work {
    match trade {
        MINE | COLLIERY => work(&[GREY, ECRU], &[CHARCOAL, BLACK], &[CHARCOAL, WALNUT], SHIRT, WAISTCOAT, 0.8, FLAX, WOOL),
        QUARRY | BUILDER => work(&[ECRU, FADED], &[TAN, WALNUT], &[WALNUT, GREY], SHIRT, WAISTCOAT, 0.6, FLAX, WOOL),
        SMITH => work(&[GREY, RUST], &[CHARCOAL, WALNUT], &[WALNUT, BLACK], LONG_SLEEVE, WAISTCOAT, 0.9, COTTON, LEATHER),
        ENGINES | GARAGE | PLANT => work(&[INDIGO, FADED], &[INDIGO, NAVY], &[INDIGO], SHIRT, JACKET, 0.65, DENIM, DENIM),
        BAKER => work(&[WHITE], &[LINEN, GREY], &[LINEN], LONG_SLEEVE, WAISTCOAT, 0.2, COTTON, FLAX),
        FARM | HERDS => work(&[LINEN, ECRU, FADED], &[WALNUT, TAN], &[LODEN, WALNUT, ECRU], SHIRT, WAISTCOAT, 0.6, FLAX, WOOL),
        BOATS => work(&[NAVY, NAVY, ECRU], &[NAVY, BLACK], &[NAVY, BLACK], SWEATER, JACKET, 0.3, WOOL, WOOL),
        WOODS => work(&[RUST, ECRU, LODEN], &[WALNUT, LODEN], &[LODEN], SHIRT, JACKET, 0.7, WOOL, WOOL),
        JOINER | WEAVER | BREWER => work(&[LINEN, TAN, FADED], &[WALNUT, GREY], &[TAN, WALNUT], SHIRT, WAISTCOAT, 0.75, FLAX, LEATHER),
        CARTER => work(&[ECRU, OCHRE], &[WALNUT, TAN], &[WALNUT], SHIRT, COAT, 0.7, FLAX, LEATHER),
        DOCTOR | CHEMIST | OFFICE | HALL | TEACHER => work(&[WHITE, WHITE, LINEN], &[CHARCOAL, NAVY, BLACK], &[CHARCOAL, NAVY, BLACK], SHIRT, JACKET, 0.95, COTTON, WOOL),
        HOSPITAL => work(&[WHITE], &[WHITE, LINEN], &[WHITE], SHIRT, COAT, 0.7, COTTON, COTTON),
        SHOP | INN => work(&[WHITE, LINEN], &[CHARCOAL, WALNUT], &[WINE, BOTTLE, CHARCOAL], SHIRT, WAISTCOAT, 0.9, COTTON, WOOL),
        _ => work(&[LINEN], &[WALNUT], &[WALNUT], SHIRT, WAISTCOAT, 0.5, FLAX, WOOL),
    }
}

// what a household can afford to have dyed
const POOR: [Dye; 6] = [ECRU, WALNUT, GREY, FADED, TAN, LODEN];
const MIDDLING: [Dye; 7] = [INDIGO, LODEN, MADDER, RUST, OCHRE, WALNUT, FADED];
const RICH: [Dye; 6] = [NAVY, WINE, BOTTLE, PLUM, CHARCOAL, MADDER];

fn garment(wear: usize, layer: usize, dye: Dye, cloth: usize) -> Garment {
    let mut g = Garment::template(wear, layer);
    (g.k[4], g.k[5], g.k[6]) = (dye[0], dye[1], dye[2]);
    g.k[7] = cloth as f32 / 5.0;
    g
}

// top, bottom, outer layer
pub fn outfit(w: &Wearer, rnd: &mut dyn FnMut() -> f32) -> [Option<Garment>; 3] {
    fn pick<T: Copy>(l: &[T], r: f32) -> T {
        l[((r * l.len() as f32) as usize).min(l.len() - 1)]
    }
    let (old, young) = (w.age >= 62.0, w.age < 26.0);
    let (rich, poor) = (w.wealth >= 0.62, w.wealth < 0.34);
    let (cold, hot) = (w.warm < 9.0, w.warm > 20.0);
    let own: &[Dye] = if rich { &RICH } else if poor { &POOR } else { &MIDDLING };
    let job = w.trade.filter(|_| w.age < 70.0).map(work_of);

    // the old keep to dark cloth
    let age_dye = |d: Dye, r: f32| if old && r < 0.6 { pick(&[BLACK, CHARCOAL, NAVY, WALNUT, GREY], r / 0.6) } else { d };

    let (top, bottom, mut outer);
    if w.woman {
        let skirt = if old || rich || rnd() < 0.5 { LONG_SKIRT } else { SKIRT };
        match &job {
            Some(j) => {
                top = garment(if j.top == SWEATER { SWEATER } else { BLOUSE }, 0, pick(j.shirt, rnd()), j.top_cloth);
                bottom = Some(garment(skirt, 1, pick(j.legs, rnd()), WOOL));
            }
            None if rnd() < if young { 0.65 } else { 0.45 } => {
                let d = age_dye(pick(own, rnd()), rnd());
                let mut g = garment(DRESS, 0, d, if rich { WOOL } else if hot { COTTON } else { FLAX });
                (g.k[0], g.k[1]) = (if young { 0.55 } else { 0.72 }, if cold { 1.0 } else { 0.45 });
                top = g;
                bottom = None;
            }
            None => {
                let knit = cold || rnd() < 0.3;
                let d = if knit { pick(own, rnd()) } else { pick(&[WHITE, LINEN, ECRU, FADED], rnd()) };
                top = garment(if knit { SWEATER } else { BLOUSE }, 0, d, if knit { WOOL } else { COTTON });
                let d = age_dye(pick(own, rnd()), rnd());
                bottom = Some(garment(skirt, 1, d, if rich || cold { WOOL } else { FLAX }));
            }
        }
        let often = if cold { 1.0 } else if hot { 0.0 } else if old { 0.7 } else { 0.35 };
        outer = (rnd() < often).then(|| {
            let d = age_dye(pick(own, rnd()), rnd());
            garment(if cold || (old && rnd() < 0.5) { COAT } else { JACKET }, 2, d, WOOL)
        });
    } else {
        match &job {
            Some(j) => {
                top = garment(j.top, 0, pick(j.shirt, rnd()), j.top_cloth);
                let legs = pick(j.legs, rnd());
                bottom = Some(garment(if j.legs.contains(&INDIGO) { WIDE_TROUSERS } else { TROUSERS }, 1, legs, if j.top_cloth == DENIM { DENIM } else { WOOL }));
                let often = if cold { 1.0 } else if hot { j.often * 0.3 } else { j.often };
                // on a cold day the waistcoat is under a coat, which is what is seen
                outer = (rnd() < often).then(|| {
                    let kind = if cold && j.outer == WAISTCOAT { if rich { COAT } else { JACKET } } else { j.outer };
                    garment(kind, 2, pick(j.over, rnd()), j.over_cloth)
                });
            }
            None => {
                let knit = (cold && !rich) || (young && rnd() < 0.4);
                let d = if knit { pick(own, rnd()) } else { pick(if rich { &[WHITE, WHITE, LINEN] } else { &[LINEN, ECRU, FADED] }, rnd()) };
                top = garment(if knit { SWEATER } else { SHIRT }, 0, d, if knit { WOOL } else { FLAX });
                let d = age_dye(pick(own, rnd()), rnd());
                bottom = Some(garment(TROUSERS, 1, d, if poor && young { DENIM } else { WOOL }));
                let often = if cold { 1.0 } else if hot { 0.1 } else if rich || old { 0.85 } else { 0.5 };
                outer = (rnd() < often).then(|| {
                    let kind = if (cold && rich) || (old && rnd() < 0.4) { COAT } else if !cold && rnd() < 0.4 { WAISTCOAT } else { JACKET };
                    garment(kind, 2, age_dye(pick(own, rnd()), rnd()), WOOL)
                });
            }
        }
    }
    // shirtsleeves rolled up on a warm day
    let mut top = top;
    if hot && matches!(top.wear, SHIRT | BLOUSE | LONG_SLEEVE) {
        top.k[1] = 0.45;
        outer = outer.filter(|g| g.wear == WAISTCOAT);
    }
    [Some(top), bottom, outer]
}

// Everybody in town is shod: boots for work out of doors and heavy work, shoes for work indoors and for most women. Leather is black
// or brown, and that of the poor has lost its shine.
#[derive(Clone, Copy, Debug)]
pub struct Shoes {
    pub boot: bool,
    pub colour: [f32; 3], // linear
}
const BLACK_LEATHER: [f32; 3] = [0.012, 0.011, 0.011];
const DARK_BROWN: [f32; 3] = [0.040, 0.020, 0.010];
const BROWN: [f32; 3] = [0.100, 0.048, 0.020];

pub fn shoes(w: &Wearer, rnd: &mut dyn FnMut() -> f32) -> Shoes {
    let boot = match w.trade.filter(|_| w.age < 70.0) {
        Some(t) => matches!(t, MINE | COLLIERY | QUARRY | BUILDER | SMITH | ENGINES | GARAGE | PLANT | FARM | HERDS | BOATS | WOODS | CARTER | BREWER),
        None => rnd() < if w.woman { 0.15 } else { 0.5 },
    };
    // boots are the darker
    let l: &[[f32; 3]] = if boot { &[BLACK_LEATHER, BLACK_LEATHER, DARK_BROWN] } else { &[BLACK_LEATHER, DARK_BROWN, BROWN] };
    let mut colour = l[((rnd() * l.len() as f32) as usize).min(l.len() - 1)];
    if w.wealth < 0.34 {
        let grey = 0.3 * colour[0] + 0.6 * colour[1] + 0.1 * colour[2];
        colour = colour.map(|c| c + (grey - c) * 0.5 + 0.006);
    }
    Shoes { boot, colour }
}

// Hats. Out of doors nearly everybody wears something on the head, and from the camera above it is what tells people apart. What it
// is follows from trade, means, age, sex and the warmth of the day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HatKind {
    FlatCap,
    Felt,   // brimmed, with a ribbon
    Straw,  // wide and flat
    Scarf,  // tied over the hair, down to the nape
    Cloche, // close bell
    Knit,
    Miner, // leather cap with a lamp
}
#[derive(Clone, Copy, Debug)]
pub struct Hat {
    pub kind: HatKind,
    pub colour: [f32; 3], // linear
    pub trim: [f32; 3],   // ribbon, turned-up edge, lamp
}

pub fn hat(w: &Wearer, rnd: &mut dyn FnMut() -> f32) -> Option<Hat> {
    use HatKind::*;
    let job = w.trade.filter(|_| w.age < 70.0);
    let below = matches!(job, Some(MINE | COLLIERY));
    let (bare, r) = (rnd() < 0.08, rnd());
    if bare && !below {
        return None;
    }
    let (old, rich, poor) = (w.age >= 62.0, w.wealth >= 0.62, w.wealth < 0.34);
    let (cold, warm) = (w.warm < 5.0, w.warm > 18.0);
    let office = matches!(job, Some(DOCTOR | CHEMIST | OFFICE | HALL | TEACHER));
    let field = matches!(job, Some(FARM | HERDS));
    let kind = if below {
        Miner
    } else if w.woman {
        if cold {
            if rich || office { Cloche } else if r < 0.5 { Knit } else { Scarf }
        } else if field && warm {
            if r < 0.6 { Straw } else { Scarf }
        } else if rich || office {
            Cloche
        } else if job.is_some() || old || poor {
            if r < 0.85 { Scarf } else { Cloche }
        } else if r < 0.55 {
            Cloche
        } else {
            Scarf
        }
    } else if job == Some(BOATS) {
        Knit
    } else if field && warm {
        Straw
    } else if rich || office {
        if warm && r < 0.3 { Straw } else { Felt }
    } else if cold {
        if r < 0.55 { Knit } else { FlatCap }
    } else if warm && r < 0.25 {
        Straw
    } else if r < if old { 0.55 } else if w.age < 26.0 { 0.9 } else { 0.72 } {
        FlatCap
    } else {
        Felt
    };
    let mut one = |l: &[Dye]| l[((rnd() * l.len() as f32) as usize).min(l.len() - 1)];
    let (colour, trim) = match kind {
        FlatCap => {
            let c = one(&[GREY, GREY, CHARCOAL, WALNUT, TAN, TAN, NAVY, LODEN, FADED]);
            (c, c)
        }
        Felt => (one(&[CHARCOAL, BLACK, WALNUT, GREY, GREY, TAN]), one(&[BLACK, WINE, BOTTLE, WALNUT])),
        Straw => (one(&[TAN, OCHRE]), one(&[BLACK, WALNUT, NAVY, MADDER])),
        Scarf => {
            let c = one(if old { &[BLACK, CHARCOAL, NAVY, GREY] } else { &[MADDER, INDIGO, FADED, RUST, WHITE, LINEN, OCHRE, BOTTLE] });
            (c, c)
        }
        Cloche => (one(if old { &[BLACK, CHARCOAL, PLUM, WALNUT] } else { &[WINE, BOTTLE, NAVY, PLUM, TAN, RUST, OCHRE, LINEN] }), one(&[BLACK, LINEN, CHARCOAL])),
        Knit => {
            let c = one(&[NAVY, MADDER, CHARCOAL, ECRU, BOTTLE, RUST]);
            (c, one(&[c, c, ECRU, NAVY]))
        }
        Miner => (one(&[BLACK, WALNUT, CHARCOAL]), OCHRE),
    };
    let lin = |d: Dye| super::cloth::dye(&d).to_array();
    Some(Hat { kind, colour: lin(colour), trim: lin(trim) })
}

// the head a hat is made for, seen from the head bone as modelled: x to the side, y up, z forward
#[derive(Clone, Copy, Debug)]
pub struct HeadSize {
    pub mid: Vec3, // the middle of the skull at the height the hat sits
    pub wide: f32, // half the width there
    pub long: f32, // half the length there, brow to back
    pub up: f32,   // from there to the top of the skull
}
const HAT_SITS: f32 = 0.07; // under the top of the head: over the brow and the ears
impl HeadSize {
    // of a body: its points, and where the head bone is. Above that joint there is nothing but head
    pub fn of(points: &[Vec3], joint: Vec3) -> HeadSize {
        let head = |p: &&Vec3| p.y > joint.y && (p.x - joint.x).abs() < 0.2 && (p.z - joint.z).abs() < 0.25;
        let top = points.iter().filter(head).fold(joint.y + 0.1, |a, p| a.max(p.y));
        let y = top - HAT_SITS;
        let (lo, hi) = points.iter().filter(head).filter(|p| (p.y - y).abs() < 0.015).fold((Vec3::MAX, Vec3::MIN), |m, p| (m.0.min(*p), m.1.max(*p)));
        let (lo, hi) = if lo.x < hi.x { (lo, hi) } else { (joint - Vec3::splat(0.08), joint + Vec3::splat(0.095)) };
        HeadSize { mid: Vec3::new(0.0, y - joint.y, (lo.z + hi.z) * 0.5 - joint.z), wide: (hi.x - lo.x) * 0.5, long: (hi.z - lo.z) * 0.5, up: HAT_SITS }
    }
}

const HAT_GAP: f32 = 0.016; // between skull and crown: room for the hair pressed flat
const HAIR_IN: f32 = 0.012; // hair stays this far inside the crown (a lock is so wide to either side)

// One small rigid mesh: where its points are seen from the head bone, which way they face, their colour
#[derive(Clone, Debug)]
pub struct HatMesh {
    pub points: Vec<(Vec3, Vec3, [f32; 3])>,
    pub idx: Vec<u32>,
    pub cloth: usize, // of cloth::CLOTHS
    head: HeadSize,
    edge: [f32; 2], // how low it comes over the hair, in front and behind
}
// the height at an angle round the head (cos 1 in front) of an edge that is so high in front and behind; the sides are nearer the back
fn around_at(y: [f32; 2], cos: f32) -> f32 {
    let t = (0.5 + 0.5 * cos) * (0.5 + 0.5 * cos);
    y[1] + (y[0] - y[1]) * t
}
impl HatMesh {
    // a point of hair (from the head bone), pushed in under the crown if the hat is over it
    pub fn tuck(&self, p: Vec3) -> Vec3 {
        let h = &self.head;
        let q = p - h.mid;
        let flat = Vec2::new(q.x, q.z);
        let cos = if flat.length_squared() > 1e-8 { flat.y / flat.length() } else { 1.0 };
        if q.y <= around_at(self.edge, cos) {
            return p;
        }
        let r = Vec3::new(h.wide, h.up, h.long) + Vec3::splat(HAT_GAP - HAIR_IN);
        let mut d = q / r;
        d.y = d.y.max(0.0);
        let far = d.length();
        if far <= 1.0 {
            return p;
        }
        h.mid + Vec3::new(q.x / far, if q.y > 0.0 { q.y / far } else { q.y }, q.z / far)
    }

    // a band from one ring of points to the next
    fn band(&mut self, a: &[Vec3], b: &[Vec3], colour: [f32; 3], closed: bool) {
        let n = a.len();
        let first = self.points.len() as u32;
        for (ring, other, flip) in [(a, b, 1.0), (b, a, -1.0f32)] {
            for i in 0..n {
                let (l, r) = if closed { ((i + n - 1) % n, (i + 1) % n) } else { (i.saturating_sub(1), (i + 1).min(n - 1)) };
                // round the head times from this ring to the other: outwards and up
                let along = (ring[r] - ring[l]) + (other[r] - other[l]);
                let across = (other[i] - ring[i]) * flip;
                let mut out = across.cross(along).normalize_or(Vec3::Y);
                let from = ring[i] - self.head.mid;
                if out.dot(Vec3::new(from.x, from.y.max(0.0) + 0.02, from.z)) < 0.0 {
                    out = -out;
                }
                self.points.push((ring[i], out, colour));
            }
        }
        let n = n as u32;
        for i in 0..if closed { n } else { n - 1 } {
            let j = (i + 1) % n;
            for t in [[i, j, n + i], [j, n + j, n + i]] {
                let [p, q, r] = t.map(|k| self.points[(first + k) as usize].0);
                if (q - p).cross(r - p).length_squared() > 1e-12 {
                    self.idx.extend(t.map(|k| first + k));
                }
            }
        }
    }
}

const ROUND: usize = 12; // points round a hat
// one ring of a hat: how far out as a share of the crown's radius and in metres more, how high in front and behind (from where the
// hat sits), how far forward; then the colour of the band that ends here (false: the hat's, true: the trim)
type Ring = (f32, f32, [f32; 2], f32, bool);

// The one builder of hats: for the body drawn in full (cloth.rs), the meshes and so the pictures (npc_lod.rs) and the stand-ins (look.rs)
pub fn hat_mesh(hat: &Hat, head: HeadSize) -> HatMesh {
    use HatKind::*;
    let up = head.up + HAT_GAP;
    let level = |y: f32| [y, y];
    // a round crown from a ring at the edge: the rings above it
    let dome = |z: f32, high: f32| -> [Ring; 4] { [(0.99, 0.0, level(up * 0.45), z, false), (0.86, 0.0, level(up * 0.80), z, false), (0.55, 0.0, level(up * 0.99), z, false), (0.0, 0.0, level(up + high), z, false)] };
    let (rings, edge, cloth): (Vec<Ring>, [f32; 2], usize) = match hat.kind {
        // flat and full on top, drawn forward over the peak
        FlatCap => (vec![(1.02, 0.0, [0.008, -0.012], 0.0, false), (1.22, 0.0, [up * 0.55, up * 0.35], 0.012, false), (1.02, 0.0, level(up * 0.93), 0.016, false), (0.0, 0.0, level(up + 0.004), 0.010, false)], [0.008, -0.012], WOOL),
        Felt => (vec![(1.0, 0.068, level(-0.002), 0.0, false), (1.0, 0.0, level(0.006), 0.0, false), (0.98, 0.0, level(0.032), 0.0, true), (0.90, 0.0, level(up + 0.022), 0.0, false), (0.62, 0.0, level(up + 0.038), 0.0, false), (0.0, 0.0, level(up + 0.018), 0.0, false)], [0.0, 0.0], WOOL),
        Straw => (vec![(1.0, 0.105, level(-0.008), 0.0, false), (1.02, 0.0, level(0.004), 0.0, false), (1.0, 0.0, level(0.034), 0.0, true), (0.94, 0.0, level(up + 0.004), 0.0, false), (0.62, 0.0, level(up + 0.012), 0.0, false), (0.0, 0.0, level(up + 0.012), 0.0, false)], [0.0, 0.0], FLAX),
        Scarf => ([(1.10, 0.0, [0.004, -0.105], 0.0, false), (1.09, 0.0, [0.026, -0.035], 0.0, false)].into_iter().chain(dome(0.0, 0.004)).collect(), [0.004, -0.105], FLAX),
        Cloche => ([(1.07, 0.022, [-0.014, -0.062], 0.0, false), (1.03, 0.0, [0.004, -0.030], 0.0, false), (1.03, 0.0, [0.024, -0.006], 0.0, true)].into_iter().chain(dome(0.0, 0.016)).collect(), [-0.014, -0.062], WOOL),
        Knit => ([(1.07, 0.0, [-0.006, -0.030], 0.0, false), (1.09, 0.0, [0.030, 0.008], 0.0, true)].into_iter().chain(dome(0.0, 0.040)).collect(), [-0.006, -0.030], WOOL),
        Miner => ([(1.04, 0.0, [0.006, -0.014], 0.0, false)].into_iter().chain(dome(0.0, 0.006)).collect(), [0.006, -0.014], LEATHER),
    };
    let mut m = HatMesh { points: vec![], idx: vec![], cloth, head, edge };
    let at = |mul: f32, out: f32, y: [f32; 2], z: f32, t: f32| {
        let (s, c) = t.sin_cos();
        head.mid + Vec3::new(s * ((head.wide + HAT_GAP) * mul + out), around_at(y, c), c * ((head.long + HAT_GAP) * mul + out) + z)
    };
    let ring = |r: &Ring| -> Vec<Vec3> { (0..ROUND).map(|i| at(r.0, r.1, r.2, r.3, i as f32 / ROUND as f32 * std::f32::consts::TAU)).collect() };
    for w in rings.windows(2) {
        m.band(&ring(&w[0]), &ring(&w[1]), if w[1].4 { hat.trim } else { hat.colour }, true);
    }
    // the peak of a cap, over the eyes
    if matches!(hat.kind, FlatCap | Miner) {
        let (long, y) = if hat.kind == FlatCap { (0.048, 0.008) } else { (0.032, 0.006) };
        const N: usize = 7;
        let (inner, outer): (Vec<Vec3>, Vec<Vec3>) = (0..N).map(|i| {
            let k = i as f32 / (N - 1) as f32 * 2.0 - 1.0;
            let t = k * 1.15;
            let out = long * (k * std::f32::consts::FRAC_PI_2).cos().max(0.0).sqrt();
            (at(1.02, 0.0, level(y), 0.0, t), at(1.02, out, level(y - out * 0.25), 0.0, t))
        }).unzip();
        m.band(&outer, &inner, hat.colour, false);
    }
    let ball = |m: &mut HatMesh, mid: Vec3, r: Vec3, colour: [f32; 3]| {
        let rings: Vec<Vec<Vec3>> = [-1.0f32, -0.5, 0.5, 1.0].iter().map(|h| (0..6).map(|i| (i as f32 / 6.0 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| {
            let out = if h.abs() > 0.9 { 0.0 } else { 1.0 };
            mid + r * Vec3::new(c * out, *h, s * out)
        }).collect()).collect();
        let first = m.points.len();
        for w in rings.windows(2) {
            m.band(&w[0], &w[1], colour, true);
        }
        // (it faces out from its own middle, not from the head's)
        for p in &mut m.points[first..] {
            p.1 = ((p.0 - mid) / r).normalize_or(Vec3::Y);
        }
    };
    if hat.kind == Miner {
        let p = at(1.0, 0.012, level(0.040), 0.0, 0.0);
        ball(&mut m, p, Vec3::new(0.018, 0.022, 0.018), hat.trim);
    }
    // the knot's ends at the nape
    if hat.kind == Scarf {
        let p = at(1.06, 0.012, level(-0.09), 0.0, std::f32::consts::PI);
        ball(&mut m, p, Vec3::new(0.030, 0.038, 0.018), hat.colour);
    }
    m
}

// Makes the foot of the body as modelled into a shoe or a boot. p, n: every point of the body and which way it faces; leg: those
// of one leg below the knee; ankle, ball: its joints. In front of the ankle all points go onto one smooth outline round the toes
// (flat sole on the floor, round toe cap), so that no toe shows; round the heel and the shaft they move out by the leather's
// thickness. Returns the points that are leather.
pub fn last(p: &mut [Vec3], n: &mut [Vec3], leg: &[usize], ankle: Vec3, ball: Vec3, floor: f32, boot: bool) -> Vec<usize> {
    let ankle_h = ankle.y - floor;
    let k = ankle_h / 0.075;
    let thick = if boot { 0.007 } else { 0.004 } * k;
    let collar = ankle_h + if boot { 0.11 * k } else { 0.0 };
    let fwd = ((ball - ankle) * Vec3::new(1.0, 0.0, 1.0)).normalize_or(Vec3::Z);
    let side = Vec3::Y.cross(fwd);
    let on = |q: Vec3| ((q - ankle).dot(fwd), (q - ankle).dot(side), q.y - floor);
    let leather: Vec<usize> = leg.iter().copied().filter(|v| p[*v].y - floor <= collar).collect();
    let foot: Vec<(f32, f32, f32)> = leather.iter().map(|v| on(p[*v])).filter(|q| q.2 <= ankle_h * 1.2).collect();
    let begin = 0.025 * k;
    let tip = foot.iter().fold(f32::MIN, |a, q| a.max(q.0));
    let cap = tip - 0.045 * k;
    if cap <= begin {
        return leather;
    }
    // the outline at so many places from the instep to where the toe cap begins: middle, half width, height
    const AT: usize = 6;
    let step = (cap - begin) / (AT - 1) as f32;
    let mut outline: [Option<[f32; 3]>; AT] = std::array::from_fn(|i| {
        let a = begin + step * i as f32;
        let near = foot.iter().filter(|q| q.0 >= a - step && (q.0 <= a + step || i == AT - 1));
        let (lo, hi, high) = near.fold((f32::MAX, f32::MIN, f32::MIN), |m, q| (m.0.min(q.1), m.1.max(q.1), m.2.max(q.2)));
        (lo <= hi).then(|| [(lo + hi) * 0.5, (hi - lo) * 0.5 + thick, high + thick])
    });
    for i in (0..AT - 1).rev() {
        outline[i] = outline[i].or(outline[i + 1]);
    }
    let smooth = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for &v in &leather {
        let (a, s, h) = on(p[v]);
        // heel and shaft: out along the normal, the sole flat
        let mut back = p[v] + n[v] * thick;
        back.y = if back.y - floor < 0.015 * k { floor } else { back.y };
        let front = smooth(begin, begin + 0.035 * k, a) * (1.0 - smooth(ankle_h * 0.9, ankle_h * 1.2, h));
        if front <= 0.0 {
            p[v] = back;
            continue;
        }
        let x = ((a - begin) / step).clamp(0.0, (AT - 1) as f32);
        let i = (x as usize).min(AT - 2);
        let (Some(o0), Some(o1)) = (outline[i], outline[i + 1].or(outline[i])) else { continue };
        let [mid, wide, high]: [f32; 3] = std::array::from_fn(|j| o0[j] + (o1[j] - o0[j]) * (x - i as f32));
        let (half, long) = (high * 0.5, tip + thick - cap);
        let mut d = Vec3::new((s - mid) / wide, (h - half) / half, (a - cap).max(0.0) / long);
        if d.length_squared() < 1e-4 {
            d = Vec3::new(n[v].dot(side), n[v].y, n[v].dot(fwd).max(0.0));
        }
        // a box with round edges, squarer at the sole than on top
        let (round, e) = (2.4f32, if d.y < 0.0 { 6.0f32 } else { 2.4 });
        let flat = d.x.abs().powf(round) + d.z.abs().powf(round);
        d /= (flat.powf(e / round) + d.y.abs().powf(e)).powf(1.0 / e).max(1e-6);
        let flat = d.x.abs().powf(round) + d.z.abs().powf(round);
        let out = if flat > 0.0 { e * flat.powf(e / round - 1.0) } else { 0.0 };
        let way = side * (out * d.x.abs().powf(round - 1.0) * d.x.signum() / wide)
            + Vec3::Y * (e * d.y.abs().powf(e - 1.0) * d.y.signum() / half)
            + fwd * (out * d.z.powf(round - 1.0) / long);
        let along = if d.z > 0.0 { cap + d.z * long } else { a };
        let mut q = ankle + fwd * along + side * (mid + d.x * wide);
        q.y = floor + (half + d.y * half).max(0.0);
        p[v] = back.lerp(q, front);
        n[v] = n[v].lerp(way.normalize_or(n[v]), front).normalize_or(n[v]);
    }
    leather
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::cloth::WEARS;

    fn dice(seed: u32) -> impl FnMut() -> f32 {
        let mut s = seed;
        move || {
            s = worldsim::grid::hash(s.wrapping_add(0x9e37_79b9));
            (s >> 8) as f32 / 16777216.0
        }
    }
    // everybody there can be: every trade and none, both sexes, several ages, means and days
    fn everybody(mut f: impl FnMut(&Wearer, [Option<Garment>; 3])) {
        let mut seed = 1;
        for trade in std::iter::once(None).chain((0..25).map(Some)) {
            for woman in [false, true] {
                for age in [19.0, 40.0, 75.0] {
                    for wealth in [0.1, 0.5, 0.9] {
                        for warm in [-5.0, 14.0, 27.0] {
                            for _ in 0..4 {
                                seed += 1;
                                let w = Wearer { woman, age, trade, wealth, warm };
                                f(&w, outfit(&w, &mut dice(seed)));
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn everybody_is_fully_clothed_in_the_dyes_of_the_time() {
        everybody(|w, l| {
            let top = l[0].expect("something on the upper body");
            assert!(top.wear == DRESS || l[1].is_some(), "{w:?}: nothing on the legs");
            for g in l.iter().flatten() {
                assert!(DYES.contains(&[g.k[4], g.k[5], g.k[6]]), "{w:?}: {} has a colour of its own", WEARS[g.wear].0);
                assert!(!["crop top", "t-shirt", "briefs", "shorts", "bermudas", "leggings", "capris", "mini skirt"].contains(&WEARS[g.wear].0), "{w:?}: {}", WEARS[g.wear].0);
            }
        });
    }
    #[test]
    fn everybody_is_shod_in_black_or_brown() {
        let mut seed = 7;
        everybody(|w, _| {
            seed += 1;
            let s = shoes(w, &mut dice(seed));
            let [r, g, b] = s.colour;
            assert!(r >= g && g >= b && r < 0.15, "{w:?}: {:?}", s.colour);
            match w.trade.filter(|_| w.age < 70.0) {
                Some(FARM | COLLIERY | SMITH) => assert!(s.boot, "{w:?}"),
                Some(DOCTOR | OFFICE | BAKER) => assert!(!s.boot, "{w:?}"),
                _ => {}
            }
        });
    }
    fn head() -> HeadSize {
        HeadSize { mid: Vec3::new(0.0, 0.11, 0.012), wide: 0.077, long: 0.097, up: 0.07 }
    }
    const KINDS: [HatKind; 7] = [HatKind::FlatCap, HatKind::Felt, HatKind::Straw, HatKind::Scarf, HatKind::Cloche, HatKind::Knit, HatKind::Miner];
    // how far from `from` towards `way` the hat is
    fn ray(m: &HatMesh, from: Vec3, way: Vec3) -> Option<f32> {
        m.idx.chunks_exact(3).filter_map(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.points[i as usize].0);
            let (e1, e2) = (b - a, c - a);
            let h = way.cross(e2);
            let det = e1.dot(h);
            if det.abs() < 1e-12 {
                return None;
            }
            let s = from - a;
            let u = s.dot(h) / det;
            let q = s.cross(e1);
            let v = way.dot(q) / det;
            let d = e2.dot(q) / det;
            (u >= -1e-4 && v >= -1e-4 && u + v <= 1.0 + 1e-4 && d > 0.0).then_some(d)
        }).fold(None, |a: Option<f32>, d| Some(a.map_or(d, |a| a.max(d))))
    }
    // every hat, from every side and from above: the skull is inside it with room to spare, and so is hair that has been tucked in
    #[test]
    fn a_hat_covers_the_skull_and_the_hair_under_it() {
        let h = head();
        for kind in KINDS {
            let m = hat_mesh(&Hat { kind, colour: [0.1; 3], trim: [0.2; 3] }, h);
            assert!(m.idx.len() / 3 <= 200, "{kind:?}: {} triangles", m.idx.len() / 3);
            assert!(m.idx.iter().all(|i| (*i as usize) < m.points.len()));
            assert!(m.points.iter().all(|p| p.0.is_finite() && p.1.is_normalized() && (p.0 - h.mid).length() < 0.25), "{kind:?}");
            println!("{kind:?}: {} triangles", m.idx.len() / 3);
            for i in 0..48 {
                for j in 0..12 {
                    let (s, c) = (i as f32 / 48.0 * std::f32::consts::TAU).sin_cos();
                    let (sl, cl) = (0.12 + j as f32 * 0.12).sin_cos();
                    let way = Vec3::new(s * cl, sl, c * cl);
                    let skull = 1.0 / (way / Vec3::new(h.wide, h.up, h.long)).length();
                    let far = ray(&m, h.mid, way).unwrap_or_else(|| panic!("{kind:?}: a hole towards {way}"));
                    assert!(far > skull + 0.004, "{kind:?}: {way}: hat {far}, skull {skull}");
                    // hair standing 3 cm off the skull
                    let hair = m.tuck(h.mid + way * (skull + 0.03)) - h.mid;
                    assert!(hair.length() < far - 0.002, "{kind:?}: {way}: hat {far}, hair {}", hair.length());
                }
            }
            // hair well below it is left alone
            let low = h.mid + Vec3::new(0.1, -0.2, 0.0);
            assert_eq!(m.tuck(low), low);
        }
    }
    // the outline from above is what tells hats apart
    #[test]
    fn brims_and_peaks_stand_out() {
        let h = head();
        let reach = |kind| {
            let m = hat_mesh(&Hat { kind, colour: [0.1; 3], trim: [0.2; 3] }, h);
            let side = m.points.iter().fold(0.0f32, |a, p| a.max(p.0.x.abs())) - h.wide;
            let front = m.points.iter().fold(0.0f32, |a, p| a.max(p.0.z)) - h.mid.z - h.long;
            (side, front)
        };
        assert!(reach(HatKind::Straw).0 > reach(HatKind::Felt).0 + 0.02);
        assert!(reach(HatKind::Felt).0 > reach(HatKind::FlatCap).0 + 0.03);
        assert!(reach(HatKind::FlatCap).1 > reach(HatKind::FlatCap).0 + 0.015, "a peak in front");
    }
    #[test]
    fn a_made_up_head_is_measured() {
        let joint = Vec3::new(0.0, 1.55, 0.0);
        let mid = joint + Vec3::new(0.0, 0.08, 0.015);
        let r = Vec3::new(0.078, 0.12, 0.098);
        let pts: Vec<Vec3> = (0..=40).flat_map(|j| (0..40).map(move |i| {
            let (s, c) = (i as f32 / 40.0 * std::f32::consts::TAU).sin_cos();
            let (sl, cl) = ((j as f32 / 40.0 - 0.5) * std::f32::consts::PI).sin_cos();
            mid + r * Vec3::new(s * cl, sl, c * cl)
        })).collect();
        let h = HeadSize::of(&pts, joint);
        assert!((h.mid.y - 0.13).abs() < 0.002 && (h.mid.z - 0.015).abs() < 0.002, "{h:?}");
        assert!((h.wide - r.x * 0.91).abs() < 0.006 && (h.long - r.z * 0.91).abs() < 0.006, "{h:?}");
    }
    #[test]
    fn most_wear_a_hat_that_suits_them() {
        let (mut seed, mut all, mut bare, mut seen) = (3, 0, 0, std::collections::HashSet::new());
        everybody(|w, _| {
            seed += 1;
            let h = hat(w, &mut dice(seed));
            all += 1;
            let Some(h) = h else {
                bare += 1;
                return;
            };
            seen.insert(h.kind as u8);
            if w.woman {
                assert!(!matches!(h.kind, HatKind::FlatCap | HatKind::Felt), "{w:?}");
            } else {
                assert!(!matches!(h.kind, HatKind::Scarf | HatKind::Cloche), "{w:?}");
            }
            if w.warm < 0.0 {
                assert!(h.kind != HatKind::Straw, "{w:?}");
            }
            if w.age < 70.0 && matches!(w.trade, Some(MINE | COLLIERY)) {
                assert_eq!(h.kind, HatKind::Miner);
            }
        });
        assert!(bare * 6 < all && bare > 0, "{bare} of {all} bare-headed");
        assert_eq!(seen.len(), KINDS.len());
    }
    // a made-up bare foot: five toes with gaps between them, a heel and a shin
    #[test]
    fn no_toe_shows_and_the_sole_is_on_the_floor() {
        let (floor, ankle, ball) = (1.0, Vec3::new(0.1, 1.075, 0.0), Vec3::new(0.1, 1.02, 0.12));
        let ring = |mid: Vec3, rx: f32, ry: f32| (0..8).map(move |i| (i as f32 / 8.0 * std::f32::consts::TAU).sin_cos()).map(move |(s, c)| (mid + Vec3::new(c * rx, s * ry, 0.0), Vec3::new(c, s, 0.0)));
        let mut pts: Vec<(Vec3, Vec3)> = vec![];
        for z in [-0.04, 0.0, 0.04, 0.08, 0.12] {
            pts.extend(ring(Vec3::new(0.1, floor + 0.03, z), 0.045, 0.03));
        }
        let toes = pts.len();
        for t in 0..5 {
            for z in [0.14, 0.16, 0.18 - 0.008 * t as f32] {
                pts.extend(ring(Vec3::new(0.064 + 0.018 * t as f32, floor + 0.012, z), 0.007, 0.012));
            }
        }
        let shin = pts.len();
        for y in [0.13, 0.17, 0.30] {
            pts.extend((0..8).map(|i| (i as f32 / 8.0 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| (Vec3::new(0.1 + 0.035 * c, floor + y, 0.035 * s), Vec3::new(c, 0.0, s))));
        }
        let all: Vec<usize> = (0..pts.len()).collect();
        for boot in [false, true] {
            let (mut p, mut n): (Vec<Vec3>, Vec<Vec3>) = pts.iter().copied().unzip();
            let leather = last(&mut p, &mut n, &all, ankle, ball, floor, boot);
            assert!(leather.iter().all(|v| p[*v].y >= floor - 1e-5 && p[*v].is_finite() && n[*v].is_normalized()), "below the floor");
            assert!((leather.iter().fold(f32::MAX, |a, v| a.min(p[*v].y)) - floor).abs() < 1e-5, "the sole hangs in the air");
            // the toes have become one surface: none stands out past the leather, and the gaps between them are closed
            let top = (toes..shin).fold(f32::MIN, |a, v| a.max(p[v].y));
            assert!(top > floor + 0.024, "the cap does not cover the toes: {top}");
            // nothing is left standing between them, inside the outline
            let inside = |q: Vec3| (q.x - 0.1).abs() < 0.03 && (q.y - floor - 0.014).abs() < 0.007 && q.z < 0.17;
            assert!(pts[toes..shin].iter().any(|q| inside(q.0)));
            assert!(!p[toes..shin].iter().any(|q| inside(*q)), "a gap between two toes is left");
            assert_eq!(leather.contains(&shin), boot, "only a boot goes up the shin");
            assert_eq!(p[pts.len() - 1], pts[pts.len() - 1].0, "the leg above is as it was");
        }
    }
    #[test]
    fn a_cold_day_brings_out_a_coat_or_a_jacket() {
        everybody(|w, l| {
            if w.warm < 0.0 {
                assert!(l[2].is_some_and(|g| g.wear != WAISTCOAT || w.trade.is_some()), "{w:?}: {:?}", l[2].map(|g| WEARS[g.wear].0));
            }
        });
    }
    // a sleeve the colour of an arm reads as a bare arm, above all in the evening sun: the pale dyes lean to blue, not to red
    #[test]
    fn no_pale_dye_looks_like_skin() {
        for d in DYES.iter().filter(|d| d[1] >= 0.7) {
            let c = garment(SHIRT, 0, *d, FLAX).colour();
            assert!(c.x <= c.y, "{d:?}");
        }
    }
    // a miner, a doctor, a farmer and a baker are not dressed the same
    #[test]
    fn trades_look_different() {
        let of = |t| {
            let w = Wearer { woman: false, age: 40.0, trade: Some(t), wealth: 0.5, warm: 14.0 };
            (0..40).map(|s| outfit(&w, &mut dice(s)).map(|g| g.map(|g| (g.wear, g.colour().to_array().map(|c| (c * 100.0) as i32))))).collect::<std::collections::HashSet<_>>()
        };
        let l = [of(MINE), of(DOCTOR), of(FARM), of(BAKER), of(BOATS), of(SMITH)];
        for i in 0..l.len() {
            for j in 0..i {
                assert!(l[i].is_disjoint(&l[j]), "{i} and {j}");
            }
        }
    }
}
