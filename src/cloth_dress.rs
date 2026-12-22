// Who wears what. A townsperson's clothes follow from their trade, how well off their household is, their age, and how warm the day is, in
// the dyes of the time (about 1930, northern Europe): nobody gets a colour from the whole wheel. The same dice give the same clothes.
use super::cloth::Garment;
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
