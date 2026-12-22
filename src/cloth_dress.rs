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

// What the hour calls for: the clothes of the trade, one's own, or on a Sunday the best one has
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occasion {
    Work,
    Own,
    Best,
}
impl Wearer {
    // the same person as they are dressed for it. Off work nothing of the trade is worn; the Sunday best is a little above the means
    pub fn at(self, o: Occasion) -> Wearer {
        match o {
            Occasion::Work => self,
            Occasion::Own => Wearer { trade: None, ..self },
            Occasion::Best => Wearer { trade: None, wealth: (self.wealth + 0.3).min(1.0), ..self },
        }
    }
}
// Mornings and evenings are colder than the day: by so many degrees
pub fn chill(hour: f32) -> f32 {
    if !(8.5..19.0).contains(&hour) { 5.0 } else { 0.0 }
}
// Below this something warm goes over the rest
pub const CHILLY: f32 = 11.0;
// A jacket or a coat over what they wear, if only shirtsleeves or a waistcoat are there. The rest stays as it was
pub fn wrap(w: &Wearer, worn: &mut [Option<Garment>; 3], rnd: &mut dyn FnMut() -> f32) {
    if worn[2].is_some_and(|g| g.wear != WAISTCOAT) {
        return;
    }
    let (kind, r) = (rnd(), rnd());
    let own: &[Dye] = if w.age >= 62.0 { &[BLACK, CHARCOAL, NAVY, WALNUT, GREY] } else if w.wealth >= 0.62 { &RICH } else if w.wealth < 0.34 { &POOR } else { &MIDDLING };
    let coat = w.warm < 5.0 || ((w.wealth >= 0.62 || w.age >= 62.0) && kind < 0.6);
    worn[2] = Some(garment(if coat { COAT } else { JACKET }, 2, own[((r * own.len() as f32) as usize).min(own.len() - 1)], WOOL));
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
                // a man's trousers are sober, whatever is over them
                let d = age_dye(pick(if rich { &[CHARCOAL, NAVY, GREY, BLACK] } else { &[WALNUT, CHARCOAL, GREY, TAN, WALNUT] }, rnd()), rnd());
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

// Beards and moustaches: of about 1930, when most shaved. More among the old and those who work out of doors or on the water
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beard {
    Moustache,
    Short, // with a moustache
    Full,  // with a moustache
}
pub fn beard(w: &Wearer, rnd: &mut dyn FnMut() -> f32) -> Option<Beard> {
    let (r, kind) = (rnd(), rnd());
    if w.woman || w.age < 21.0 {
        return None;
    }
    let by_age = if w.age < 26.0 { 0.10 } else if w.age < 45.0 { 0.25 } else if w.age < 62.0 { 0.40 } else { 0.55 };
    let by_trade = match w.trade {
        Some(BOATS | WOODS | FARM | HERDS | CARTER | QUARRY | SMITH) => 0.15,
        Some(DOCTOR | TEACHER | OFFICE | HALL | CHEMIST) => -0.05,
        Some(BAKER | HOSPITAL | SHOP | INN) => -0.12,
        _ => 0.0,
    };
    if r >= by_age + by_trade {
        return None;
    }
    let full = if w.age >= 62.0 { 0.35 } else if matches!(w.trade, Some(BOATS | WOODS)) { 0.25 } else { 0.08 };
    Some(if kind < full { Beard::Full } else if kind > 0.6 { Beard::Short } else { Beard::Moustache })
}

// where the nose and the chin of a head are, seen from the head bone as modelled
#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub nose: f32, // height of its tip
    pub chin: f32, // height of the point of the chin
    pub mid: f32,  // z of the middle of the head
}
impl Face {
    // of a body's points: the nose is what stands out most; the chin is the lowest of what stands nearly as far out under it
    pub fn of(points: &[Vec3], joint: Vec3, head: &HeadSize) -> Face {
        let top = joint.y + head.mid.y + head.up;
        let line = |p: &&Vec3| (p.x - joint.x).abs() < 0.015;
        let nose = points.iter().filter(line).filter(|p| p.y > top - 0.19 && p.y < top - 0.10).fold(None, |a: Option<Vec3>, p| Some(a.map_or(*p, |a| if p.z > a.z { *p } else { a })));
        let nose = nose.unwrap_or(joint + Vec3::new(0.0, head.mid.y - 0.07, head.mid.z + head.long));
        let chin = points.iter().filter(line).filter(|p| p.y > nose.y - 0.105 && p.y < nose.y - 0.045 && p.z > nose.z - 0.045).fold(f32::MAX, |a, p| a.min(p.y));
        let chin = if chin < f32::MAX { chin } else { nose.y - 0.075 };
        Face { nose: nose.y - joint.y, chin: chin - joint.y, mid: head.mid.z }
    }
}

// Added to the hat, if there is one, or else by itself: a rigid piece on the head, so that everything that draws a hat draws it
// without more (full, mesh, picture, shadows). It lies on the face as it is: each place is as far out as the skin there
pub fn add_beard(m: &mut Option<HatMesh>, kind: Beard, colour: [f32; 3], head: HeadSize, face: Face, points: &[Vec3], joint: Vec3) {
    let m = m.get_or_insert_with(|| HatMesh { points: vec![], idx: vec![], cloth: WOOL, head, edge: [9.0, 9.0] });
    let axis = joint + Vec3::new(0.0, 0.0, face.mid);
    // how far the skin is from the head's axis, in a direction (0 ahead) and at a height
    let out = |a: f32, y: f32| {
        points.iter().filter(|p| (p.y - joint.y - y).abs() < 0.012).filter_map(|p| {
            let q = Vec2::new(p.x - axis.x, p.z - axis.z);
            let far = q.length();
            (far < 0.15 && q.x.atan2(q.y) - a < 0.17 && a - q.x.atan2(q.y) < 0.17).then_some(far)
        }).reduce(f32::max)
    };
    let at = |a: f32, y: f32, r: f32| {
        let (s, c) = a.sin_cos();
        Vec3::new(s * r, y, face.mid + c * r)
    };
    // the moustache: from the middle to either side over the mouth, drooping a little
    let lip: Vec<[Vec3; 2]> = (0..5).map(|i| {
        let t = i as f32 / 2.0 - 1.0;
        let a = t * 0.34;
        let (high, low) = (face.nose - 0.010 - 0.006 * t * t, face.nose - 0.024 - 0.008 * t * t);
        let r = out(a, face.nose - 0.022).or_else(|| out(a * 0.5, face.nose - 0.022)).unwrap_or(head.long * 0.95) + 0.006;
        [at(a, high, r), at(a, low, r - 0.001)]
    }).collect();
    let (upper, lower): (Vec<Vec3>, Vec<Vec3>) = lip.iter().map(|p| (p[0], p[1])).unzip();
    m.band(&upper, &lower, colour, false);
    if kind == Beard::Moustache {
        return;
    }
    let long = if kind == Beard::Full { 0.050 } else { 0.010 };
    // round the jaw from ear to ear: under the lip in front, up to the sideburns; down to under the chin
    const COLS: usize = 11;
    let mut rows: [Vec<Vec3>; 3] = Default::default();
    for i in 0..COLS {
        let t = i as f32 / (COLS - 1) as f32 * 2.0 - 1.0;
        let (a, side) = (t * 1.55, t.abs().powf(1.5));
        let top = face.nose - 0.040 + 0.045 * side;
        let low = face.chin + 0.030 * side;
        let mid = (top + low) * 0.5;
        let gap = 0.004 + long * 0.12;
        let r0 = out(a, top).unwrap_or(head.wide.max(head.long * (1.0 - side)));
        let r1 = out(a, mid).unwrap_or(r0 * 0.95);
        let r2 = out(a, low).unwrap_or(r1 * 0.92).max(r1 * 0.85);
        rows[0].push(at(a, top, r0 + 0.003));
        rows[1].push(at(a, mid, r1 + gap));
        rows[2].push(at(a, low - long * (1.0 - side) - 0.006, r2 + gap * 0.5));
    }
    m.band(&rows[0], &rows[1], colour, false);
    m.band(&rows[1], &rows[2], colour, false);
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

// Aprons, belts and neck scarves. An apron says at a glance what somebody does, and a pale one over dark clothes is seen from far off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Apron {
    pub bib: bool,   // up over the chest, with straps to the neck
    pub length: f32, // as a share of the way from the waist to the knee
    pub colour: [f32; 3], // linear
    pub cloth: usize,     // of cloth::CLOTHS
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Extras {
    pub apron: Option<Apron>,
    pub belt: Option<[f32; 3]>,  // linear
    pub scarf: Option<[f32; 3]>, // round the neck
}
impl Extras {
    pub fn any(&self) -> bool {
        self.apron.is_some() || self.belt.is_some() || self.scarf.is_some()
    }
}

// `worn`: what outfit() gave them
pub fn extras(w: &Wearer, worn: &[Option<Garment>; 3], rnd: &mut dyn FnMut() -> f32) -> Extras {
    if w.age < 15.0 {
        return Extras::default();
    }
    let job = w.trade.filter(|_| w.age < 70.0);
    let (chance, shade, neck, means) = (rnd(), rnd(), rnd(), rnd());
    let lin = |d: Dye| super::cloth::dye(&d).to_array();
    let one = |l: &[Dye]| lin(l[((shade * l.len() as f32) as usize).min(l.len() - 1)]);
    let apron = |bib: bool, length: f32, colour: [f32; 3], cloth: usize| Some(Apron { bib, length, colour, cloth });
    let outer = worn[2].map(|g| g.wear);
    let coat = outer == Some(COAT);
    let apron = match job {
        Some(BAKER) => apron(true, 1.05, one(&[WHITE, WHITE, LINEN]), COTTON),
        Some(SMITH) => apron(true, 1.15, one(&[WALNUT, TAN]), LEATHER),
        Some(JOINER) => apron(true, 0.95, one(&[TAN, ECRU, FADED]), FLAX),
        Some(SHOP) if !coat => apron(w.woman, 1.0, one(&[WHITE, LINEN]), COTTON),
        Some(INN) if !coat => apron(w.woman, 1.3, one(if w.woman { &[WHITE, LINEN] } else { &[WHITE, WHITE, BLACK] }), COTTON),
        // at home and over the stove
        None if w.woman && outer.is_none() => {
            let often = if w.wealth >= 0.62 { 0.3 } else if w.age >= 62.0 || w.wealth < 0.34 { 0.85 } else { 0.65 };
            (chance < often).then(|| Apron { bib: means < 0.75, length: 0.9, colour: one(if w.age >= 62.0 { &[LINEN, FADED, GREY, INDIGO] } else { &[WHITE, WHITE, LINEN, FADED, INDIGO, MADDER] }), cloth: FLAX })
        }
        _ => None,
    };
    let manual = job.is_some_and(|t| !matches!(t, DOCTOR | CHEMIST | OFFICE | HALL | TEACHER | HOSPITAL));
    let belt = (!w.woman && manual && outer.is_none()).then(|| [BLACK_LEATHER, DARK_BROWN, BROWN][((means * 3.0) as usize).min(2)]);
    let outdoors = job.is_some_and(|t| matches!(t, MINE | COLLIERY | QUARRY | BUILDER | FARM | HERDS | BOATS | WOODS | CARTER));
    let cold = w.warm < 9.0;
    let scarf = (outdoors && w.warm <= 18.0 && neck < if cold { 0.9 } else { 0.55 }).then(|| one(&[MADDER, MADDER, NAVY, RUST, OCHRE, ECRU]));
    Extras { apron, belt, scarf }
}

// where the things are tied, on the body as modelled (y up, z forward)
#[derive(Clone, Copy, Debug)]
pub struct Stature {
    pub waist: f32,
    pub neck: f32, // the root of the neck
    pub knee: f32,
    pub mid: f32,     // z of the trunk's axis
    pub mid_neck: f32, // z of the neck's
}
impl Stature {
    pub fn of(d: &crate::human::Data, r: &crate::human::Rest) -> Stature {
        let j = |n: &str| r.j[d.bone(n)];
        let (low, mid, neck) = (j("spine05"), j("spine03"), j("neck01"));
        Stature { waist: low.y + 0.03 + (mid.y + 0.02 - low.y) * 0.5, neck: neck.y + 0.012, knee: j("lowerleg01.L").y, mid: mid.z, mid_neck: neck.z }
    }
}
// a point of what is covered: clothes or skin
#[derive(Clone, Copy, Debug)]
pub struct Under {
    pub p: Vec3,
    pub v: u32,     // the point of the body whose bones move it
    pub skin: bool, // held to only where there is no cloth
}
// The arms hang beside what an apron covers
pub fn under_apron(bone: &str) -> bool {
    !["upperarm", "lowerarm", "wrist", "metacarpal", "finger"].iter().any(|a| bone.starts_with(a))
}
// a point of an apron, belt or scarf: where it is at rest, which way it faces, and the two points under it that carry it
#[derive(Clone, Copy, Debug)]
pub struct Sewn {
    pub p: Vec3,
    pub n: Vec3,
    pub colour: [f32; 3],
    pub cloth: usize,
    pub on: [u32; 2],
    pub mix: f32, // how much of the second
}
#[derive(Clone, Debug, Default)]
pub struct SewnMesh {
    pub points: Vec<Sewn>,
    pub idx: Vec<u32>,
}

const APRON_GAP: f32 = 0.015; // off what it covers
const BELT_GAP: f32 = 0.006;

struct Sewing<'a> {
    under: &'a [Under],
    out: SewnMesh,
}
impl Sewing<'_> {
    // the nearest point under `p`, among those of a horizontal band
    fn nearest(&self, band: &[u32], p: Vec3) -> u32 {
        let far = |i: &u32| {
            let u = &self.under[*i as usize];
            u.p.distance_squared(p) * if u.skin { 4.0 } else { 1.0 }
        };
        band.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0)
    }
    fn band(&self, y: f32, half: f32) -> Vec<u32> {
        (0..self.under.len() as u32).filter(|i| (self.under[*i as usize].p.y - y).abs() <= half).collect()
    }
    // A sheet of rows with `cols` points each. Across the middle it hangs between both legs: there it is carried by one of each side
    fn sheet(&mut self, rows: &[Vec<Vec3>], colour: [f32; 3], cloth: usize, mid: f32, closed: bool) {
        let (r, c) = (rows.len(), rows[0].len());
        let first = self.out.points.len() as u32;
        for i in 0..r {
            let band = {
                let y = rows[i].iter().map(|p| p.y).sum::<f32>() / c as f32;
                let mut b = self.band(y, 0.06);
                if b.is_empty() {
                    b = (0..self.under.len() as u32).collect();
                }
                b
            };
            for j in 0..c {
                let p = rows[i][j];
                let (l, rt) = if closed { ((j + c - 1) % c, (j + 1) % c) } else { (j.saturating_sub(1), (j + 1).min(c - 1)) };
                let across = rows[i][rt] - rows[i][l];
                let down = rows[(i + 1).min(r - 1)][j] - rows[i.saturating_sub(1)][j];
                let out = Vec3::new(p.x, 0.0, p.z - mid);
                let mut n = across.cross(down).normalize_or(out.normalize_or(Vec3::Z));
                if n.dot(out) < 0.0 {
                    n = -n;
                }
                const SIDE: f32 = 0.06;
                let (on, mix) = if p.x.abs() < SIDE && !closed {
                    ([-SIDE, SIDE].map(|x| self.nearest(&band, Vec3::new(x * 1.3, p.y, p.z))), 0.5 + 0.5 * p.x / SIDE)
                } else {
                    ([self.nearest(&band, p); 2], 0.0)
                };
                self.out.points.push(Sewn { p, n, colour, cloth, on, mix });
            }
        }
        for i in 0..r - 1 {
            for j in 0..if closed { c } else { c - 1 } {
                let k = (j + 1) % c;
                let [a, b, d, e] = [i * c + j, i * c + k, (i + 1) * c + j, (i + 1) * c + k].map(|x| first + x as u32);
                self.out.idx.extend([a, b, d, b, e, d]);
            }
        }
    }
    // how far forward what is covered comes at a place seen from the front
    fn front(&self, band: &[u32], x: f32, wide: f32, mid: f32) -> Option<f32> {
        band.iter().map(|i| self.under[*i as usize].p).filter(|p| (p.x - x).abs() <= wide && p.z > mid).map(|p| p.z).reduce(f32::max)
    }
    // a ring round the axis (x 0, z mid) at height y, as tight as cloth pulled round what is there within `most` of the axis
    fn ring(&self, y: f32, mid: f32, half: f32, most: f32, gap: f32) -> Vec<Vec3> {
        const N: usize = 20;
        let mut r = [0.0f32; N];
        for i in self.band(y, half) {
            let p = self.under[i as usize].p;
            let (x, z) = (p.x, p.z - mid);
            let far = (x * x + z * z).sqrt();
            if far < most {
                let k = (x.atan2(z) / std::f32::consts::TAU * N as f32).round() as i32;
                let k = k.rem_euclid(N as i32) as usize;
                r[k] = r[k].max(far);
            }
        }
        let any = r.iter().copied().fold(0.05f32, f32::max);
        for _ in 0..3 {
            for k in 0..N {
                let near = (r[(k + 1) % N] + r[(k + N - 1) % N]) * 0.5;
                r[k] = r[k].max(if near > 0.0 { near * 0.96 } else { any * 0.7 });
            }
        }
        (0..N).map(|k| {
            let (s, c) = (k as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
            Vec3::new(s * (r[k] + gap), y, mid + c * (r[k] + gap))
        }).collect()
    }
    // a narrow flat strip on the front, from one place (x, y, half width) to the next
    fn strip(&mut self, way: &[(f32, f32, f32)], colour: [f32; 3], cloth: usize, mid: f32, gap: f32) {
        let mut z = mid + 0.08;
        let rows: Vec<Vec<Vec3>> = way.iter().map(|&(x, y, half)| {
            let band = self.band(y, 0.025);
            z = self.front(&band, x, half + 0.012, mid - 0.02).map_or(z, |f| f + gap);
            vec![Vec3::new(x - half, y, z), Vec3::new(x + half, y, z)]
        }).collect();
        self.sheet(&rows, colour, cloth, mid, false);
    }

    fn apron(&mut self, a: &Apron, s: &Stature) {
        const COLS: usize = 11;
        const STEP: f32 = 0.045;
        let waist_band = self.band(s.waist, 0.03);
        // half the width of the trunk at the waist
        let wide = waist_band.iter().map(|i| self.under[*i as usize].p.x.abs()).filter(|x| *x < 0.3).fold(0.0f32, f32::max).clamp(0.11, 0.24);
        let hem = s.waist - (s.waist - s.knee) * a.length;
        let top = if a.bib { s.waist + (s.neck - s.waist) * 0.62 } else { s.waist };
        // the rows, from the top: the waist is one of them
        let up = ((top - s.waist) / STEP).ceil() as usize;
        let down = ((s.waist - hem) / STEP).ceil().max(1.0) as usize;
        let ys: Vec<f32> = (0..up).map(|i| top - (top - s.waist) * i as f32 / up as f32).chain((0..=down).map(|i| s.waist + (hem - s.waist) * i as f32 / down as f32)).collect();
        let mut rows: Vec<Vec<Vec3>> = vec![];
        for (i, &y) in ys.iter().enumerate() {
            let half = if y > s.waist { wide * (0.9 - 0.3 * ((y - s.waist) / (top - s.waist).max(0.01))) } else { wide * (0.9 + 0.15 * (s.waist - y) / (s.waist - hem)) };
            let x = |j: usize| (j as f32 / (COLS - 1) as f32 * 2.0 - 1.0) * half;
            let band = self.band(y, STEP * 0.6);
            let found: Vec<Option<f32>> = (0..COLS).map(|j| self.front(&band, x(j), half / (COLS - 1) as f32 * 1.3, s.mid)).collect();
            let mut z: Vec<f32> = (0..COLS).map(|j| {
                let near = (0..COLS).filter_map(|k| found[k].map(|z| (k.abs_diff(j), z))).min_by_key(|q| q.0);
                near.map_or_else(|| rows.last().map_or(s.mid + 0.1, |r| r[j].z - APRON_GAP), |q| q.1)
            }).collect();
            // stretched across: no hollow between the legs or the breasts
            let was = z.clone();
            for j in 1..COLS - 1 {
                for l in 0..j {
                    for r in j + 1..COLS {
                        let t = (j - l) as f32 / (r - l) as f32;
                        z[j] = z[j].max(was[l] + (was[r] - was[l]) * t);
                    }
                }
            }
            rows.push((0..COLS).map(|j| {
                let mut at = z[j] + APRON_GAP;
                // below the waist it hangs: it does not go back in under the belly faster than cloth falls
                if i > 0 && y < s.waist {
                    at = at.max(rows[i - 1][j].z - (ys[i - 1] - y) * 0.2);
                }
                Vec3::new(x(j), y, at)
            }).collect());
        }
        self.sheet(&rows, a.colour, a.cloth, s.mid, false);
        // the strings round the waist
        let tie = [0.014f32, -0.014].map(|d| self.ring(s.waist + d, s.mid, 0.02, 0.3, APRON_GAP * 0.8));
        self.sheet(&tie, a.colour, a.cloth, s.mid, true);
        if a.bib {
            let from = rows[0][COLS - 1].x - 0.016;
            for side in [-1.0f32, 1.0] {
                let way: Vec<(f32, f32, f32)> = (0..6).map(|i| {
                    let t = i as f32 / 5.0;
                    (side * (from + (0.05 - from) * t), top - 0.01 + (s.neck + 0.005 - top) * t, 0.014)
                }).collect();
                self.strip(&way, a.colour, a.cloth, s.mid, APRON_GAP);
            }
        }
    }
}

// The one builder of these: for the body drawn in full (cloth.rs, over the cloth as it was cut), the meshes and so the pictures
// (npc_lod.rs, over the clothed body) and the stand-ins (look.rs)
pub fn sew_extras(e: &Extras, s: &Stature, under: &[Under]) -> SewnMesh {
    let mut m = Sewing { under, out: SewnMesh::default() };
    if under.is_empty() {
        return m.out;
    }
    if let Some(c) = e.belt {
        let belt = [0.024f32, -0.024].map(|d| m.ring(s.waist + d, s.mid, 0.02, 0.3, BELT_GAP));
        m.sheet(&belt, c, LEATHER, s.mid, true);
        // the buckle
        let z = belt[0][0].z.max(belt[1][0].z) + 0.004;
        let buckle = [0.020f32, -0.020].map(|d| vec![Vec3::new(-0.026, s.waist + d, z), Vec3::new(0.026, s.waist + d, z)]);
        m.sheet(&buckle, [0.30, 0.27, 0.20], LEATHER, s.mid, false);
    }
    if let Some(a) = &e.apron {
        m.apron(a, s);
    }
    if let Some(c) = e.scarf {
        let roll = [(0.050f32, -0.004f32), (0.028, 0.014), (-0.004, 0.012)].map(|(d, out)| m.ring(s.neck + d, s.mid_neck, 0.015, 0.11, 0.008 + out));
        m.sheet(&roll, c, FLAX, s.mid_neck, true);
        // its ends on the chest
        for side in [-1.0f32, 1.0] {
            let way: Vec<(f32, f32, f32)> = (0..4).map(|i| {
                let t = i as f32 / 3.0;
                (side * (0.008 + 0.040 * t), s.neck + 0.005 - 0.17 * t, 0.028 - 0.020 * t)
            }).collect();
            m.strip(&way, c, FLAX, s.mid, APRON_GAP + 0.008);
        }
    }
    m.out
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
    // a body of tubes: two legs, a trunk and a neck, the feet at 0
    fn tubes() -> Vec<Under> {
        let mut v = vec![];
        let mut tube = |x: f32, y0: f32, y1: f32, rx: f32, rz: f32| {
            let n = ((y1 - y0) / 0.01) as usize;
            for i in 0..=n {
                for k in 0..48 {
                    let (s, c) = (k as f32 / 48.0 * std::f32::consts::TAU).sin_cos();
                    v.push(Under { p: Vec3::new(x + rx * s, y0 + (y1 - y0) * i as f32 / n as f32, rz * c), v: 0, skin: false });
                }
            }
        };
        tube(-0.10, 0.05, 0.92, 0.07, 0.07);
        tube(0.10, 0.05, 0.92, 0.07, 0.07);
        tube(0.0, 0.92, 1.45, 0.17, 0.12);
        tube(0.0, 1.45, 1.55, 0.055, 0.055);
        v
    }
    const STATURE: Stature = Stature { waist: 1.02, neck: 1.46, knee: 0.50, mid: 0.0, mid_neck: 0.0 };
    #[test]
    fn an_apron_hangs_in_front_of_the_body_from_chest_to_knee() {
        let under = tubes();
        let white = Apron { bib: true, length: 1.05, colour: [0.8; 3], cloth: COTTON };
        let m = sew_extras(&Extras { apron: Some(white), ..Default::default() }, &STATURE, &under);
        let ys = m.points.iter().map(|q| q.p.y);
        assert!(ys.clone().fold(f32::MAX, f32::min) < STATURE.knee && ys.fold(f32::MIN, f32::max) > 1.40);
        // nowhere inside the body: no point of the sheet, nor the middle of a face of it
        let inside = |p: Vec3| {
            let ell = |x: f32, rx: f32, rz: f32| ((p.x - x) / rx).powi(2) + (p.z / rz).powi(2) < 1.0;
            if p.y > 1.45 { ell(0.0, 0.055, 0.055) } else if p.y > 0.92 { ell(0.0, 0.17, 0.12) } else { ell(-0.10, 0.07, 0.07) || ell(0.10, 0.07, 0.07) }
        };
        for t in m.idx.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.points[i as usize].p);
            assert!(!inside(a) && !inside((a + b + c) / 3.0), "{a:?} {b:?} {c:?}");
        }
        // broad enough to be seen from above, and before the front of the thighs
        let low: Vec<&Sewn> = m.points.iter().filter(|q| (q.p.y - 0.75).abs() < 0.03).collect();
        assert!(low.iter().any(|q| q.p.x < -0.13) && low.iter().any(|q| q.p.x > 0.13));
        assert!(low.iter().any(|q| q.p.x.abs() < 0.02 && q.p.z > 0.075 && q.n.z > 0.7));
        assert!(m.points.iter().all(|q| q.n.is_finite() && (q.on[0] as usize) < under.len() && (0.0..=1.0).contains(&q.mix)));
        assert!(m.idx.len() / 3 < 1200, "{} triangles", m.idx.len() / 3);
    }
    #[test]
    fn a_belt_and_a_scarf_go_all_round() {
        let e = Extras { belt: Some(BROWN), scarf: Some([0.3, 0.02, 0.02]), ..Default::default() };
        let m = sew_extras(&e, &STATURE, &tubes());
        let belt: Vec<&Sewn> = m.points.iter().filter(|q| q.colour == BROWN).collect();
        for q in &belt {
            let r = (q.p.x / 0.17).powi(2) + (q.p.z / 0.12).powi(2);
            assert!(r > 1.0 && r < 1.35, "{:?}", q.p);
        }
        assert!(belt.iter().any(|q| q.p.z < -0.11) && belt.iter().any(|q| q.p.z > 0.11));
        assert!(m.points.iter().any(|q| q.p.y > 1.46 && q.p.z < -0.05));
    }
    #[test]
    fn aprons_belts_and_scarves_go_with_the_work() {
        let mut seed = 11;
        let (mut home, mut at_home) = (0, 0);
        everybody(|w, l| {
            seed += 1;
            let e = extras(w, &l, &mut dice(seed));
            let job = w.trade.filter(|_| w.age < 70.0);
            match job {
                Some(BAKER | SMITH | JOINER) => assert!(e.apron.is_some_and(|a| a.bib), "{w:?}"),
                Some(DOCTOR | OFFICE | MINE) => assert!(e.apron.is_none(), "{w:?}"),
                _ => {}
            }
            assert!(job != Some(SMITH) || e.apron.is_some_and(|a| a.cloth == LEATHER));
            if e.belt.is_some() {
                assert!(!w.woman && job.is_some() && l[2].is_none(), "{w:?}");
            }
            assert!(e.scarf.is_none() || (w.warm <= 18.0 && job.is_some()), "{w:?}");
            if job.is_none() && !w.woman {
                assert!(!e.any(), "{w:?}");
            }
            if job.is_none() && w.woman && l[2].is_none() {
                at_home += 1;
                home += e.apron.is_some() as u32;
            }
        });
        assert!(home * 2 > at_home && home < at_home, "{home} of {at_home}");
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
    #[test]
    fn off_work_nothing_of_the_trade_is_worn_and_sunday_is_best() {
        let w = Wearer { woman: false, age: 40.0, trade: Some(SMITH), wealth: 0.25, warm: 14.0 };
        for s in 0..60 {
            let off = w.at(Occasion::Own);
            let worn = outfit(&off, &mut dice(s));
            assert!(extras(&off, &worn, &mut dice(s)).apron.is_none(), "a smith's apron after work");
            assert!(worn.iter().flatten().all(|g| g.k[7] != LEATHER as f32 / 5.0), "leather off work");
        }
        assert_eq!((w.at(Occasion::Work).trade, w.at(Occasion::Own).trade), (Some(SMITH), None));
        let best = w.at(Occasion::Best);
        assert!(best.trade.is_none() && best.wealth > w.wealth + 0.25);
    }
    #[test]
    fn a_chilly_hour_puts_something_on_and_changes_nothing_else() {
        assert!(chill(6.0) > 0.0 && chill(21.0) > 0.0 && chill(13.0) == 0.0);
        let mut seed = 5;
        everybody(|w, l| {
            seed += 1;
            let mut worn = l;
            wrap(w, &mut worn, &mut dice(seed));
            let key = |g: Option<Garment>| g.map(|g| (g.wear, g.colour().to_array().map(f32::to_bits)));
            assert_eq!([key(worn[0]), key(worn[1])], [key(l[0]), key(l[1])]);
            assert!(worn[2].is_some_and(|g| g.wear != WAISTCOAT), "{w:?}");
        });
    }
    #[test]
    fn beards_go_with_age_and_work() {
        let count = |woman, age, trade| (0..2000).filter(|s| beard(&Wearer { woman, age, trade, wealth: 0.4, warm: 14.0 }, &mut dice(*s)).is_some()).count();
        assert_eq!(count(true, 50.0, None), 0);
        assert_eq!(count(false, 18.0, None), 0);
        let (young, old) = (count(false, 23.0, None), count(false, 68.0, None));
        assert!(young > 0 && young < 400 && old > 800 && old < 1400, "{young} {old}");
        assert!(count(false, 40.0, Some(BOATS)) > count(false, 40.0, Some(BAKER)) + 300);
    }
    #[test]
    fn a_beard_sits_on_the_face() {
        // an egg of a head with a nose, on a neck
        let joint = Vec3::new(0.0, 1.55, 0.0);
        let mid = joint + Vec3::new(0.0, 0.055, 0.015);
        let r = Vec3::new(0.078, 0.115, 0.095);
        let mut pts: Vec<Vec3> = (0..=80).flat_map(|j| (0..80).map(move |i| {
            let (s, c) = (i as f32 / 80.0 * std::f32::consts::TAU).sin_cos();
            let (sl, cl) = ((j as f32 / 80.0 - 0.5) * std::f32::consts::PI).sin_cos();
            mid + r * Vec3::new(s * cl, sl, c * cl)
        })).collect();
        pts.push(mid + Vec3::new(0.0, -0.02, r.z + 0.015));
        let head = HeadSize::of(&pts, joint);
        let face = Face::of(&pts, joint, &head);
        assert!((face.nose - 0.035).abs() < 0.005 && face.chin < face.nose - 0.04 && face.chin > face.nose - 0.11, "{face:?}");
        let outside = |p: Vec3| ((p + joint - mid) / r).length() > 0.99;
        for kind in [Beard::Moustache, Beard::Short, Beard::Full] {
            let mut m = None;
            add_beard(&mut m, kind, [0.1; 3], head, face, &pts, joint);
            let m = m.unwrap();
            assert!(m.idx.len() / 3 <= 60, "{kind:?}: {} triangles", m.idx.len() / 3);
            for (p, n, _) in &m.points {
                assert!(p.is_finite() && n.is_normalized() && p.y < face.nose + 0.01 && p.y > face.chin - 0.07, "{kind:?} {p:?}");
                assert!(outside(*p) || p.y < face.chin, "{kind:?}: inside the head at {p:?}");
            }
            let low = m.points.iter().fold(0.0f32, |a, p| a.min(p.0.y - face.chin));
            assert_eq!(low < -0.03, kind == Beard::Full, "{kind:?} {low}");
            // no hair of the head is moved for it
            assert_eq!(m.tuck(mid - joint + Vec3::Y * 0.13), mid - joint + Vec3::Y * 0.13);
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
