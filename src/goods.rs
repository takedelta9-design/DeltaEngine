// What can be carried, and the rules for it: how heavy and how big things are, how many hands that takes, which hand, what goes into which bag,
// how a load slows somebody down. Only rules: act.rs moves hands and things, stage.rs keeps the things, ui_bag.rs shows them. Every number that
// somebody might want to change for the game is in here. docs/HANDS_AND_BAGS.md says what it is meant to become.
use super::stage::{Item, Shape};
use crate::hunger::Level;
use glam::{Quat, Vec3};

// what somebody is like (made in the character creator, kept with the person)
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Traits {
    pub strength: f32, // 1 to 10; 5 is an ordinary grown-up
    pub left: bool,    // left-handed
}
impl Default for Traits {
    fn default() -> Traits {
        Traits { strength: 5.0, left: false }
    }
}
pub const HAND: [&str; 2] = ["left hand", "right hand"];
impl Traits {
    // hands are 0 left, 1 right everywhere
    pub fn strong(&self) -> usize {
        !self.left as usize
    }
    // what this hand alone can carry, kg. The other hand is worse at everything: it lifts less, reaches slower and (later) aims worse
    pub fn one(&self, hand: usize) -> f32 {
        (4.5 + 0.9 * self.strength) * if hand == self.strong() { 1.0 } else { 0.75 }
    }
    pub fn both(&self) -> f32 {
        22.0 + 4.8 * self.strength
    }
    pub fn skill(&self, hand: usize) -> f32 {
        if hand == self.strong() { 1.0 } else { 0.8 }
    }
    // how hard they can pull at something on the ground, newtons
    pub fn pull(&self, hands: usize) -> f32 {
        (140.0 + 46.0 * self.strength) * if hands > 1 { 1.0 } else { 0.6 }
    }
    // what they carry all day without noticing, kg
    pub fn easy(&self) -> f32 {
        7.0 + 1.6 * self.strength
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Heft {
    Light,  // one hand
    Medium, // one hand
    Large,  // two hands
    Huge,   // two hands, and the strength for it
    Rooted, // nobody lifts it. It may be dragged, if it can be moved at all
}
impl Heft {
    pub fn name(&self) -> &'static str {
        match self {
            Heft::Light => "light",
            Heft::Medium => "medium",
            Heft::Large => "large",
            Heft::Huge => "very large",
            Heft::Rooted => "too heavy to lift",
        }
    }
}
// what a container is like
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bag {
    pub litres: f32,
    pub long: f32,  // the longest thing that goes in, m
    pub back: bool, // can be worn on the back
    pub slow: f32,  // seconds it takes to get at what is in it while it hangs on the back
}
// what it looks like: simple shapes until there are models
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    Plain,
    Axe,
    Bar,
    Torch,
    Toolbox,
    Motor,
    Sling,
    Pack,
    Duffle,
    Thing(u32),  // one of the models of things.rs
    Forest(u32), // a scanned thing from the forest, kept in this place of the props' table (props.rs)
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Kind {
    pub name: &'static str,
    pub kg: f32,
    pub litres: f32,
    pub handle: bool, // has a handle: one hand takes it, whatever its size, and it hangs from it
    pub bag: Option<Bag>,
    pub look: Look,
    pub grip: Option<(Vec3, Vec3, f32)>, // where a hand closes round it: the place, the way that part runs, how thick it is there (radius)
}
impl Kind {
    // one of the bags with a body of its own (bags.rs)
    pub fn sack(&self) -> Option<super::bags::Kind> {
        super::bags::Kind::of(self.look)
    }
    pub const fn plain(name: &'static str, kg: f32, litres: f32) -> Kind {
        Kind { name, kg, litres, handle: false, bag: None, look: Look::Plain, grip: None }
    }
}
// where a thing is. Things are never taken out of the list they are in, only moved from one of these to another
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    Loose,     // lies about
    Hand,      // in one hand or in both (act.rs knows which)
    In(usize), // in this bag
    Back,      // worn on the back
    Stands,    // a piece of furniture that holds things: nobody takes it away
    Gone,      // it is no more: its place in the list is free
    Theirs,    // the other player has it in their hands or on their back (Stage::lend)
}

pub const WATER: f32 = 1000.0;
pub fn heft(kg: f32, size: Vec3, handle: bool) -> Heft {
    let mut s = [size.x, size.y, size.z].map(|v| v * 2.0);
    s.sort_by(f32::total_cmp);
    let slim = handle || s[0] <= 0.17; // a hand gets round it
    if slim && kg <= 1.5 && s[2] <= 0.6 {
        Heft::Light
    } else if slim && kg <= 9.0 && s[2] <= 2.0 {
        Heft::Medium
    } else if kg <= 25.0 && s[2] <= 2.4 {
        Heft::Large
    } else if kg <= 70.0 && s[2] <= 3.4 {
        Heft::Huge
    } else {
        Heft::Rooted
    }
}

// how somebody takes a thing
#[derive(Clone, PartialEq, Debug)]
pub enum Way {
    One(usize),
    Both,
    Drag(Vec<usize>), // too heavy to lift: these hands pull it along the ground
}
pub const ROUGH: f32 = 0.55; // how hard the forest floor holds on to what is dragged over it
pub fn drags(t: &Traits, kg: f32, hands: usize) -> bool {
    kg * 9.81 * ROUGH < t.pull(hands) * 0.97
}
// what this hand alone can carry of it: a bag has straps made for that, a hand bears twice as much there
pub fn bears(t: &Traits, i: &Item, hand: usize) -> f32 {
    t.one(hand) * if i.kind.sack().is_some() { 2.0 } else { 1.0 }
}
// kg: with everything in it. Or why not
pub fn way(t: &Traits, i: &Item, kg: f32, free: [bool; 2]) -> Result<Way, String> {
    let h = heft(kg, i.shape.size(), i.kind.handle);
    let open: Vec<usize> = (0..2).filter(|k| free[*k]).collect();
    if open.is_empty() {
        return Err("both hands are full".into());
    }
    let drag = |why: String| if drags(t, kg, open.len()) { Ok(Way::Drag(open.clone())) } else { Err(why) };
    if i.kind.sack().is_some() {
        // a bag goes into the weaker hand, so that the better one stays free; never into both
        let first = 1 - t.strong();
        return match [first, 1 - first].into_iter().find(|k| free[*k] && kg <= bears(t, i, *k)) {
            Some(k) => Ok(Way::One(k)),
            None => drag(format!("too heavy for the {} alone", HAND[open[0]])),
        };
    }
    match h {
        Heft::Light | Heft::Medium => {
            let first = t.strong();
            if let Some(k) = [first, 1 - first].into_iter().find(|k| free[*k] && kg <= t.one(*k)) {
                return Ok(Way::One(k));
            }
            if open.len() == 2 {
                return Ok(Way::Both);
            }
            Err(format!("too heavy for the {} alone", HAND[open[0]]))
        }
        Heft::Large if open.len() == 2 => Ok(Way::Both),
        Heft::Large => Err("needs both hands".into()),
        Heft::Huge if open.len() == 2 && kg <= t.both() => Ok(Way::Both),
        Heft::Huge if kg <= t.both() => Err("needs both hands".into()),
        _ => drag(if h == Heft::Huge { format!("{kg:.0} kg: not strong enough to lift or move it") } else { format!("{kg:.0} kg: it does not move") }),
    }
}

// ---------------------------------------------------------------- bags
pub fn inside(items: &[Item], bag: usize) -> impl Iterator<Item = usize> + '_ {
    items.iter().enumerate().filter(move |(_, i)| i.place == Place::In(bag)).map(|(k, _)| k)
}
pub fn weight(items: &[Item], i: usize) -> f32 {
    items[i].kind.kg + if items[i].kind.bag.is_some() { inside(items, i).map(|k| weight(items, k)).sum() } else { 0.0 }
}
pub fn filled(items: &[Item], bag: usize) -> f32 {
    inside(items, bag).map(|k| items[k].kind.litres).sum()
}
// does it go in there? Or why not
pub fn fits(items: &[Item], i: usize, bag: usize) -> Result<(), String> {
    let Some(b) = items[bag].kind.bag else { return Err(format!("{} holds nothing", items[bag].kind.name)) };
    if i == bag {
        return Err("a bag does not go into itself".into());
    }
    // (an empty one can lie in another bag: it is not open there. Asked for one after the other, something could still be sent into it)
    if matches!(items[bag].place, Place::In(_)) {
        return Err(format!("take the {} out first", items[bag].kind.name.to_lowercase()));
    }
    if items[i].kind.bag.is_some() && inside(items, i).next().is_some() {
        return Err("empty it first".into());
    }
    if items[i].shape.size().max_element() * 2.0 > b.long {
        return Err(format!("too long for the {}", items[bag].kind.name));
    }
    let has = if items[i].place == Place::In(bag) { items[i].kind.litres } else { 0.0 };
    if filled(items, bag) - has + items[i].kind.litres > b.litres + 0.01 {
        return Err(format!("no room left in the {}", items[bag].kind.name));
    }
    Ok(())
}
// seconds to put something into a bag or take it out: big things take longer, one on the back has to come off first
pub fn chore(t: &Traits, i: &Item, bag: &Item, hand: usize) -> f32 {
    let b = bag.kind.bag.map_or(0.0, |b| if bag.place == Place::Back { b.slow } else { 0.0 });
    (0.45 + 0.06 * i.kind.litres.min(20.0) + b) / t.skill(hand)
}

// ---------------------------------------------------------------- food
// how much there is to eat in it; 0: that is no food
pub fn kcal(k: &Kind) -> f32 {
    match k.look {
        Look::Thing(n) => crate::things::all().get(n as usize).filter(|m| m.kind == "food").map_or(0.0, |m| m.kcal),
        // (without the files of the models)
        _ if k.name == "Tin of beans" => 400.0,
        _ => 0.0,
    }
}

// ---------------------------------------------------------------- what a load does
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Load {
    pub kg: f32,   // all of it
    pub felt: f32, // on the back it is easier to bear than in the hands
    pub easy: f32,
    pub gait: usize, // the fastest they can go: 0 walk, 1 jog, 2 run
    pub pace: f32,   // and how much of that
}
// (hunger: who starves bears less)
pub fn load(t: &Traits, items: &[Item], two: bool, hunger: Level) -> Load {
    let (mut kg, mut felt) = (0.0, 0.0);
    for (k, i) in items.iter().enumerate() {
        let part = match i.place { Place::Hand => 1.0, Place::Back => 0.7, _ => continue };
        let w = weight(items, k);
        kg += w;
        felt += w * part;
    }
    let easy = t.easy() * hunger.bears();
    let r = felt / easy;
    let gait = if r > 2.2 { 0 } else if r > 1.4 || two { 1 } else { 2 }.min(hunger.gait());
    Load { kg, felt, easy, gait, pace: 1.0 - 0.20 * (r - 1.0).clamp(0.0, 2.0) }
}

// ---------------------------------------------------------------- what there is besides the forest itself
pub fn ware(name: &str) -> Option<(Kind, Shape, [f32; 3])> {
    // What has a model comes with its size and its grip; without the files it is as below. (There is a piece of furniture called crate, too: it
    // weighs nothing, for nobody lifts it. What can be carried comes first)
    super::stores::ware(name).filter(|w| w.0.kg > 0.0).or_else(|| plain_ware(name)).or_else(|| super::stores::ware(name))
}
fn plain_ware(name: &str) -> Option<(Kind, Shape, [f32; 3])> {
    let k = Kind::plain;
    let flat = Some((Vec3::ZERO, Vec3::X, 0.014));
    Some(match name {
        "Tin of beans" => (k("Tin of beans", 0.45, 0.5), Shape::Can(0.037, 0.054), [0.42, 0.12, 0.07]),
        "Water bottle" => (k("Water bottle", 0.8, 0.9), Shape::Can(0.036, 0.11), [0.16, 0.30, 0.42]),
        "Torch" => (Kind { look: Look::Torch, grip: Some((Vec3::new(-0.02, 0.0, 0.0), Vec3::X, 0.017)), ..k("Torch", 0.35, 0.3) }, Shape::Stick(Vec3::new(0.095, 0.02, 0.02)), [0.07, 0.07, 0.08]),
        "Hand axe" => (Kind { look: Look::Axe, grip: Some((Vec3::new(-0.10, 0.0, 0.0), Vec3::X, 0.016)), ..k("Hand axe", 1.3, 1.6) }, Shape::Stick(Vec3::new(0.20, 0.02, 0.055)), [0.40, 0.26, 0.13]),
        "Crowbar" => (Kind { look: Look::Bar, grip: flat, ..k("Crowbar", 2.4, 1.2) }, Shape::Stick(Vec3::new(0.33, 0.014, 0.025)), [0.16, 0.05, 0.04]),
        "Toolbox" => (Kind { look: Look::Toolbox, handle: true, grip: Some((Vec3::new(0.0, 0.125, 0.0), Vec3::X, 0.014)), ..k("Toolbox", 7.0, 18.0) }, Shape::Crate(Vec3::new(0.22, 0.10, 0.105)), [0.36, 0.07, 0.05]),
        "Crate" => (k("Crate", 14.0, 60.0), Shape::Crate(Vec3::new(0.24, 0.15, 0.17)), [0.36, 0.24, 0.12]),
        "Generator" => (Kind { look: Look::Motor, ..k("Generator", 42.0, 90.0) }, Shape::Crate(Vec3::new(0.28, 0.20, 0.20)), [0.40, 0.30, 0.05]),
        // the bags have a body of their own (bags.rs): x along their width, z to their front; taken by what is at their rim
        "Sling" => (Kind { look: Look::Sling, handle: true, bag: Some(Bag { litres: 14.0, long: 0.50, back: true, slow: 0.5 }), grip: Some((Vec3::new(0.0, 0.215, 0.0), Vec3::X, 0.012)), ..k("Sling", 0.5, 2.0) }, Shape::Crate(Vec3::new(0.145, 0.1925, 0.145)), [0.34, 0.28, 0.19]),
        "Backpack" => (Kind { look: Look::Pack, handle: true, bag: Some(Bag { litres: 35.0, long: 0.65, back: true, slow: 1.4 }), grip: Some((Vec3::new(0.0, 0.265, -0.03), Vec3::X, 0.012)), ..k("Backpack", 1.3, 9.0) }, Shape::Crate(Vec3::new(0.15, 0.235, 0.115)), [0.10, 0.15, 0.10]),
        "Duffle" => (Kind { look: Look::Duffle, handle: true, bag: Some(Bag { litres: 50.0, long: 0.95, back: true, slow: 2.2 }), grip: Some((Vec3::new(0.0, 0.175, 0.0), Vec3::X, 0.013)), ..k("Duffle", 1.1, 8.0) }, Shape::Crate(Vec3::new(0.29, 0.135, 0.14)), [0.08, 0.10, 0.15]),
        _ => return None,
    })
}
// what lies at the place where they begin: something of every heft, so that all of it can be tried
pub const START: [(&str, f32, f32); 13] = [
    ("Backpack", -0.55, 1.5), ("Duffle", 0.35, 1.9), ("Sling", -1.35, 1.8), ("Tin of beans", -0.1, 1.35), ("Tin of beans", 0.05, 1.45), ("Water bottle", 0.8, 1.4), ("Torch", -0.2, 2.0),
    ("Hand axe", 1.1, 1.9), ("Crowbar", -0.8, 2.4), ("Toolbox", 1.5, 2.6), ("Crate", 0.4, 3.1), ("Generator", -1.6, 3.2), ("Crate", 2.4, 3.6),
];

// a thing from the forest (props.rs): what it is called and what it weighs. wood: how much of it there is, cubic metres
pub fn forest(kind: u32, half: Vec3, wood: f32) -> (&'static str, f32) {
    match kind {
        1 => (if half.max_element() < 0.46 { "Stick" } else { "Branch" }, (wood * 650.0).max(0.1)),
        2 => ("Log", wood * 600.0),
        _ => {
            let kg = half.x * half.y * half.z * 8.0 * 0.45 * 2.6 * WATER;
            (if kg < 2.0 { "Stone" } else { "Rock" }, kg)
        }
    }
}

// ---------------------------------------------------------------- things seen from a hand
pub fn mirror(p: Vec3, q: Quat) -> (Vec3, Quat) {
    (Vec3::new(-p.x, p.y, p.z), Quat::from_xyzw(q.x, -q.y, -q.z, q.w))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn thing(n: &str) -> Item {
        let (kind, shape, tint) = ware(n).unwrap();
        Item::new(kind, shape, Vec3::ZERO, tint)
    }
    // the rules of putting away, on the simple shapes: they hold without any files
    #[test]
    fn goods_putting_away() {
        let simple = |n: &str| { let (kind, shape, tint) = plain_ware(n).unwrap(); Item::new(kind, shape, Vec3::ZERO, tint) };
        let mut l = vec![simple("Backpack"), simple("Crowbar")];
        // nothing goes into itself, nor into what is no container
        assert!(fits(&l, 0, 0).is_err() && fits(&l, 0, 1).is_err() && fits(&l, 1, 1).is_err());
        // a bag takes what there is room for, and no more
        let mut tins = 0;
        loop {
            l.push(simple("Tin of beans"));
            if fits(&l, l.len() - 1, 0).is_err() {
                break;
            }
            l.last_mut().unwrap().place = Place::In(0);
            tins += 1;
        }
        assert_eq!(tins, 70); // 35 litres, half a litre each
        // what is in a full one may be put there again: it does not count twice
        assert!(fits(&l, 2, 0).is_ok());
        // the bag weighs what is in it, and with something in it goes into no other bag
        assert!((weight(&l, 0) - (1.3 + 70.0 * 0.45)).abs() < 1e-3);
        l.push(simple("Duffle"));
        assert_eq!(fits(&l, 0, l.len() - 1), Err("empty it first".to_string()));
        // taken out, a thing weighs on the bag no more
        l[2].place = Place::Loose;
        assert!((weight(&l, 0) - (1.3 + 69.0 * 0.45)).abs() < 1e-3 && inside(&l, 0).count() == 69);
    }
    #[test]
    fn goods_rules() {
        let (mid, weak, strong) = (Traits::default(), Traits { strength: 1.0, left: true }, Traits { strength: 10.0, left: false });
        let free = [true, true];
        let w = |t: &Traits, n: &str, f: [bool; 2]| { let i = thing(n); way(t, &i, i.kind.kg, f) };
        // the better hand first, bags into the other one
        assert_eq!(w(&mid, "Torch", free), Ok(Way::One(1)));
        assert_eq!(w(&weak, "Torch", free), Ok(Way::One(0)));
        assert_eq!(w(&mid, "Duffle", free), Ok(Way::One(0)));
        assert_eq!(w(&mid, "Torch", [true, false]), Ok(Way::One(0)));
        // a toolbox is too much for one weak hand
        assert_eq!(w(&mid, "Toolbox", free), Ok(Way::One(1)));
        assert_eq!(w(&weak, "Toolbox", free), Ok(Way::Both));
        assert!(w(&weak, "Toolbox", [false, true]).is_err());
        // large: two hands; very large: two strong ones, else it is dragged
        assert_eq!(w(&weak, "Crate", free), Ok(Way::Both));
        assert!(w(&mid, "Crate", [true, false]).is_err());
        assert_eq!(w(&mid, "Generator", free), Ok(Way::Both));
        assert_eq!(w(&Traits { strength: 3.0, left: false }, "Generator", free), Ok(Way::Drag(vec![0, 1])));
        assert!(w(&weak, "Generator", free).is_err());
        assert_eq!(w(&strong, "Generator", free), Ok(Way::Both));
        for n in START {
            let i = thing(n.0);
            println!("{:<14} {:>5.1} kg  {}", n.0, i.kind.kg, heft(i.kind.kg, i.shape.size(), i.kind.handle).name());
        }
    }
    #[test]
    fn goods_food() {
        assert!(kcal(&plain_ware("Tin of beans").unwrap().0) > 0.0);
        for n in ["Torch", "Backpack", "Crate", "Hand axe"] {
            assert_eq!(kcal(&thing(n).kind), 0.0, "{n}");
        }
    }
    #[test]
    fn goods_hunger() {
        let t = Traits::default();
        let mut l = vec![thing("Crate")];
        (l[0].place, l[0].kind.kg) = (Place::Hand, 18.0);
        let [a, b, c] = [Level::Fed, Level::Hungry, Level::Starving].map(|h| load(&t, &l, true, h));
        // who starves runs no more, and the same things weigh on them harder
        assert!(a == b && c.kg == a.kg && c.easy < a.easy && c.pace < a.pace, "{a:?} {c:?}");
        assert!(load(&t, &[], false, Level::Hungry).gait == 2 && load(&t, &[], false, Level::Starving).gait == 1);
    }
    #[test]
    fn goods_bags() {
        needs!(Library);
        let t = Traits::default();
        let mut l: Vec<Item> = ["Backpack", "Duffle", "Crate", "Tin of beans", "Shovel", "Toolbox"].into_iter().map(thing).collect();
        assert!(fits(&l, 3, 0).is_ok() && fits(&l, 0, 0).is_err());
        assert!(fits(&l, 2, 1).is_err(), "a crate is too big for a duffle");
        assert!(fits(&l, 4, 0).is_err(), "a shovel is too long for the backpack");
        l[4] = thing("Crowbar");
        assert!(fits(&l, 4, 1).is_ok(), "a crowbar goes into the duffle");
        l[3].place = Place::In(1);
        assert!(fits(&l, 1, 0).is_err(), "a bag with things in it goes into no bag");
        assert!((weight(&l, 1) - 1.55).abs() < 1e-3);
        l[1].place = Place::Hand;
        l[0].place = Place::Back;
        let a = load(&t, &l, false, Level::Fed);
        assert!((a.kg - 2.85).abs() < 1e-3 && a.gait == 2 && a.pace == 1.0);
        l[5].place = Place::In(0);
        l[2].place = Place::Hand;
        l[2].kind.kg = 14.0; // (a full one)
        let b = load(&t, &l, true, Level::Fed);
        assert!(b.gait == 1 && b.pace < 1.0 && b.pace > 0.6, "{b:?}");
        assert!(chore(&t, &l[3], &l[0], 1) > chore(&t, &l[3], &l[1], 1), "the bag on the back is the slow one");
        assert!(chore(&t, &l[3], &l[1], 0) > chore(&t, &l[3], &l[1], 1), "the weaker hand is the slow one");
    }
    #[test]
    fn goods_packed_bag() {
        let mut l: Vec<Item> = ["Backpack", "Sling", "Tin of beans"].into_iter().map(thing).collect();
        assert!(fits(&l, 2, 1).is_ok());
        l[1].place = Place::In(0);
        assert_eq!(fits(&l, 2, 1), Err("take the sling out first".to_string()));
    }
}
