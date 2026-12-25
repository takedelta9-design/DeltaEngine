// What people keep at home and at work: in the cupboards and chests, and on what stands about. A house is filled from its own number when the
// player comes near it, always with the same things. Its containers are things of the stage as well, only that nobody takes them away
// (Place::Stands); the inventory shows what is in those within reach. A house in which nothing was touched is forgotten again when they are far off,
// one where something was goes into the saved game with all that is in it.
use super::goods::{Bag, Kind, Look, Place};
use super::stage::{Item, Shape, Stage};
use crate::facades::Wares;
use crate::houses::Use;
use crate::things::{self, Model};
use crate::{houses, inside, towns, world};
use glam::{DVec2, Quat, Vec2, Vec3};
use worldsim::people::trades::{BAKER, BOATS, BREWER, BUILDER, CHEMIST, DOCTOR, ENGINES, GARAGE, HOSPITAL, INN, JOINER, SHOP, SMITH, WEAVER};

const NEAR: f32 = 13.0; // from its walls: closer than this it is filled
const FAR: f32 = 48.0;
pub const REACH: f32 = 1.35; // from the front of a container

// which room a thing is in
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Home {
    pub house: u32,
    pub storey: u8,
    pub room: u8,
}
struct Stock {
    house: u32,
    list: Vec<(usize, Place)>, // what was put there, and where
}
#[derive(Default)]
pub struct Stores {
    houses: Vec<Stock>,
    pub(super) free: Vec<usize>,   // places in the list of things that are free again
    pub kept: Vec<(u32, u16)>, // the houses the saved game knows, by their seeds: they are never filled again. And of which year their things are
    wait: f32,
    count: usize,
    pub also: Option<DVec2>, // where the other player is: the things near them stay
}

// ---------------------------------------------------------------- the things of the models
// a container: the piece of furniture k
fn chest(m: &Model, k: usize) -> (Kind, Shape, [f32; 3]) {
    let bag = Some(Bag { litres: m.litres, long: m.size.max_element().max(0.6), back: false, slow: 0.0 });
    (Kind { name: m.name, kg: 0.0, litres: 1.0e6, handle: false, bag, look: Look::Thing(k as u32), grip: None }, Shape::Crate(m.size * 0.5), [0.4; 3])
}
pub fn ware(name: &str) -> Option<(Kind, Shape, [f32; 3])> {
    let k = things::all().iter().position(|t| t.name == name && t.kind != "bag" && (!t.furniture() || t.opens))?;
    Some(of(k))
}
// the piece of furniture that holds things, by its name. ware() is no good for this where something to carry has the same name (a crate)
pub fn container(name: &str) -> Option<(Kind, Shape, [f32; 3])> {
    things::all().iter().position(|t| t.name == name && t.furniture() && t.opens).map(of)
}
pub fn of(k: usize) -> (Kind, Shape, [f32; 3]) {
    let m = &things::all()[k];
    if m.furniture() {
        return chest(m, k);
    }
    let h = m.size * 0.5;
    let grip = m.grip.map(|g| (g.0 - Vec3::Y * h.y, g.1, g.2));
    let shape = if m.handle {
        Shape::Crate(h)
    } else if grip.is_some() && h.x > 2.0 * h.y.max(h.z) {
        Shape::Stick(h)
    } else if (h.x - h.z).abs() < 0.16 * h.x && h.y > 0.6 * h.x && h.x < 0.07 {
        Shape::Can((h.x + h.z) * 0.5, h.y)
    } else if h.max_element() < 0.20 {
        Shape::Stone(h)
    } else {
        Shape::Crate(h)
    };
    (Kind { name: m.name, kg: m.kg, litres: m.litres, handle: m.handle, bag: None, look: Look::Thing(k as u32), grip }, shape, [0.4; 3])
}
// how far somebody is from the front of a container, and the place on it nearest to them, at such a height
pub fn front(it: &Item, p: Vec2, y: f32) -> (f32, Vec3) {
    let h = it.shape.size();
    let q = it.rot.inverse() * (Vec3::new(p.x, it.at.y, p.y) - it.at);
    let c = Vec3::new(q.x.clamp(-h.x, h.x), (y - it.at.y).clamp(-h.y, h.y), q.z.clamp(-h.z, h.z));
    (Vec2::new(q.x - c.x, q.z - c.z).length(), it.at + it.rot * c)
}
// can they get at it from there: not through a wall
pub fn open_to(it: &Item, me: Option<Home>, p: Vec2, y: f32) -> bool {
    it.place == Place::Stands && (it.home.is_none() || it.home == me) && front(it, p, y).0 < REACH && it.at.y - it.shape.half() < y + 1.7 && it.at.y + it.shape.half() > y - 0.2
}
pub fn room_of(p: Vec2, y: f32) -> Option<Home> {
    let (house, st, r) = inside::at(p, y)?;
    Some(Home { house, storey: st as u8, room: r.map_or(255, |r| r as u8) })
}

// ---------------------------------------------------------------- who keeps what where
struct Dice(u32);
impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(0x915f_77f5).wrapping_add(0x6b43_a9b5);
        let h = (self.0 ^ self.0 >> 15).wrapping_mul(0x2c1b_3c6d);
        ((h ^ h >> 13) >> 8) as f32 / 16777216.0
    }
}
// `#kind`: one of that kind; else the name of a model
type Taste = &'static [(&'static str, f32)];
const KITCHEN: Taste = &[("#food", 10.0), ("cooking_pot", 1.0), ("frying_pan", 0.7), ("plate", 0.8), ("cup", 0.8), ("matches", 0.35), ("candle_box", 0.2), ("knife", 0.7), ("soap", 0.12)];
const COLD: Taste = &[("milk_bottle", 3.0), ("cheese", 2.5), ("eggs", 2.5), ("butter", 2.0), ("dried_meat", 1.5), ("beer_bottle", 1.5), ("cabbage", 1.0), ("jar_of_jam", 1.0), ("water_bottle", 0.7)];
const LARDER: Taste = &[("#food", 5.0), ("#material", 2.5), ("#tool", 1.6), ("#house", 1.6), ("rope", 0.6), ("#weapon", 0.12)];
const SLEEP: Taste = &[("#clothes", 9.0), ("#house", 1.0), ("#book", 0.8), ("needle_and_thread", 0.4), ("candle_box", 0.2), ("#medicine", 0.5), ("#weapon", 0.22), ("torch", 0.3)];
const LIVE: Taste = &[("#book", 5.0), ("#house", 2.0), ("candle_box", 0.3), ("matches", 0.3), ("needle_and_thread", 0.5), ("wine_bottle", 0.5), ("lantern", 0.4), ("radio", 0.3), ("torch", 0.4), ("#food", 0.4)];
const READ: Taste = &[("#book", 1.0)];
const WASH: Taste = &[("soap", 1.6), ("#medicine", 4.0), ("towel", 2.0), ("#house", 0.5)];
const CURE: Taste = &[("#medicine", 9.0), ("soap", 1.0), ("doctors_bag", 0.3), ("#house", 0.4)];
const MIXED: Taste = &[("#food", 7.0), ("#house", 3.0), ("#tool", 1.6), ("#material", 1.4), ("#clothes", 1.4), ("#medicine", 0.7), ("#book", 0.4), ("#weapon", 0.08)];
const BAR: Taste = &[("beer_bottle", 5.0), ("wine_bottle", 3.0), ("bread", 1.0), ("cheese", 0.8), ("dried_meat", 0.8), ("water_bottle", 1.0), ("cup", 1.0), ("matches", 0.4)];
const WORK: Taste = &[("#tool", 7.0), ("#material", 6.0), ("rope", 0.6), ("matches", 0.3), ("#house", 0.3)];
const PAPERS: Taste = &[("#book", 6.0), ("matches", 0.5), ("candle_box", 0.4), ("water_bottle", 0.4), ("bread", 0.3)];
const SEWING: Taste = &[("#clothes", 6.0), ("needle_and_thread", 3.0), ("#material", 1.5)];
const ARMS: Taste = &[("#weapon", 5.0), ("#tool", 1.0), ("rope", 0.6)];
const FOOD: Taste = &[("#food", 1.0)];
const COOK: Taste = &[("cooking_pot", 2.0), ("frying_pan", 2.0), ("matches", 0.5)];
const DISHES: Taste = &[("soap", 0.8), ("knife", 1.0), ("plate", 2.0), ("cup", 2.0), ("cooking_pot", 1.0)];

// every name asked for in here
#[cfg(test)]
pub fn named() -> impl Iterator<Item = &'static str> {
    use Wares::*;
    let shops = [Bread, Meat, Dairy, Food, Cloth, Cure, Tools, Light, Drink, Papers, News, Mixed, Table, Desk].map(wares);
    [KITCHEN, COLD, LARDER, SLEEP, LIVE, READ, WASH, CURE, MIXED, BAR, WORK, PAPERS, SEWING, ARMS, FOOD, COOK, DISHES].into_iter().chain(shops).flatten().map(|t| t.0).filter(|n| !n.starts_with('#'))
}
fn taste(what: &str, room: Use, trade: usize, at: u32, sells: Option<Wares>) -> Taste {
    match (what, room) {
        ("fridge", _) => COLD,
        ("bookcase", _) => READ,
        ("washstand" | "medicine_cabinet", Use::Ward) => CURE,
        ("washstand" | "medicine_cabinet", _) => WASH,
        ("stove", _) => COOK,
        ("sink", _) => DISHES,
        (_, Use::Shop | Use::Bar | Use::Office | Use::Store) if sells.is_some() => wares(sells.unwrap()),
        (_, Use::Kitchen) => KITCHEN,
        (_, Use::Bed) => SLEEP,
        (_, Use::Bath) => WASH,
        (_, Use::Ward) => CURE,
        (_, Use::Office | Use::School) => PAPERS,
        (_, Use::Bar) => BAR,
        (_, Use::Shop) => match trade { WEAVER => SEWING, BAKER | BOATS => FOOD, DOCTOR | CHEMIST => CURE, SMITH if at % 3 == 0 => ARMS, SMITH | JOINER | ENGINES | GARAGE | BUILDER => WORK, BREWER => BAR, _ => MIXED },
        (_, Use::Work) if trade == WEAVER => SEWING,
        (_, Use::Work | Use::Barn) => WORK,
        (_, Use::Store) => match trade { SHOP | INN => MIXED, HOSPITAL | DOCTOR | CHEMIST => CURE, SMITH | JOINER | ENGINES | GARAGE | BUILDER => WORK, BAKER => FOOD, _ => LARDER },
        _ => LIVE,
    }
}
// whether a shop with this sign sells such a thing
#[cfg(test)]
pub fn sells(w: Wares, m: &Model) -> bool {
    wares(w).iter().any(|t| t.0 == m.id || t.0.strip_prefix('#') == Some(m.kind.as_str()))
}
// the shops of a city go by their signs
fn wares(w: Wares) -> Taste {
    match w {
        Wares::Bread => &[("bread", 6.0), ("jar_of_jam", 0.8), ("honey_jar", 0.6), ("butter", 0.6), ("eggs", 0.6)],
        Wares::Meat => &[("dried_meat", 5.0), ("eggs", 1.0), ("butter", 0.5)],
        Wares::Dairy => &[("milk_bottle", 3.0), ("cheese", 3.0), ("butter", 2.0), ("eggs", 2.0)],
        Wares::Food => FOOD,
        Wares::Cloth => SEWING,
        Wares::Cure => CURE,
        Wares::Tools => WORK,
        Wares::Light => &[("candle_box", 3.0), ("soap", 3.0), ("matches", 1.5), ("lantern", 1.0)],
        Wares::Drink => &[("wine_bottle", 3.0), ("beer_bottle", 3.0), ("cheese", 0.8)],
        Wares::Papers => &[("#book", 1.0)],
        Wares::News => &[("newspaper", 4.0), ("matches", 2.0), ("map_folded", 0.8), ("book", 0.8)],
        Wares::Mixed => MIXED,
        Wares::Table => &[("cup", 2.5), ("bread", 2.0), ("milk_bottle", 1.0), ("jar_of_jam", 1.0), ("butter", 0.8), ("cheese", 0.8), ("plate", 1.5)],
        Wares::Desk => PAPERS,
    }
}
// how often one of these is found, against the others of its kind
fn rare(m: &Model) -> f32 {
    match m.id.as_str() {
        "hunting_rifle" => 0.25,
        "radio" => 0.25,
        "matches" | "candle_box" | "soap" | "coins" => 0.2,
        "felling_axe" | "doctors_bag" => 0.4,
        "honey_jar" | "tin_of_fruit" => 0.6,
        _ if m.kind == "food" && m.kcal > 0.0 => 1.0,
        _ => 0.8,
    }
}
// something of that taste that fits, out of what there was in that year (times.rs)
fn pick(d: &mut Dice, t: Taste, year: u16, fits: &dyn Fn(&Model) -> bool) -> Option<usize> {
    let all = things::all();
    let often = |x: &(&str, f32)| x.1 * if x.0.starts_with('#') { 1.0 } else { crate::times::share(x.0, year) };
    let rare = |m: &Model| rare(m) * m.share(year);
    let sum: f32 = t.iter().map(often).sum();
    for _ in 0..6 {
        let mut r = d.next() * sum;
        let Some((name, _)) = t.iter().find(|x| { let w = often(x); r -= w; w > 0.0 && r <= 0.0 }) else { continue };
        if let Some(kind) = name.strip_prefix('#') {
            let good = |m: &Model| m.kind == kind && fits(m);
            let mut r = d.next() * all.iter().filter(|m| good(m)).map(rare).sum::<f32>();
            if let Some(k) = all.iter().position(|m| good(m) && { let w = rare(m); r -= w; w > 0.0 && r <= 0.0 }) {
                return Some(k);
            }
        } else if let Some(k) = things::find(name).filter(|k| fits(&all[*k])) {
            return Some(k);
        }
    }
    None
}
// what a house has: furniture k holds these things, and these stand on it at such places
pub struct Has {
    pub put: usize, // which of Plan::puts
    pub within: Vec<usize>,
    pub upon: Vec<(usize, Vec3, f32)>, // place as the furniture counts it, turned by
}
pub fn stock(i: &houses::Inside, plan: &houses::Plan) -> Vec<Has> {
    let all = things::all();
    let mut o = vec![];
    // the richer have more
    let rich = 0.45 + 0.95 * i.facts.wealth;
    for (n, p) in plan.puts.iter().enumerate() {
        let m = &all[p.what as usize];
        let mut d = Dice(i.seed.wrapping_mul(31).wrapping_add(n as u32 * 7919) ^ 0x7e11);
        let room = plan.rooms.get(p.room as usize).map_or(Use::Living, |r| r.what);
        let mut h = Has { put: n, within: vec![], upon: vec![] };
        if matches!(m.id.as_str(), "chair" | "sofa" | "armchair" | "stool" | "toilet" | "bath_tub" | "bed_single" | "bed_double" | "cradle" | "bench" | "church_bench" | "hospital_bed" | "anvil" | "hay_bale" | "bucket" | "broom" | "candle" | "clock_wall" | "picture_wall" | "house_door") {
            continue;
        }
        let t = taste(&m.id, room, i.trade as usize, i.seed, plan.wares);
        if m.opens {
            let most = match m.id.as_str() { "desk" | "school_desk" | "stove" | "washstand" | "sink" | "medicine_cabinet" => 2.6, "barrel" | "crate_box" => 3.2, "cupboard" | "counter" | "shelf" | "shop_shelf" | "bookcase" => 6.0, _ => 4.4 };
            let many = (d.next().powf(1.25) * most * rich + 0.35) as usize;
            let mut left = m.litres * 0.8;
            for _ in 0..many {
                let long = m.size.max_element().max(0.6);
                if let Some(k) = pick(&mut d, t, plan.year, &|x| x.litres < left && x.size.max_element() < long && x.kg < 30.0) {
                    left -= all[k].litres;
                    h.within.push(k);
                }
            }
        }
        // on the shelves of a shop there is more than on a table at home
        let share = match (m.id.as_str(), room) { ("shelf" | "shop_shelf" | "counter", Use::Shop | Use::Bar | Use::Store | Use::Work) => 0.70, ("shelf" | "bookcase", _) => 0.50, ("table", _) => 0.16, ("wardrobe" | "cupboard" | "fridge", _) => 0.10, _ => 0.26 } * rich.min(1.1);
        for s in &m.slots {
            if d.next() < share {
                let top = s.y > m.size.y * 0.9;
                if let Some(k) = pick(&mut d, t, plan.year, &|x| x.size.x.max(x.size.z) < if top { 0.38 } else { 0.27 } && x.size.y < if top { 0.45 } else { 0.27 }) {
                    h.upon.push((k, *s, d.next() * 1.2 - 0.6));
                }
            }
        }
        if m.opens || !h.upon.is_empty() {
            o.push(h);
        }
    }
    o
}

// ---------------------------------------------------------------- around the player
impl Stage {
    fn enlist(&mut self, i: Item) -> usize {
        // (a place that is free again is taken first)
        match self.stores.free.pop() {
            Some(k) => { self.items[k] = i; k }
            None => { self.items.push(i); self.items.len() - 1 }
        }
    }
    fn fill(&mut self, k: u32) {
        let (Some(m), Some(t)) = (inside::make(k), towns::get()) else { return };
        self.goods_of(k, &t.solids[k as usize], &m.plan);
    }
    pub fn goods_of(&mut self, k: u32, s: &towns::Solid, plan: &houses::Plan) {
        let Some(i) = s.inner else { return };
        let round = Quat::from_rotation_y(-s.along.y.atan2(s.along.x));
        let mut list = vec![];
        for h in stock(&i, plan) {
            let p = &plan.puts[h.put];
            let turn = round * Quat::from_rotation_y(std::f32::consts::PI - p.turn as f32 * std::f32::consts::FRAC_PI_2);
            let at = s.place(Vec2::new(p.at.x, p.at.z));
            let foot = Vec3::new(at.x, s.floor() + p.at.y, at.y);
            let home = Some(Home { house: k, storey: p.storey, room: p.room });
            let model = &things::all()[p.what as usize];
            let mut put = |st: &mut Stage, what: usize, at: Vec3, rot: Quat, place: Place| {
                let (kind, shape, tint) = of(what);
                let mut it = Item::new(kind, shape, at + rot * Vec3::Y * shape.size().y, tint);
                (it.rot, it.still, it.place, it.home) = (rot, true, place, home);
                it.shown = (it.at, rot);
                let n = st.enlist(it);
                list.push((n, place));
                n
            };
            if model.opens {
                let c = put(self, p.what as usize, foot, turn, Place::Stands);
                for w in &h.within {
                    put(self, *w, foot, turn, Place::In(c));
                }
            }
            for (w, at, a) in &h.upon {
                put(self, *w, foot + turn * *at, turn * Quat::from_rotation_y(*a), Place::Loose);
            }
        }
        self.stores.houses.push(Stock { house: k, list });
    }
    // is all of it as it was put there, and nothing added
    fn untouched(&self, s: &Stock) -> bool {
        s.list.iter().all(|(n, p)| self.items[*n].place == *p && self.items[*n].still) && {
            let mine: std::collections::HashSet<usize> = s.list.iter().map(|l| l.0).collect();
            !self.items.iter().enumerate().any(|(n, i)| matches!(i.place, Place::In(b) if mine.contains(&b)) && !mine.contains(&n))
        }
    }
    // now and then: the houses they come near get their things
    pub fn stores(&mut self, me: Vec2, dt: f32) {
        self.stores.wait -= dt;
        if self.stores.wait > 0.0 || !self.world_mode {
            return;
        }
        self.stores.wait = 0.3;
        let Some(t) = towns::get() else { return };
        let a = world::to_abs2(me);
        let seed = |k: u32| t.solids[k as usize].inner.map_or(0, |i| i.seed);
        // one at a time
        if let Some((_, k)) = inside::near(a, NEAR).into_iter().find(|n| !self.stores.houses.iter().any(|h| h.house == n.1) && !self.stores.kept.iter().any(|h| h.0 == seed(n.1))) {
            self.fill(k);
        }
        if let Some(n) = self.stores.houses.iter().position(|h| std::iter::once(a).chain(self.stores.also).all(|a| inside::gap(&t.solids[h.house as usize], a) > FAR) && self.untouched(h)) {
            let h = self.stores.houses.swap_remove(n);
            for (k, _) in h.list {
                self.items[k].place = Place::Gone;
                self.stores.free.push(k);
            }
        }
        // what somebody took from its place belongs to no room any more: it can be picked up wherever it is put down
        for i in self.items.iter_mut().filter(|i| i.home.is_some() && !i.still && i.place != Place::Stands) {
            i.home = None;
        }
        // what came out of a saved game does not know yet which room it is in
        for i in self.items.iter_mut().filter(|i| i.home.is_none() && i.still && matches!(i.place, Place::Stands | Place::Loose) && matches!(i.kind.look, Look::Thing(_)) && Vec2::new(i.at.x, i.at.z).distance(me) < 30.0) {
            i.home = room_of(Vec2::new(i.at.x, i.at.z), i.at.y - i.shape.half());
        }
        let n = self.items.iter().filter(|i| i.place != Place::Gone).count();
        if n / 250 != self.stores.count / 250 {
            println!("{} houses with their things, {n} things", self.stores.houses.len());
        }
        self.stores.count = n;
    }
    // for the saved game: the things nobody has touched stay out of it. Which are in it, and the houses that must not be filled again
    pub fn worth_keeping(&self) -> (Vec<usize>, Vec<(u32, u16)>) {
        let mut out: std::collections::HashSet<usize> = self.items.iter().enumerate().filter(|(_, i)| i.place == Place::Gone).map(|(k, _)| k).collect();
        let mut kept = self.stores.kept.clone();
        for h in &self.stores.houses {
            if self.untouched(h) {
                out.extend(h.list.iter().map(|l| l.0));
            } else if let Some(i) = towns::get().and_then(|t| t.solids[h.house as usize].inner) {
                kept.push((i.seed, inside::plan_of(h.house).map_or(crate::times::ANY, |m| m.plan.year)));
            }
        }
        ((0..self.items.len()).filter(|k| !out.contains(k)).collect(), kept)
    }
    // for rooms.rs: everything with a model of its own, from where it is looked at
    pub fn models(&self, eye: Vec3, far: f32, out: &mut Vec<crate::rooms::Shown>) {
        for i in &self.items {
            let Look::Thing(k) = i.kind.look else { continue };
            let small = matches!(i.place, Place::Loose | Place::Hand | Place::Theirs) && i.shown.0.distance_squared(eye) < far * far;
            if !small {
                continue;
            }
            let foot = i.shown.0 - i.shown.1 * Vec3::Y * i.shape.size().y;
            let home = i.home.or_else(|| room_of(Vec2::new(foot.x, foot.z), foot.y));
            out.push(crate::rooms::Shown { what: k as usize, at: foot - eye, rot: i.shown.1, house: home.map(|h| h.house), storey: home.map_or(0, |h| h.storey), over: 0.05, free: true });
        }
    }
}
// where the reach of a hand into it ends
pub fn into(it: &Item, p: Vec2, high: f32) -> Vec3 {
    front(it, p, high + 0.95).1
}

#[cfg(test)]
mod tests {
    use super::*;
    // what there is in a thousand houses: enough food, few weapons, nothing that does not fit
    #[test]
    fn houses_hold_things() {
        needs!(Assets);
        let Some(t) = towns::get().or_else(|| { towns::load(&|_| ()); towns::get() }) else { return };
        let all = things::all();
        let step = (t.solids.len() / 900).max(1);
        let (mut homes, mut kcal, mut open, mut empty) = (0, 0.0, 0, 0);
        let mut n = vec![0usize; all.len()];
        for s in t.solids.iter().step_by(step).filter(|s| s.inner.is_some()) {
            let i = s.inner.unwrap();
            let plan = houses::plan(&i, &|_, _| -0.2);
            let l = stock(&i, &plan);
            homes += (i.trade == houses::HOME) as usize;
            for h in &l {
                let m = &all[plan.puts[h.put].what as usize];
                open += m.opens as usize;
                empty += (m.opens && h.within.is_empty()) as usize;
                assert!(h.within.iter().map(|k| all[*k].litres).sum::<f32>() <= m.litres.max(0.1), "too much in a {}", m.id);
                for k in h.within.iter().copied().chain(h.upon.iter().map(|u| u.0)) {
                    n[k] += 1;
                    kcal += if i.trade == houses::HOME { all[k].kcal } else { 0.0 };
                }
            }
        }
        println!("RESULT {homes} homes, {:.0} kcal each; {open} containers, {empty} of them empty; {} things", kcal / homes.max(1) as f32, n.iter().sum::<usize>());
        let mut l: Vec<(usize, &str)> = n.iter().zip(all).filter(|(_, m)| !m.furniture()).map(|(n, m)| (*n, m.id.as_str())).collect();
        l.sort_by(|a, b| b.0.cmp(&a.0));
        println!("RESULT {}", l.iter().map(|x| format!("{} {}", x.1, x.0)).collect::<Vec<_>>().join(", "));
    }
    // when a house is forgotten and left out of the saved game, and when it must not be: what was moved would be there twice, or not at all
    #[test]
    fn houses_touched() {
        let thing = |n: &str, place: Place| {
            let (kind, shape, tint) = super::super::goods::ware(n).unwrap();
            let mut i = Item::new(kind, shape, Vec3::ZERO, tint);
            (i.place, i.still) = (place, true);
            i
        };
        let mut st = Stage::default();
        // a container with a tin in it and a torch on it, as the house was filled; and something of the player's own
        st.items = vec![thing("Duffle", Place::Stands), thing("Tin of beans", Place::In(0)), thing("Torch", Place::Loose), thing("Crowbar", Place::Loose)];
        st.stores.houses = vec![Stock { house: 0, list: vec![(0, Place::Stands), (1, Place::In(0)), (2, Place::Loose)] }];
        let saved = |st: &Stage| st.worth_keeping().0;
        assert_eq!(saved(&st), vec![3], "an untouched house is filled again, so none of it is saved");
        // taken out: all of the house is saved
        st.items[1].place = Place::Hand;
        assert_eq!(saved(&st), vec![0, 1, 2, 3]);
        // put back: as good as never touched
        st.items[1].place = Place::In(0);
        assert_eq!(saved(&st), vec![3]);
        // the player's own thing put into it
        st.items[3].place = Place::In(0);
        assert_eq!(saved(&st), vec![0, 1, 2, 3]);
        // something of the house is no more: it is not saved, the rest is
        st.items[3].place = Place::Loose;
        st.items[2].place = Place::Gone;
        assert_eq!(saved(&st), vec![0, 1, 3]);
    }
}
