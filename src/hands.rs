// What the two hands hold and do (a part of act.rs). goods.rs has the rules: how many hands a thing takes, which one, what a bag holds.
//   take      E: what they look at goes into a hand, or into both; what is too heavy for that is dragged; a tree or a boulder is held on to
//   put down  G: standing it is set down, moving it is let go
//   pass      F: from one hand into the other
//   order     what the inventory asks for (ui_bag.rs): one thing after the other, each takes its time
// How a thing is carried depends on what it is: a tin before the body, an axe in the arm that swings as recorded, a bag hangs from the
// hand, a crate is in both arms.
use super::super::bags;
use super::super::goods::{self, Place, Traits, Way, HAND};
use super::super::stage::{Had, Item};
use super::*;
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Hold {
    Front, // upright before the body
    Side,  // in the hand of the arm that hangs there and swings
    Hang,  // by its handle
    Arms,  // in both
}
#[derive(Clone)]
pub(super) struct Held {
    pub item: usize,
    pub hands: Vec<(usize, At)>, // which hand, its wrist against the thing
    pub shape: [Hand; 2],
    pub over: bool, // taken from above
    pub how: Hold,
    pub lie: Quat,               // how it lay before them: so it is carried in both arms, so it is put down again
    pub ease: Option<(At, f32)>, // it came out of a bag or the other hand: from there (seen from the body), for so long already
}
// Holding on to something that they do not lift
#[derive(Clone)]
pub(super) struct Grab {
    on: Option<usize>,       // this thing, dragged. None: a tree or a rock, for a better stand
    hands: Vec<(usize, At)>, // wrists against the thing, or in the world
    shape: [Hand; 2],
    at: Vec3, // where they hold it, likewise
    gap: f32, // how far from there they stand
    t: f32,
    off: f32,  // seconds since they let go
    away: f32, // for so long they have wanted to walk off
    lag: f32,  // how far the thing is behind
    bend: Bend,
    want: Bend,
    last: [At; 2],
    stood: Quat, // how the thing stood when they took hold of it
}
const MOUTHFUL: f32 = 0.8; // seconds from one bite to the next
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum To {
    Hand(usize),
    Bag(usize),
    Back,
    Ground,
    Open, // a bag: kneel down and look through it
    Eat,
}
#[derive(Clone, Debug)]
pub struct Chore {
    pub item: usize,
    pub to: To,
    pub t: f32,
    pub long: f32,
}
enum Step {
    Done,
    Take(Option<usize>),
    Swap,
    Lay(usize),
    Via(usize),  // first into this hand
    Trade(usize), // one bag on the back, the other into the hand
    Open,
    Wait(f32), // no animation yet: it takes so long
}
// A bag on the way from the ground or to it: bagmoves.rs does that, and what is said here follows
pub(super) struct Led {
    item: usize,
    kind: bags::Kind,
    with: Vec<usize>,
    to: usize,
}
#[path = "stow.rs"]
mod stow;
#[derive(Default)]
pub struct Hands {
    pub(super) led: Option<Led>,
    pub(super) held: [Option<Held>; 2], // what the left and the right one holds; a thing in both is the left one's
    pub(super) grab: Option<Box<Grab>>,
    pub(super) pass: Option<stow::Pass>, // from hand to hand
    pub(super) dig: Option<Box<stow::Dig>>, // a hand is in something
    toss: Option<(usize, f32)>, // about to let go of it on the move
    pub(super) heft: [f32; 2], // the back against the weight: backwards, to the left
    pub(super) carry: [f32; 2],
    kept: [Option<(At, Hand)>; 2], // where each hand last carried something, seen from the chest: from there it goes back to its own movement
    pub(super) todo: VecDeque<(usize, To)>,
    pub(super) push: Option<f32>,  // they shove: since when
    pub(super) fist: Option<usize>, // it is a blow, with this hand: they have their hands up
    other: bool,                   // and the next one comes with the other
    pub struck: Option<f32>,       // the shove arrives in this very moment: how hard (N), for whoever stands there
    pub harm: f32,                 // and what it does to them: 1 is as much as anybody can take. A shove does nothing
    pub chore: Option<Chore>,
    pub mine: bool, // a player's: looks out for things to use
    pub at: Option<usize>,    // and that is the one they stand at
    pub looks: Option<usize>, // they have just opened this piece of furniture: the inventory should come up
    frame: u32,
}

// the furniture they looked into is out of reach: it counts as shut again
fn walked_from(at: &mut Option<usize>, open: impl Fn(usize) -> bool, near: impl Fn(usize) -> bool, deeds: &mut Deeds) {
    if let Some(i) = at.take_if(|i| !open(*i)) {
        if near(i) {
            deeds.push(Deed::Shut);
        }
    }
}

// what there is round a hand when it closes on a thing
pub(super) fn far(it: &Item, i: &At, p: Vec3) -> f32 {
    let q = i.q.inverse() * (p - i.p);
    if let Some((at, axis, r)) = it.kind.grip {
        return (q - at).reject_from(axis).length() - r;
    }
    body(it, q)
}
// how far a place (seen from the thing) is from its surface
fn body(it: &Item, q: Vec3) -> f32 {
    let cube = |a: Vec3| a.max(Vec3::ZERO).length() + a.max_element().min(0.0);
    match it.shape {
        Shape::Ball(r) => q.length() - r,
        Shape::Crate(h) | Shape::Stick(h) => cube(q.abs() - h),
        Shape::Stone(h) => ((q / h).length() - 1.0) * h.min_element(),
        Shape::Can(r, h) => {
            let a = Vec2::new(Vec2::new(q.x, q.z).length() - r, q.y.abs() - h);
            a.max(Vec2::ZERO).length() + a.max_element().min(0.0)
        }
    }
}
// half of what it measures along a direction, as it lies
fn half_along(it: &Item, q: Quat, d: Vec3) -> f32 {
    match it.shape {
        Shape::Ball(r) => r,
        _ => (q.inverse() * d).abs().dot(it.shape.size()),
    }
}
// a turn with its nearest side straight up
fn flat(q: Quat) -> Quat {
    let up = q.inverse() * Vec3::Y;
    let a = up.abs();
    let axis = if a.y >= a.x && a.y >= a.z { Vec3::Y * up.y.signum() } else if a.x > a.z { Vec3::X * up.x.signum() } else { Vec3::Z * up.z.signum() };
    (Quat::from_rotation_arc((q * axis).normalize(), Vec3::Y) * q).normalize()
}
// where one hand goes: the handle or the shaft, else the middle
pub(super) fn grip_of(it: &Item) -> Vec3 {
    it.at + it.rot * it.kind.grip.map_or(Vec3::ZERO, |g| g.0)
}

impl Held {
    // how far before them it is set down, and taken from
    pub fn deep(&self, it: &Item) -> f32 {
        0.28 + half_along(it, self.lie, Vec3::Z)
    }
}
pub(super) struct Edge;
impl Edge {
    pub fn near(it: &Item, me: Vec2, d: Vec2) -> Option<Vec2> {
        // from well before it, also for somebody who stands against it
        let far = it.shape.size().length() + 0.1;
        let from = v2(it.at) - d * (me.distance(v2(it.at)).max(far));
        (0..4).find_map(|k| Act::edge(it, from + d * (k as f32 * 1.3), d)).map(v2)
    }
}
impl Hands {
    pub fn open(&self) -> [bool; 2] {
        let mut o = [true; 2];
        for h in self.held.iter().flatten() {
            h.hands.iter().for_each(|(k, _)| o[*k] = false);
        }
        if let Some(g) = &self.grab {
            g.hands.iter().for_each(|(k, _)| o[*k] = false);
        }
        o
    }
    // a hand is feeling about in something
    pub fn rummages(&self) -> bool {
        self.dig.as_ref().is_some_and(|d| d.stand.is_none())
    }
    pub fn empty(&self) -> bool {
        self.held.iter().all(|h| h.is_none())
    }
    pub fn both(&self) -> bool {
        self.held.iter().flatten().any(|h| h.hands.len() == 2)
    }
    // the thing in this hand
    pub fn item(&self, k: usize) -> Option<usize> {
        self.held.iter().flatten().find(|h| h.hands.iter().any(|x| x.0 == k)).map(|h| h.item)
    }
    pub(super) fn slot(&self, item: usize) -> Option<usize> {
        self.held.iter().position(|h| h.as_ref().is_some_and(|h| h.item == item))
    }
    // pulling something along the ground: which thing
    pub fn drags(&self) -> Option<usize> {
        self.grab.as_ref().filter(|g| g.off == 0.0).and_then(|g| g.on)
    }
    // how far the back leans against what is carried: backwards, to the left
    pub(super) fn weighs(&self, t: &Traits, items: &[Item]) -> [f32; 2] {
        let mut o = [0.0; 2];
        for h in self.held.iter().flatten() {
            let kg = goods::weight(items, h.item);
            if h.hands.len() == 2 {
                o[0] += 0.03 + 0.15 * (kg / t.both()).min(1.0);
            } else {
                let k = h.hands[0].0;
                o[1] -= [1.0f32, -1.0][k] * 0.13 * (kg / t.one(k)).min(1.0);
            }
        }
        o
    }
    pub fn holds_on(&self) -> bool {
        self.grab.as_ref().is_some_and(|g| g.off == 0.0 && g.on.is_none())
    }
    pub fn idle(&self) -> bool {
        // (a bag that has just arrived is the hand's, or no longer, one picture later: sacks())
        self.chore.is_none() && self.todo.is_empty() && self.pass.is_none() && self.dig.is_none() && self.toss.is_none() && self.led.is_none()
    }
    // whatever a hand was after in there: they leave it
    pub(super) fn give_up(&mut self) {
        self.chore = None;
        self.todo.clear();
        if self.dig.as_ref().is_some_and(|d| d.stand.is_some()) {
            self.dig = None;
        }
    }
    pub fn waiting(&self) -> impl Iterator<Item = &(usize, To)> {
        self.todo.iter()
    }
}

// ---------------------------------------------------------------- what is asked
pub(super) fn name(s: &Scene, i: usize) -> String {
    s.stage.items[i].kind.name.to_lowercase()
}
// a bag or a cupboard that they can no longer put a hand into
fn left_behind(b: &Item, me: Vec2, open_to: impl Fn(&Item) -> bool) -> bool {
    match b.place {
        Place::Stands => !open_to(b),
        Place::Loose => v2(b.at).distance(me) > 2.4,
        _ => false,
    }
}
fn some_of(t: &Traits, open: [bool; 2]) -> Result<usize, String> {
    [t.strong(), 1 - t.strong()].into_iter().find(|k| open[*k]).ok_or_else(|| "no hand is free".to_string())
}
// G: what they hold goes down. Standing, where there is room for it; on the move they just let go
pub fn drop_it(s: &mut Scene) {
    if s.bags.digging() || s.bags.moving() || s.act.hands.led.is_some() {
        return;
    }
    let mut a = std::mem::take(&mut s.act);
    let t = s.c.traits;
    if a.hands.grab.is_some() {
        a.ungrab(&mut s.stage, "");
    } else if let Some(k) = [t.strong(), 1 - t.strong()].into_iter().find(|k| a.hands.held[*k].is_some()).or(a.hands.both().then_some(0)) {
        // (put down by hand, it is not to go anywhere any more: neither the move under way nor one that waits)
        if let Some(i) = a.hands.item(k) {
            if a.hands.chore.as_ref().is_some_and(|c| c.item == i) {
                a.hands.chore = None;
            }
            a.hands.todo.retain(|t| t.0 != i);
        }
        a.lay_down(s, k);
    } else {
        a.said = "nothing in their hands".into();
    }
    s.act = a;
}
// F
pub fn swap_it(s: &mut Scene) {
    if s.bags.digging() || s.bags.moving() {
        return;
    }
    let mut a = std::mem::take(&mut s.act);
    a.swap(s);
    s.act = a;
}
// the bag in the hand, the one on the back, the next one on the ground: whichever comes first is looked through
pub fn search(s: &mut Scene) -> Result<(), String> {
    let t = s.c.traits;
    let sack = |i: &usize| s.stage.items[*i].kind.sack().is_some();
    let lies = || (0..s.stage.items.len()).filter(|i| sack(i) && s.stage.items[*i].loose()).map(|i| (v2(s.stage.items[i].at).distance(s.place), i)).filter(|d| d.0 < 2.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|d| d.1);
    let i = [t.strong(), 1 - t.strong()].into_iter().find_map(|k| s.act.hands.item(k).filter(sack)).or_else(|| s.stage.items.iter().position(|i| i.place == Place::Back)).or_else(lies);
    order(s, Thing::Item(i.ok_or("no bag at hand")?), To::Open)
}
// Where a bag belongs is said here, bagmoves.rs brings it there. Only what is fetched from the ground or set down goes the other way round: the hands
// have it when the movement says so. Loose in the world it has a body like any other thing, and what can be seen of it follows that
pub(super) fn sacks(s: &mut Scene) {
    let all: Vec<(usize, bags::Kind)> = s.stage.items.iter().enumerate().filter_map(|(i, it)| it.kind.sack().map(|k| (i, k))).collect();
    if all.is_empty() {
        return;
    }
    let ground = bags::moves::GROUND;
    if !s.bags.digging() && s.mover.is_some() && s.bank.is_some() {
        if !s.on_their_feet() {
            s.act.hands.led = None;
        }
        if let Some(Led { item, kind, with, to }) = s.act.hands.led.take() {
            let now = s.bags.place_of(kind);
            match now {
                // (in the hand the movement has it in: a strap comes off over one hand and goes on to the other)
                Some(h @ (0 | 1)) if s.act.hands.slot(item) != Some(if with.len() > 1 { with[0] } else { h })
                    // (that hand may have something already, which the strap only passes: then it is noted once it is in the other)
                    && !s.act.hands.held.iter().flatten().any(|o| o.item != item && o.hands.iter().any(|x| x.0 == h || with.len() > 1)) => {
                    let mut a = std::mem::take(&mut s.act);
                    let l = Limbs::new(&s.rig, &s.d, &s.rest, twin(&s.pose), s.mover.as_ref().map_or(0.0, |m| m.facing()));
                    if let Some(k) = a.hands.slot(item) {
                        a.hands.held[k] = None;
                    }
                    let hold = if with.len() > 1 { with.clone() } else { vec![h] };
                    a.deeds.push(Deed::Take(goods::weight(&s.stage.items, item)));
                    a.hands.held[hold[0]] = Some(a.conjure(s, &l, item, &hold, None));
                    a.hands.carry[hold[0]] = 0.0;
                    s.act = a;
                    s.stage.items[item].place = Place::Hand;
                }
                Some(3) if s.stage.items[item].held() => {
                    s.act.deeds.push(Deed::Set(goods::weight(&s.stage.items, item)));
                    loosen(s, item, kind, true);
                }
                _ => {}
            }
            if s.bags.moving() {
                s.act.hands.led = Some(Led { item, kind, with, to });
            } else if now != Some(to) {
                // given up
                s.act.hands.todo.retain(|t| t.0 != item);
                if let Some(why) = s.bags.said.take() {
                    s.act.said = why.into();
                    if to == ground {
                        loosen(s, item, kind, false);
                    }
                }
            }
        }
        let led = s.act.hands.led.as_ref().map(|l| l.item);
        let busy = s.bags.moving();
        let now = s.bags.places();
        let mut goal = now;
        for &(i, k) in all.iter().filter(|a| Some(a.0) != led) {
            let n = bags::Bags::nr(k);
            let to = match s.stage.items[i].place {
                Place::Hand => s.act.hands.held.iter().flatten().find(|h| h.item == i).map_or(ground, |h| h.hands[0].0),
                Place::Back => 2,
                Place::Loose => ground,
                _ => 4,
            };
            match (to, now[n]) {
                (3, 0..=2) => loosen(s, i, k, false),
                (4, 0..=3) => s.bags.gone(k),
                // it slipped from them when they fell
                (0..=2, 3) if !busy => loosen(s, i, k, false),
                (0..=2, _) => goal[n] = to,
                _ => {}
            }
        }
        if !busy && (0..3).any(|n| goal[n] < 3 && goal[n] != now[n]) {
            let now = s.bags.places();
            for n in 0..3 {
                if goal[n] > 2 {
                    goal[n] = now[n];
                }
            }
            s.bags.send(goal);
        }
        for &(i, k) in &all {
            s.bags.weigh(k, goods::weight(&s.stage.items, i));
        }
    }
    for (i, k) in all {
        let it = &mut s.stage.items[i];
        if it.loose() {
            if s.bags.find(k).is_none() {
                s.bags.led(k, it.shown.0, it.shown.1);
            }
        } else if let Some((at, rot)) = s.bags.pose(k) {
            (it.at, it.rot) = (at, rot);
            if it.place == Place::Back {
                it.shown = (at, rot);
            }
        }
    }
}
// as it was when the game was saved, without any movement: in these hands, or with none of them on the back
pub fn put_back(s: &mut Scene, i: usize, with: &[usize]) {
    if let Some(k) = s.stage.items[i].kind.sack() {
        let p = with.first().copied().unwrap_or(2);
        s.bags.gone(k);
        s.bags.on[p] = Some(Box::new(bags::Bag::new(k, p)));
    }
    s.stage.items[i].place = if with.is_empty() { Place::Back } else { Place::Hand };
    if let Some(k) = with.first() {
        let mut a = std::mem::take(&mut s.act);
        let l = Limbs::new(&s.rig, &s.d, &s.rest, twin(&s.pose), s.mover.as_ref().map_or(0.0, |m| m.facing()));
        a.hands.held[*k] = Some(a.conjure(s, &l, i, with, None));
        a.hands.carry[*k] = 0.0;
        s.act = a;
    }
}
// nobody has it any more: it goes on from where it hung, or stays where it was set down
fn loosen(s: &mut Scene, i: usize, k: bags::Kind, set: bool) {
    s.act.hands.held.iter_mut().for_each(|h| if h.as_ref().is_some_and(|h| h.item == i) { *h = None });
    let pose = s.bags.pose(k);
    s.bags.slip_off(k);
    let it = &mut s.stage.items[i];
    if let Some((at, rot)) = pose {
        (it.at, it.rot, it.shown) = (at, rot, (at, rot));
    }
    it.place = Place::Loose;
    it.still = set;
    if set {
        it.v = Vec3::ZERO;
    }
}
impl Hands {
    pub fn strikes(&self) -> bool {
        self.push.is_some() && self.fist.is_some()
    }
}
// how far the arms are out when they shove
pub(super) fn thrust(t: f32) -> f32 {
    upto(t, 0.06, 0.17) * (1.0 - upto(t, 0.24, 0.50))
}
// Left mouse button: both hands, or the free one, push away what stands before them. In the fighting stance it is a blow, one hand after the other
pub fn shove(s: &mut Scene) -> bool {
    if s.bags.digging() {
        return false;
    }
    let up = s.act.guard && s.mover.as_ref().is_some_and(|m| m.guarding() > 0.6);
    let a = &mut s.act;
    if a.hands.push.is_some() || a.hands.grab.is_some() || a.hands.pass.is_some() || a.busy() || a.air || s.mover.as_ref().is_none_or(|m| m.down()) {
        return false;
    }
    if !a.hands.open().contains(&true) {
        a.said = "both hands are full".into();
        return false;
    }
    (a.hands.push, a.low) = (Some(0.0), false);
    a.hands.fist = up.then(|| { let (o, k) = (a.hands.open(), a.hands.other as usize); if o[k] { k } else { 1 - k } });
    a.hands.other ^= up;
    a.deeds.push(Deed::Shove);
    a.hands.chore = None;
    true
}
// (a place for what was moved is only free again where a broken piece lay that nobody had: stage.rs, props::LOOSE)
const FULL: &str = "nothing more of the forest can be moved in this game";
// Could this thing go there now? If not, why not. For the inventory: nothing is changed
pub fn may(s: &Scene, what: Thing, to: To) -> Result<(), String> {
    match what {
        Thing::Item(i) => s.act.next_step(s, &s.stage.items, i, to).map(|_| ()),
        Thing::Grown(slot) => {
            let d = s.stage.debris.iter().find(|d| d.slot == slot).ok_or("it is gone")?;
            let mut items = s.stage.items.clone();
            items.push(s.stage.as_item(d).ok_or("that does not move")?);
            if s.stage.full(d.pos, &s.act.refers()) {
                return Err(FULL.into());
            }
            s.act.next_step(s, &items, items.len() - 1, to).map(|_| ())
        }
        _ => Err("that stays where it is".into()),
    }
}
// the inventory asks for this thing to go there; it is done when it is its turn
pub fn order(s: &mut Scene, what: Thing, to: To) -> Result<(), String> {
    let item = match what {
        Thing::Item(i) => i,
        Thing::Grown(slot) => {
            let d = s.stage.debris.iter().find(|d| d.slot == slot).ok_or("it is gone")?;
            let i = s.stage.as_item(d).ok_or("that does not move")?;
            goods::way(&s.c.traits, &i, i.kind.kg, [true; 2])?;
            // (refused now, it stays part of the forest and takes none of the places)
            if s.act.hands.todo.len() > 11 {
                return Err("one thing after the other".into());
            }
            if s.act.hands.idle() && !s.act.busy() && !s.bags.digging() && !s.bags.moving() {
                may(s, what, to)?;
            }
            let used = s.act.refers();
            if s.stage.full(d.pos, &used) {
                return Err(FULL.into());
            }
            s.stage.lift(slot, &used).ok_or("it is gone")?
        }
        _ => return Err("that stays where it is".into()),
    };
    if s.act.hands.todo.len() > 11 {
        return Err("one thing after the other".into());
    }
    if s.act.hands.idle() && !s.act.busy() && !s.bags.digging() && !s.bags.moving() {
        may(s, Thing::Item(item), to)?;
    }
    s.act.hands.todo.push_back((item, to));
    Ok(())
}
// what E would do with what is before them: the word for it, the thing, and whether it goes
pub fn hint(s: &Scene) -> Option<(&'static str, String, bool)> {
    if let Some(i) = s.act.hands.drags() {
        return Some(("Let go", s.stage.items[i].kind.name.into(), true));
    }
    if s.act.hands.holds_on() {
        return Some(("Let go", String::new(), true));
    }
    let thing = |i: &Item, kg: f32| {
        let w = if kg < 10.0 { format!("{kg:.1} kg") } else { format!("{kg:.0} kg") };
        match goods::way(&s.c.traits, i, kg, s.act.hands.open()) {
            Ok(Way::One(k)) => ("Take", format!("{}, {w}, {}", i.kind.name, HAND[k]), true),
            Ok(Way::Both) => ("Take", format!("{}, {w}, both hands", i.kind.name), true),
            Ok(Way::Drag(_)) => ("Drag", format!("{}, {w}", i.kind.name), true),
            Err(why) => ("", format!("{}, {w}: {}", i.kind.name, why.trim_start_matches(&format!("{kg:.0} kg: "))), false),
        }
    };
    match s.act.near? {
        Thing::Item(i) if s.stage.items[i].place == Place::Stands => {
            let n = goods::inside(&s.stage.items, i).count();
            Some(("Look into", format!("{}{}", s.stage.items[i].kind.name.to_lowercase(), if s.stage.items[i].seen && n == 0 { " (empty)" } else { "" }), true))
        }
        Thing::Item(i) => Some(thing(&s.stage.items[i], goods::weight(&s.stage.items, i))),
        Thing::Grown(slot) => s.stage.debris.iter().find(|d| d.slot == slot).and_then(|d| s.stage.as_item(d)).map(|i| {
            let (word, what, goes) = thing(&i, i.kind.kg);
            if goes && s.stage.full(i.at, &s.act.refers()) { ("", format!("{}: {FULL}", i.kind.name), false) } else { (word, what, goes) }
        }),
        Thing::Door => Some(("Open", "the door".into(), true)),
        Thing::Fixed(_) => Some(("Hold on", String::new(), true)),
    }
}

impl Act {
    // the numbers of the things that something here still speaks of
    pub(super) fn refers(&self) -> Vec<usize> {
        let h = &self.hands;
        let item = |t: Thing| if let Thing::Item(i) = t { Some(i) } else { None };
        let mut o: Vec<usize> = h.held.iter().flatten().map(|h| h.item).chain(h.todo.iter().map(|t| t.0)).collect();
        o.extend(h.chore.as_ref().map(|c| c.item));
        o.extend(h.grab.as_ref().and_then(|g| g.on));
        o.extend(h.led.as_ref().map(|l| l.item));
        o.extend(h.pass.iter().flat_map(|p| p.items()).chain(h.dig.iter().flat_map(|d| d.items())));
        o.extend([h.at, h.looks, self.near.and_then(item), self.glance.0.and_then(item)].into_iter().flatten());
        match &self.doing {
            Do::Walk { then, .. } => o.extend(item(*then)),
            Do::Reach(r) => o.push(r.h.item),
            _ => {}
        }
        o
    }
    // how they would take this thing now. hand: this one, if it can be
    fn way_to(&self, s: &Scene, items: &[Item], i: usize, hand: Option<usize>) -> Result<Way, String> {
        let (it, kg, open) = (&items[i], goods::weight(items, i), self.hands.open());
        let w = goods::way(&s.c.traits, it, kg, open)?;
        Ok(match (w, hand) {
            (Way::One(_), Some(k)) if open[k] && kg <= goods::bears(&s.c.traits, it, k) => Way::One(k),
            (w, _) => w,
        })
    }
    pub(super) fn take(&mut self, s: &mut Scene, t: Thing, hand: Option<usize>) {
        if self.hands.dig.is_some() {
            return;
        }
        let i = match t {
            // furniture is looked into: the inventory shows what is there
            Thing::Item(i) if s.stage.items[i].place == Place::Stands => {
                self.log.push(format!("looks into the {}", name(s, i)));
                s.stage.items[i].seen = true;
                (self.hands.looks, self.hands.at) = (Some(i), Some(i));
                self.deeds.push(Deed::Cupboard);
                return;
            }
            Thing::Item(i) => i,
            Thing::Grown(slot) => {
                let Some(it) = s.stage.debris.iter().find(|d| d.slot == slot).and_then(|d| s.stage.as_item(d)) else { return };
                if let Err(why) = goods::way(&s.c.traits, &it, it.kind.kg, self.hands.open()) {
                    self.said = why;
                    return;
                }
                let used = self.refers();
                if s.stage.full(it.at, &used) {
                    self.said = FULL.into();
                    return;
                }
                let Some(i) = s.stage.lift(slot, &used) else { return };
                i
            }
            _ => return self.go_to(s, t, None, vec![], false),
        };
        let way = self.way_to(s, &s.stage.items, i, hand);
        if let (Some(kind), Ok(Way::One(_) | Way::Both)) = (s.stage.items[i].kind.sack(), &way) {
            let with = match way { Ok(Way::One(k)) => vec![k], _ => vec![0, 1] };
            return self.lead(s, i, kind, with.clone(), with[0]);
        }
        match way {
            Ok(Way::One(k)) => {
                // whoever walks past it takes it with the hand on that side, if that one is free and can bear it
                let d = v2(grip_of(&s.stage.items[i])) - s.place;
                let aside = left(self.keys.normalize_or_zero()).dot(d);
                let near = (aside < 0.0) as usize;
                let kg = goods::weight(&s.stage.items, i);
                let k = if hand.is_none() && aside.abs() > 0.12 && self.hands.open()[near] && kg <= goods::bears(&s.c.traits, &s.stage.items[i], near) { near } else { k };
                self.go_to(s, Thing::Item(i), None, vec![k], false)
            }
            Ok(Way::Both) => self.go_to(s, Thing::Item(i), None, vec![0, 1], false),
            Ok(Way::Drag(with)) => self.go_to(s, Thing::Item(i), None, with, true),
            Err(why) => self.said = why,
        }
    }
    pub(super) fn lay_down(&mut self, s: &mut Scene, k: usize) {
        let Some(h) = self.hands.held[k].clone() else { return };
        // a handover still under way ends here: it must not bring back what goes down, nor hold up letting it go
        if self.hands.pass.take().is_some() {
            for k in 0..2 {
                self.hands.carry[k] = self.hands.item(k).is_some() as i32 as f32;
            }
        }
        let moving = s.mover.as_ref().is_none_or(|m| m.speed() > 0.6) || self.keys.length() > 0.3;
        if self.air || self.busy() || self.hands.dig.is_some() {
            self.let_go(s, k, None);
            return;
        }
        if moving {
            self.toss(s, k);
            return;
        }
        if let Some(kind) = s.stage.items[h.item].kind.sack() {
            return self.lead(s, h.item, kind, vec![k], bags::moves::GROUND);
        }
        match self.spot(s, &h) {
            Some(p) => {
                let with = h.hands.iter().map(|x| x.0).collect();
                self.go_to(s, Thing::Item(h.item), Some(p), with, false);
            }
            None => self.let_go(s, k, None),
        }
    }
    // a bag from the ground, or down to it
    fn lead(&mut self, s: &mut Scene, item: usize, kind: bags::Kind, with: Vec<usize>, to: usize) {
        let mut goal = s.bags.places();
        goal[bags::Bags::nr(kind)] = to;
        s.bags.said = None;
        s.bags.send(goal);
        self.log.push(format!("{} the {}", if to == bags::moves::GROUND { "sets down" } else { "takes" }, name(s, item)));
        self.hands.led = Some(Led { item, kind, with, to });
    }
    // opens the hand: it falls from there
    pub(super) fn let_go(&mut self, s: &mut Scene, k: usize, push: Option<Vec3>) {
        if let Some(h) = self.hands.held[k].take() {
            if self.hands.led.as_ref().is_some_and(|l| l.item == h.item) {
                self.hands.led = None;
            }
            let it = &mut s.stage.items[h.item];
            (it.place, it.still, it.v) = (Place::Loose, false, push.unwrap_or(s.going));
            self.deeds.push(Deed::Rustle);
            // (it was on its way somewhere, into a cupboard say: it must not go there from the floor)
            if self.hands.chore.as_ref().is_some_and(|c| c.item == h.item) {
                self.hands.chore = None;
            }
            self.log.push(format!("lets go of the {}", it.kind.name.to_lowercase()));
        }
    }
    fn swap(&mut self, s: &Scene) {
        if self.hands.both() {
            self.said = "that takes both hands".into();
        } else if self.hands.empty() {
            self.said = "nothing in their hands".into();
        } else if self.hands.grab.is_some() || self.hands.pass.is_some() || matches!(self.doing, Do::Reach(_)) {
        } else if let Some(h) = self.hands.held.iter().enumerate().find_map(|(k, h)| h.as_ref().filter(|h| goods::weight(&s.stage.items, h.item) > goods::bears(&s.c.traits, &s.stage.items[h.item], 1 - k)).map(|_| 1 - k)) {
            self.said = format!("too heavy for the {} alone", HAND[h]);
        } else if self.hands.held.iter().flatten().any(|h| s.stage.items[h.item].kind.sack().is_some()) {
            // a bag swings over in front of them by itself (bags.rs), anything else goes the other way meanwhile
            self.deeds.push(Deed::Rustle);
            let l = Limbs::new(&s.rig, &s.d, &s.rest, twin(&s.pose), s.mover.as_ref().map_or(0.0, |m| m.facing()));
            for (k, h) in std::mem::take(&mut self.hands.held).into_iter().enumerate() {
                let Some(h) = h else { continue };
                let it = &s.stage.items[h.item];
                self.hands.held[1 - k] = Some(self.conjure(s, &l, h.item, &[1 - k], Some(At::new(it.at, it.rot))));
                self.hands.carry[1 - k] = 0.0;
                self.log.push(format!("the {} goes into the {}", it.kind.name.to_lowercase(), HAND[1 - k]));
            }
        } else {
            self.deeds.push(Deed::Rustle);
            self.hand_over(s);
        }
    }
    // they fell: everything goes
    pub fn fell(&mut self, stage: &mut Stage, v: Vec3) -> Vec<usize> {
        stage.door.held = false;
        stage.steady = 0.0;
        if let Some(i) = self.hands.grab.take().and_then(|g| g.on) {
            stage.items[i].tow = None;
        }
        (self.hands.pass, self.hands.chore, self.hands.push, self.hands.led) = (None, None, None, None);
        (self.hands.dig, self.hands.toss) = (None, None);
        self.hands.todo.clear();
        let all: Vec<usize> = self.hands.held.iter_mut().filter_map(|h| h.take()).map(|h| h.item).collect();
        for i in &all {
            (stage.items[*i].place, stage.items[*i].still, stage.items[*i].v) = (Place::Loose, false, v);
        }
        all
    }

    // ---- one thing after the other
    pub(super) fn chores(&mut self, s: &mut Scene, dt: f32) {
        if !matches!(self.doing, Do::Nothing) || self.air || self.hands.pass.is_some() || self.hands.led.is_some() || s.bags.digging() || s.bags.moving() || s.mover.as_ref().is_some_and(|m| m.down()) {
            return;
        }
        self.tossing(s, dt);
        if self.hands.dig.as_ref().is_some_and(|d| d.stand.is_some() || self.hands.chore.is_none()) {
            return;
        }
        if let Some(c) = &mut self.hands.chore {
            // a mouthful at the start, and one every so often until it is gone
            if c.to == To::Eat && (c.t == 0.0 || (c.t / MOUTHFUL) as u32 != ((c.t + dt) / MOUTHFUL) as u32) {
                self.deeds.push(Deed::Chew);
            }
            c.t += dt;
            if c.t >= c.long {
                let c = self.hands.chore.take().unwrap();
                if let Err(why) = self.finish(s, &c) {
                    self.said = why;
                }
            }
            return;
        }
        let Some((i, to)) = self.hands.todo.pop_front() else { return };
        if self.hands.grab.is_some() {
            self.ungrab(&mut s.stage, "");
        }
        if let Err(why) = self.start_chore(s, i, to) {
            self.said = why;
            self.hands.todo.retain(|t| t.0 != i);
        }
    }
    // What has to be done first so that this thing gets there
    fn next_step(&self, s: &Scene, items: &[Item], i: usize, to: To) -> Result<Step, String> {
        let t = &s.c.traits;
        let (place, kg) = (items[i].place, goods::weight(items, i));
        let open = self.hands.open();
        let out_of_reach = |b: usize| items[b].place == Place::Stands && !super::super::stores::open_to(&items[b], super::super::stores::room_of(s.place, self.high), s.place, self.high);
        if matches!(place, Place::Stands | Place::Gone | Place::Theirs) {
            return Err("that stays where it is".into());
        }
        if matches!(place, Place::In(b) if out_of_reach(b)) {
            return Err("too far off".into());
        }
        match to {
            To::Bag(b) => {
                if out_of_reach(b) || items[b].loose() && v2(items[b].at).distance(s.place) > 2.2 {
                    return Err(format!("the {} is too far off", items[b].kind.name.to_lowercase()));
                }
                goods::fits(items, i, b)?;
            }
            To::Back if !items[i].kind.bag.is_some_and(|b| b.back) => return Err("that is nothing for the back".into()),
            To::Back => {
                if let Some(o) = items.iter().position(|o| o.place == Place::Back).filter(|o| *o != i) {
                    // out of the hand: the two change places
                    return match self.hands.slot(i) {
                        Some(k) if !open[1 - k] => Err("the other hand has to be free for that".into()),
                        Some(k) if goods::weight(items, o) > goods::bears(t, &items[o], 1 - k) => Err(format!("the {} on the back is too heavy for the {}", items[o].kind.name, HAND[1 - k])),
                        Some(_) => Ok(Step::Trade(o)),
                        None => Err("there is something on the back already".into()),
                    };
                }
            }
            To::Open => {
                if items[i].kind.sack().is_none() {
                    return Err("nothing to look through".into());
                }
                let mine = match place { Place::Hand => self.hands.slot(i), _ => None };
                if (0..2).any(|k| Some(k) != mine && !open[k]) {
                    return Err("that takes both hands".into());
                }
                match place {
                    Place::Hand | Place::Back => return Ok(Step::Open),
                    Place::In(_) => return Ok(Step::Via(some_of(t, open)?)),
                    _ => {}
                }
            }
            To::Eat => {
                if goods::kcal(&items[i].kind) <= 0.0 {
                    return Err("nothing to eat".into());
                }
                if !s.hunger.wants() {
                    return Err("not hungry".into());
                }
                // it lies there, or the bag it is in does
                let lies = match place { Place::In(b) => b, _ => i };
                if items[lies].loose() && v2(items[lies].at).distance(s.place) > 2.4 {
                    return Err("too far off".into());
                }
                if place != Place::Hand {
                    some_of(t, open)?;
                }
            }
            _ => {}
        }
        let in_bag = |b: usize, k: usize| goods::chore(t, &items[i], &items[b], k);
        let some = || some_of(t, open);
        let sack = items[i].kind.sack().is_some();
        let into = |k: usize| match self.way_to(s, items, i, Some(k))? {
            Way::Drag(_) => Err("too heavy to pick up".to_string()),
            Way::One(o) if o != k => Err(if open[k] { format!("too heavy for the {} alone", HAND[k]) } else { format!("the {} is full", HAND[k]) }),
            w => Ok(w),
        };
        Ok(match (place, to) {
            (_, To::Eat) => Step::Wait(crate::hunger::meal(goods::kcal(&items[i].kind))),
            (Place::Loose, To::Ground) | (Place::Back, To::Back) => Step::Done,
            (Place::In(b), To::Bag(c)) if b == c => Step::Done,
            (Place::Loose, _) => {
                if v2(items[i].at).distance(s.place) > 2.4 {
                    return Err("too far off".into());
                }
                if let To::Hand(k) = to {
                    into(k)?;
                    return Ok(Step::Take(Some(k)));
                }
                if matches!(self.way_to(s, items, i, None)?, Way::Drag(_)) {
                    return Err("too heavy to pick up".into());
                }
                Step::Take(None)
            }
            (Place::Hand, To::Hand(k)) => {
                if self.hands.item(k) == Some(i) {
                    Step::Done
                } else if kg > goods::bears(t, &items[i], k) {
                    return Err(format!("too heavy for the {} alone", HAND[k]));
                } else {
                    Step::Swap
                }
            }
            (Place::Hand, To::Ground) => self.hands.slot(i).map_or(Step::Done, Step::Lay),
            (Place::Hand, To::Bag(b)) => Step::Wait(in_bag(b, self.hands.slot(i).unwrap_or(0))),
            (Place::Hand, To::Back) => Step::Wait(0.0), // (it swings over: bags.rs)
            (Place::In(b), To::Hand(k)) => {
                into(k)?;
                Step::Wait(in_bag(b, k))
            }
            // out of the one with a hand, and on from there
            (Place::In(_), To::Bag(_) | To::Ground) if !sack && some().is_ok_and(|k| into(k).is_ok()) => Step::Via(some()?),
            (Place::In(b), To::Bag(c)) => { let k = some()?; Step::Wait(in_bag(b, k) + in_bag(c, k) * 0.6) }
            (Place::In(b), _) => Step::Wait(in_bag(b, some()?)),
            (Place::Back, To::Hand(k)) => {
                into(k)?;
                Step::Wait(0.0)
            }
            (Place::Back, _) => {
                let k = some()?;
                let k = if sack && kg > goods::bears(t, &items[i], k) { t.strong() } else { k };
                into(k)?;
                Step::Via(k)
            }
            (_, To::Open) => Step::Open,
            (Place::Stands | Place::Gone | Place::Theirs, _) => return Err("that stays where it is".into()),
        })
    }
    fn start_chore(&mut self, s: &mut Scene, i: usize, to: To) -> Result<(), String> {
        match self.next_step(s, &s.stage.items, i, to)? {
            Step::Done => {}
            Step::Swap => self.swap(s),
            Step::Lay(k) => self.lay_down(s, k),
            Step::Via(k) => {
                self.hands.todo.push_front((i, to));
                self.hands.todo.push_front((i, To::Hand(k)));
            }
            Step::Trade(o) => {
                let k = self.hands.slot(i).ok_or("it is not in their hands")?;
                let l = Limbs::new(&s.rig, &s.d, &s.rest, twin(&s.pose), s.mover.as_ref().map_or(0.0, |m| m.facing()));
                self.hands.held[k] = None;
                self.hands.held[1 - k] = Some(self.conjure(s, &l, o, &[1 - k], None));
                (s.stage.items[i].place, s.stage.items[o].place) = (Place::Back, Place::Hand);
                self.deeds.push(Deed::Stow(goods::weight(&s.stage.items, i), false));
            }
            Step::Open => {
                let kind = s.stage.items[i].kind.sack().ok_or("nothing to look through")?;
                // (bags.rs asks whether the hands are free, and they are: this is their turn)
                let a = std::mem::take(&mut s.act);
                (s.act.hands.mine, s.act.high) = (self.hands.mine, self.high);
                let did = s.bag_search(kind);
                s.act = a;
                self.low = false;
                did?;
                self.deeds.push(Deed::Bag);
                self.log.push(format!("looks through the {}", name(s, i)));
            }
            Step::Wait(long) => {
                let place = s.stage.items[i].place;
                let sack = s.stage.items[i].kind.sack().is_some();
                let long = match (place, to) {
                    _ if sack || long <= 0.0 => long,
                    (Place::Hand, To::Bag(b)) => {
                        let with = self.hands.slot(i).and_then(|k| self.hands.held[k].as_ref()).map_or(vec![], |h| h.hands.iter().map(|x| x.0).collect());
                        self.dig(s, i, b, with, true, long)
                    }
                    (Place::In(b), To::Hand(k)) => {
                        let with = match self.way_to(s, &s.stage.items, i, Some(k))? { Way::One(k) => vec![k], _ => vec![0, 1] };
                        self.dig(s, i, b, with, false, long)
                    }
                    _ => long,
                };
                self.hands.chore = Some(Chore { item: i, to, t: 0.0, long });
            }
            Step::Take(hand) => {
                self.take(s, Thing::Item(i), hand);
                if hand.is_none() && (self.busy() || self.hands.led.is_some()) {
                    self.hands.todo.push_front((i, to));
                }
            }
        }
        Ok(())
    }
    fn finish(&mut self, s: &mut Scene, c: &Chore) -> Result<(), String> {
        let i = c.item;
        // (they may have walked off meanwhile from the bag or cupboard it comes out of or goes into)
        let out_of = match s.stage.items[i].place { Place::In(b) => Some(b), _ => None };
        let goes = match c.to { To::Bag(b) => Some(b), _ => None };
        let room = || super::super::stores::room_of(s.place, self.high);
        if let Some(b) = [out_of, goes].into_iter().flatten().find(|&b| {
            left_behind(&s.stage.items[b], s.place, |it| super::super::stores::open_to(it, room(), s.place, self.high))
        }) {
            return Err(format!("the {} is too far off", name(s, b)));
        }
        let way = s.mover.as_ref().map_or(0.0, |m| m.facing());
        let was = s.stage.items[i].place;
        if let To::Bag(b) = c.to {
            goods::fits(&s.stage.items, i, b)?;
        }
        if c.to == To::Eat {
            // (they may have walked off from it meanwhile)
            self.next_step(s, &s.stage.items, i, To::Eat)?;
        }
        // where it comes out
        let from = match was {
            Place::In(b) if s.stage.items[b].place == Place::Stands => At::new(super::super::stores::into(&s.stage.items[b], s.place, self.high), s.stage.items[b].rot),
            Place::In(b) => { let b = &s.stage.items[b]; At::new(b.shown.0 + Vec3::Y * 0.1, b.shown.1) }
            _ => At::new(s.stage.items[i].shown.0, s.stage.items[i].shown.1),
        };
        if was == Place::Hand {
            if let Some(k) = self.hands.slot(i) {
                self.hands.held[k] = None;
            }
        }
        let what = name(s, i);
        let kg = goods::weight(&s.stage.items, i);
        let furniture = |b: usize| s.stage.items[b].place == Place::Stands;
        let (from_furniture, to_furniture) = (matches!(was, Place::In(b) if furniture(b)), goes.is_some_and(furniture));
        match c.to {
            To::Bag(b) => {
                s.stage.items[i].place = Place::In(b);
                self.deeds.push(Deed::Stow(kg, to_furniture));
                self.log.push(format!("puts the {what} into the {}", name(s, b)));
            }
            To::Back => {
                s.stage.items[i].place = Place::Back;
                self.deeds.push(Deed::Stow(kg, false));
                self.log.push(format!("puts the {what} on their back"));
            }
            To::Hand(k) => {
                let with = match self.way_to(s, &s.stage.items, i, Some(k))? { Way::One(k) => vec![k], Way::Both => vec![0, 1], _ => return Err("too heavy".into()) };
                let dug = self.is_dug(i);
                let l = Limbs::new(&s.rig, &s.d, &s.rest, twin(&s.pose), way);
                let h = self.conjure(s, &l, i, &with, if dug { None } else { Some(from) });
                if dug {
                    let k = h.hands[0].0;
                    let at = At::new(l.joint("wrist", k), l.held("wrist", k)).of(&h.hands[0].1.back());
                    (s.stage.items[i].at, s.stage.items[i].rot, s.stage.items[i].shown) = (at.p, at.q, (at.p, at.q));
                }
                drop(l);
                s.stage.items[i].place = Place::Hand;
                self.deeds.push(Deed::Fetch(kg, from_furniture));
                if s.stage.items[i].kind.sack().is_some() && s.bags.find(s.stage.items[i].kind.sack().unwrap()).is_none() {
                    (s.stage.items[i].at, s.stage.items[i].rot) = (from.p, from.q);
                }
                self.log.push(format!("has the {what} in the {}", if with.len() > 1 { "hands" } else { HAND[k] }));
                self.hands.carry[with[0]] = if dug { 1.0 } else { 0.0 };
                self.hands.held[with[0]] = Some(h);
            }
            To::Ground => {
                let d = dir(way);
                let it = &mut s.stage.items[i];
                (it.at, it.rot, it.v) = (v3(s.place + d * 0.45, self.high + 0.45), Quat::from_rotation_y(way), v3(d * 0.3, 0.0) + s.going);
                (it.place, it.still, it.shown) = (Place::Loose, false, (it.at, it.rot));
                self.log.push(format!("drops the {what}"));
            }
            To::Open => {}
            // (its place in the list stays taken: the house it comes from still knows it, stores.rs)
            To::Eat => {
                s.hunger.eat(goods::kcal(&s.stage.items[i].kind));
                s.stage.items[i].place = Place::Gone;
                self.log.push(format!("eats the {what}"));
            }
        }
        Ok(())
    }
    // everything about a thing held, as if it had been taken from right before them
    fn conjure(&self, s: &Scene, l: &Limbs, item: usize, with: &[usize], from: Option<At>) -> Held {
        let it = &s.stage.items[item];
        let turn = if it.kind.sack().is_some() { [1.0f32, -1.0][with[0]] * FRAC_PI_2 } else if it.kind.grip.is_some_and(|g| g.1.z.abs() > 0.5) { FRAC_PI_2 } else { 0.0 };
        let i = At::new(v3(v2(l.hips()) + dir(l.way) * 0.42, l.hips().y - 0.20), Quat::from_rotation_y(l.way + turn));
        let sho = [0, 1].map(|k| l.joint("upperarm01", k));
        let mut h = Act::grip(l, it, item, &i, with, sho);
        for (k, rel) in &h.hands {
            let w = i.of(rel);
            h.shape[*k] = l.close(*k, w.p, w.q, &|p| far(it, &i, p));
        }
        let me = At::new(v3(s.place, self.high), Quat::from_rotation_y(l.way));
        h.ease = from.map(|f| (me.back().of(&f), 0.0));
        h
    }
}

// ---------------------------------------------------------------- how a hand takes something
impl Act {
    // the thing lies at `i`: how these hands close on it, coming from the shoulders
    pub(super) fn grip(l: &Limbs, it: &Item, item: usize, i: &At, with: &[usize], sho: [Vec3; 2]) -> Held {
        let how = if with.len() == 2 { Hold::Arms } else if it.kind.handle { Hold::Hang } else if matches!(it.shape, Shape::Can(..) | Shape::Ball(_)) { Hold::Front } else { Hold::Side };
        let mut h = Held { item, hands: vec![], shape: [OPEN; 2], over: false, how, lie: (Quat::from_rotation_y(-l.way) * i.q).normalize(), ease: None };
        if how == Hold::Arms {
            h.lie = flat(h.lie);
        }
        for k in with {
            let (w, over) = Act::grasp(l, *k, it, i, sho[*k], with.len() == 2);
            h.hands.push((*k, i.back().of(&w)));
            h.over = over;
        }
        h
    }
    // The same with one hand, for a body `t` that is bent down to it already: of all the ways to take it the one that is easiest on the wrist.
    // A tin is taken from any side of it, an axe with the thumb at this end or at that one
    pub(super) fn handy(t: &mut Limbs, it: &Item, item: usize, i: &At, k: usize) -> Held {
        let pose = twin(&t.pose);
        let sho = [0, 1].map(|k| t.joint("upperarm01", k));
        let d = i.p - sho[k];
        let mut best: Option<(f32, Held)> = None;
        for turn in [0.0f32, 0.35, -0.35, 0.7, -0.7, 1.05, -1.05, 1.4, -1.4, PI] {
            for low in [0.0f32, 0.6] {
                let mut from = sho;
                // (as if the arm came from there)
                from[k] = i.p - Quat::from_rotation_y(turn) * Vec3::new(d.x, d.y * (1.0 - low), d.z);
                let h = Act::grip(t, it, item, i, &[k], from);
                let w = i.of(&h.hands[0].1);
                t.pose = twin(&pose);
                let pole = t.elbow(k, w.p);
                let short = t.arm_as(k, w.p, w.q, pole, 1.0);
                let hard = t.strain(k) + short * 6.0 + turn.abs() * 0.08 + low * 0.1;
                if best.as_ref().is_none_or(|b| hard < b.0) {
                    best = Some((hard, h));
                }
            }
        }
        t.pose = pose;
        best.unwrap().1
    }
    // the wrist for a hand `s` that takes a thing at `i`, coming from `sho`. And whether it comes from above
    fn grasp(l: &Limbs, s: usize, it: &Item, i: &At, sho: Vec3, two: bool) -> (At, bool) {
        let to = i.p - sho;
        let d = if two { dir(l.way) } else { v2(to).normalize_or(dir(l.way)) };
        let steep = down_of(to);
        let inward = left(d) * [-1.0f32, 1.0][s];
        // round a shaft or a handle. A stone has none: across its longer side then
        let size = it.shape.size();
        let shaft = it.kind.grip.or(match it.shape {
            Shape::Stone(h) if !two => Some((Vec3::ZERO, if h.x > h.z { Vec3::X } else { Vec3::Z }, h.y.min(h.x.min(h.z)))),
            _ => None,
        });
        if let Some((mut at, axis, r)) = shaft {
            let mut a = (i.q * axis).normalize();
            if two {
                // each hand on its side of the middle
                let side = -v3(inward, 0.0);
                let apart = if it.kind.handle { 0.045 } else { (size.dot(axis.abs()) * 0.6).min(0.23) };
                at += axis * apart * (a.dot(side)).signum();
            }
            let along = v3(d, 0.0);
            let palm = (along * 0.40 - Vec3::Y).reject_from(a).normalize_or(along.reject_from(a).normalize_or(-Vec3::Y));
            let mut f = a.cross(palm);
            if f.dot(along + v3(inward, 0.0) * 0.7) < 0.0 {
                (f, a) = (-f, -a);
            }
            let _ = a;
            let q = l.hand(s, f, palm);
            return (At::new(i.p + i.q * at - q * l.in_hand(s, 0.96, r + 0.010), q), true);
        }
        if two {
            // the side of it this hand is on
            let h = size;
            let out = -inward;
            let n = [(Vec3::X, h.x), (Vec3::Y, h.y), (Vec3::Z, h.z)].into_iter().flat_map(|(n, w)| [(n, w), (-n, w)]).max_by(|a, b| v2(i.q * a.0).dot(out).total_cmp(&v2(i.q * b.0).dot(out))).unwrap();
            let out = i.q * n.0;
            let f = v3(d, 0.0).reject_from(out).normalize() * (steep * 0.7).cos() - Vec3::Y * (steep * 0.7).sin();
            let q = l.hand(s, f, -out);
            return (At::new(i.p + out * n.1 - q * l.in_hand(s, 0.85, 0.012), q), false);
        }
        let (r, half) = match it.shape { Shape::Can(r, h) => (r, h), _ => (size.x.min(size.z), size.y) };
        if steep > 0.75 {
            // from above: fingers go over the far side
            let p = (steep * 0.92).clamp(0.75, 1.15);
            let f = v3(d, 0.0) * p.cos() - Vec3::Y * p.sin();
            let q = l.hand(s, f, -v3(d, 0.0) * p.sin() - Vec3::Y * p.cos() + v3(inward, 0.0) * 0.25);
            (At::new(i.p + Vec3::Y * (half - r.min(half) * 0.75) - q * l.in_hand(s, 1.02, r + 0.012), q), true)
        } else {
            // from the side, thumb up
            let p = (steep * 0.45).clamp(-0.35, 0.35);
            let h = v3((d * 0.93 + inward * 0.36).normalize(), 0.0);
            let q = l.hand(s, h * p.cos() - Vec3::Y * p.sin(), v3(inward, 0.0));
            (At::new(i.p + Vec3::Y * half * 0.12 - q * l.in_hand(s, 0.98, r + 0.013), q), false)
        }
    }
    // everything about a reach, planned from how they stand now
    pub(super) fn reach(&self, s: &Scene, l: &Limbs, item: usize, put: Option<At>, with: &[usize]) -> Reach {
        let it = &s.stage.items[item];
        let z = &self.size;
        let mut spot = put.unwrap_or(At::new(it.at, it.rot));
        let feet = [0, 1].map(|k| l.joint("foot", k));
        let held = self.hands.slot(item).and_then(|k| self.hands.held[k].clone());
        let two = with.len() == 2;
        let mut h = held.clone().unwrap_or_else(|| Act::grip(l, it, item, &spot, with, [0, 1].map(|k| l.joint("upperarm01", k))));
        let mut bend = [0.0; 8];
        let mut t = Limbs::new(&s.rig, &s.d, &s.rest, twin(&l.pose), l.way);
        // how somebody recorded goes there; the rest is worked out from that posture on
        let kg = goods::weight(&s.stage.items, item);
        let able = if two { s.c.traits.both() } else { s.c.traits.one(with[0]) };
        let show = s.bank.as_ref().map(|b| takes::Show { rig: &s.rig, d: &s.d, r: &s.rest, b, clock: s.clock, wide: s.wide });
        let wrists = |h: &Held, spot: &At| -> Vec<(usize, Vec3)> { h.hands.iter().map(|(k, r)| (*k, spot.of(r).p)).collect() };
        let mut body = None;
        for _ in 0..2 {
            let Some(w) = &show else { break };
            let to = wrists(&h, &spot);
            let high = to.iter().map(|t| t.1.y).sum::<f32>() / to.len() as f32 - self.high;
            let case = takes::Case { high, heavy: (kg / able).min(1.0), kg, handle: it.kind.handle, dice: (s.clock * 7.3) as u32 ^ item as u32 };
            body = Take::plan(w, &s.stage, l, self.high, &to, &case);
            let Some(b) = &body else { break };
            t = b.low(w);
            if put.is_none() {
                h = Act::grip(l, it, item, &spot, with, [0, 1].map(|k| t.joint("upperarm01", k)));
            }
        }
        let feet = body.as_ref().map_or(feet, |b| b.stands(l));
        let base = twin(&t.pose);
        for go in 0..3 {
            let sho = [0, 1].map(|k| t.joint("upperarm01", k));
            if put.is_some() {
                if h.how == Hold::Front {
                    // turned so that the hand comes straight
                    let (k, rel) = h.hands[0];
                    let d = v2(spot.p - sho[k]).normalize_or(dir(l.way));
                    let f = rel.q * l.in_hand(k, 1.0, 0.0);
                    spot.q = Quat::from_rotation_y(wrap(yaw_of(v3(d, 0.0)) + [-0.3, 0.3][k] - yaw_of(f)));
                }
            } else {
                h = if go > 0 && !two { Act::handy(&mut t, it, item, &spot, with[0]) } else { Act::grip(l, it, item, &spot, with, sho) };
            }
            t = Limbs::new(&s.rig, &s.d, &s.rest, twin(&base), l.way);
            bend = t.reach(&wrists(&h, &spot), feet, z, if go > 0 { Some(&bend) } else { None });
            t.lean(&bend);
        }
        if put.is_none() {
            let floor = spot.p.y - half_along(it, spot.q, Vec3::Y);
            for (k, rel) in &h.hands {
                let w = spot.of(rel);
                h.shape[*k] = l.close(*k, w.p, w.q, &|p| far(it, &spot, p).min(p.y - floor));
            }
        }
        let k = h.hands[0].0;
        let way = spot.of(&h.hands[0].1).p.distance(l.joint("wrist", k));
        let back = v2(l.hips() - spot.p).normalize_or(-dir(l.way));
        let from = if h.how == Hold::Arms { Vec3::Y * 0.05 } else if h.over { Vec3::Y * 0.09 + v3(back, 0.0) * 0.02 } else { v3(back, 0.02) * 0.10 };
        // the weaker hand is slower, and so is everybody with something heavy
        let slow = 1.0 / if two { 1.0 } else { s.c.traits.skill(k) };
        let hard = 1.0 + if body.is_some() { 0.3 } else { 0.7 } * (kg / able).min(1.0);
        let skill = 0.5 + 0.5 * slow;
        let slow = if s.stage.world_mode { slow * 0.74 } else { slow };
        let (down, up) = ((0.42 + 0.62 * way) * slow, (0.45 + 0.60 * way) * slow);
        let (down, up) = body.as_ref().map_or((down, up), |b| { let (d, u) = b.long(); (d.max(0.22 + 0.42 * way) * skill, u * skill) });
        Reach { put: put.is_some(), t: 0.0, down: if put.is_some() { down * hard } else { down }, up: if put.is_some() { up } else { up * hard }, bend, pass: None, step: if bend[0] > 0.22 && !two { Some(k) } else { None }, spot, from, me: (Vec2::ZERO, l.way), live: s.stage.world_mode || put.is_none() && !two, body, h }
    }

    // ---- where something is carried: the thing, and the wrists for it
    pub(super) fn rest(&self, l: &Limbs, it: &Item, h: &Held) -> (At, [At; 2]) {
        let c = heading(l.turn("spine01"));
        let f = Quat::from_rotation_y(c);
        let mut w = [At::default(); 2];
        let at = match h.how {
            Hold::Arms => {
                let q = f * h.lie;
                let mid = (l.joint("upperarm01", 0) + l.joint("upperarm01", 1)) * 0.5;
                let p = match it.kind.grip {
                    Some(g) => mid + f * Vec3::new(0.0, 0.0, 0.20 + g.2) - Vec3::Y * (self.size.trunk * 0.98) - q * g.0,
                    None => mid + f * Vec3::new(0.0, 0.0, 0.14 + half_along(it, h.lie, Vec3::Z)) - Vec3::Y * (self.size.trunk * 0.64),
                };
                At::new(p, q)
            }
            Hold::Front => {
                let (k, rel) = h.hands[0];
                let sgn = [1.0f32, -1.0][k];
                let q = Quat::from_rotation_y(wrap(c - sgn * 0.45 - yaw_of(rel.q * l.in_hand(k, 1.0, 0.0))));
                let a = self.size.arm;
                At::new(l.joint("upperarm01", k) + f * Vec3::new(sgn * 0.02, -0.76 * a, 0.44 * a) - q * rel.p, q)
            }
            Hold::Side => {
                let (k, rel) = h.hands[0];
                w[k] = self.hangs(l, k, f, it, h);
                w[k].of(&rel.back())
            }
            Hold::Hang => {
                let k = h.hands[0].0;
                w[k] = self.hangs(l, k, f, it, h);
                Act::hung(it, h, &w[k], f)
            }
        };
        if matches!(h.how, Hold::Arms | Hold::Front) {
            h.hands.iter().for_each(|(k, rel)| w[*k] = at.of(rel));
        }
        (at, w)
    }
    // the arm down beside the body, what it carries clear of the leg and of the ground
    fn hangs(&self, l: &Limbs, k: usize, f: Quat, it: &Item, h: &Held) -> At {
        let (sgn, a, size) = ([1.0f32, -1.0][k], self.size.arm, it.shape.size());
        let g = it.kind.grip.unwrap_or((Vec3::ZERO, Vec3::X, 0.02));
        let hang = h.how == Hold::Hang;
        let wide = if !hang { 0.0 } else if g.1.x.abs() > 0.5 { size.z } else { size.x };
        let out = (0.20 + wide - self.size.wide).clamp(0.05, a * 0.6);
        let mut p = l.joint("upperarm01", k) + f * Vec3::new(sgn * out, -((a * 0.97).powi(2) - out * out).sqrt(), 0.04);
        if hang {
            p.y = p.y.max(self.high + g.0.y + size.y + 0.10);
        }
        At::new(p, l.hand(k, f * Vec3::new(sgn * 0.06, -1.0, 0.10), f * Vec3::new(-sgn, 0.0, 0.12)))
    }
    // a bag on its handle: upright whatever the hand does, its long side along the way they go
    pub(super) fn hung(it: &Item, h: &Held, wrist: &At, f: Quat) -> At {
        let (place, axis, _) = it.kind.grip.unwrap_or((Vec3::Y * it.shape.half(), Vec3::Z, 0.012));
        let in_fist = h.hands[0].1.back().of(&At::new(place, Quat::IDENTITY)).p;
        let q = f * if axis.x.abs() > 0.5 { Quat::from_rotation_y(-FRAC_PI_2) } else { Quat::IDENTITY };
        let (other, lie) = (q * Quat::from_rotation_y(PI), f * h.lie);
        let q = if other.dot(lie).abs() > q.dot(lie).abs() { other } else { q };
        At::new(wrist.p + wrist.q * in_fist - q * place, q)
    }
    // the hands of a thing that is on its way between the ground (k 0) and where it is carried (k 1)
    pub(super) fn on_the_way(it: &Item, h: &Held, spot: &At, thing: &At, rest: &[At; 2], k: f32) -> Vec<(usize, At)> {
        h.hands
            .iter()
            .map(|(s, rel)| {
                if h.how != Hold::Hang {
                    return (*s, thing.of(rel));
                }
                let place = it.kind.grip.map_or(Vec3::ZERO, |g| g.0);
                let in_fist = rel.back().of(&At::new(place, Quat::IDENTITY)).p;
                let q = spot.of(rel).q.slerp(rest[*s].q, k);
                (*s, At::new(thing.p + thing.q * place - q * in_fist, q))
            })
            .collect()
    }
    // where the held thing could go: the free place nearest to where the camera points
    pub(super) fn spot(&self, s: &Scene, h: &Held) -> Option<At> {
        let m = s.mover.as_ref()?;
        let (me, f) = (m.place(), dir(m.facing()));
        let it = &s.stage.items[h.item];
        let lie = flat(Quat::from_rotation_y(m.facing()) * h.lie);
        let lie = if h.how == Hold::Front { Quat::IDENTITY } else { lie };
        let wide = half_along(it, lie, Vec3::X).max(half_along(it, lie, Vec3::Z));
        let high = half_along(it, lie, Vec3::Y);
        let thick = wide.min(0.30);
        let ahead = v3(me + f * 0.55, self.high);
        let aim = self.cam.and_then(|(o, d)| s.stage.ray(o, d, 12.0)).filter(|p| v2(*p).distance(me) < 2.0 && (v2(*p) - me).dot(f) > 0.0).unwrap_or(ahead);
        // the places, best first; the first one that can be walked to is taken
        let mut all: Vec<(f32, At)> = Vec::new();
        for x in -12..=12 {
            for z in -12..=12 {
                let p = v2(aim) + Vec2::new(x as f32, z as f32) * 0.07;
                let r = p.distance(me);
                if r > 1.9 {
                    continue;
                }
                let mut tops: Vec<f32> = Vec::new();
                if s.stage.world_mode {
                    // the ground, or the top of something broad enough
                    let y = s.stage.top(p, self.high + 1.1);
                    let level = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().all(|d| (s.stage.top(p + *d * thick, f32::MAX) - y).abs() < 0.04 + thick * 0.6);
                    if !level || s.stage.out(p, y, thick).length() > 0.02 {
                        continue;
                    }
                    tops.push(y);
                } else {
                    let on = |b: &&super::super::stage::Block| p.x > b.lo.x + wide && p.x < b.hi.x - wide && p.y > b.lo.z + wide && p.y < b.hi.z - wide && b.hi.y < self.high + 2.0 && b.hi.y > self.high + 0.1;
                    tops.extend(s.stage.blocks.iter().filter(on).map(|b| b.hi.y));
                    if (s.stage.top(p, self.high + 0.3) - self.high).abs() <= 0.01 {
                        tops.push(self.high);
                    }
                }
                for y in tops {
                    let (lo, hi) = (Vec3::new(p.x - wide, y + 0.01, p.y - wide), Vec3::new(p.x + wide, y + high * 2.0 + 0.08, p.y + wide));
                    if s.stage.blocks.iter().any(|b| lo.cmplt(b.hi).all() && hi.cmpgt(b.lo).all()) {
                        continue;
                    }
                    if s.stage.items.iter().enumerate().any(|(k, o)| k != h.item && o.loose() && v2(o.at).distance(p) < thick + o.shape.size().x.max(o.shape.size().z).min(0.3) + 0.03 && (o.at.y - y).abs() < 0.4) {
                        continue;
                    }
                    let low = (y - self.high).abs() < 0.2;
                    let q = v3(p, y + high + 0.01);
                    let tilt = if s.stage.world_mode && low { Quat::from_rotation_arc(Vec3::Y, crate::world::terrain_normal(p.x, p.y)) } else { Quat::IDENTITY };
                    all.push((q.distance(aim) + (r - 0.5).max(0.0) * 0.25 + if low && r < 0.36 { 1.0 } else { 0.0 }, At::new(q, if h.how == Hold::Front { lie } else { tilt * lie })));
                }
            }
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let off = if h.how == Hold::Arms { h.deep(it) } else { 0.42 };
        all.iter().take(40).find(|q| Act::stand(&s.stage, me, self.high, q.1.p, off).is_some()).map(|q| q.1)
    }
    // Where to stand to lift it: before its middle. What is taken with both hands from its sides must not be too wide between them
    pub(super) fn beside(&self, s: &Scene, i: usize, me: Vec2, two: bool) -> Option<Vec2> {
        let it = &s.stage.items[i];
        let p = v2(grip_of(it));
        let free = |q: &Vec2| Act::free(&s.stage, me, *q, self.high);
        let near = |a: &Vec2, b: &Vec2| a.distance(me).total_cmp(&b.distance(me));
        if let Some((_, axis, r)) = it.kind.grip.filter(|_| two || it.shape.size().max_element() > 0.35) {
            let a = left(v2(it.rot * axis).normalize_or(Vec2::X));
            return [a, -a].into_iter().map(|n| p + n * (0.40 + r)).filter(free).min_by(near);
        }
        if !two {
            return None;
        }
        let side = |n: Vec3| {
            let d = v2(it.rot * n);
            let (d, flat) = (d.normalize_or_zero(), d.length() > 0.7);
            let across = half_along(it, it.rot, v3(left(d), 0.0));
            (flat && across < 0.36).then(|| p + d * (half_along(it, it.rot, v3(d, 0.0)) + 0.33))
        };
        [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z].into_iter().filter_map(side).filter(free).min_by(near)
    }
}

// ---------------------------------------------------------------- holding on
impl Act {
    pub(super) fn ungrab(&mut self, stage: &mut Stage, why: &str) {
        if let Some(g) = &mut self.hands.grab {
            if g.off == 0.0 {
                g.off = 1e-4;
                if let Some(i) = g.on {
                    stage.items[i].tow = None;
                }
                stage.steady = 0.0;
                self.log.push(format!("lets go{}{why}", if why.is_empty() { "" } else { ": " }));
            }
        }
    }
    // the first place on it from `from` on towards `d`, seen from above: where its edge is, how high
    fn edge(it: &Item, from: Vec2, d: Vec2) -> Option<Vec3> {
        let i = At::new(it.at, it.rot);
        let (hi, n) = (half_along(it, it.rot, Vec3::Y), 24);
        (0..70).find_map(|k| {
            let p = from + d * (k as f32 * 0.02);
            (0..n).map(|y| v3(p, it.at.y + hi * (1.0 - 2.0 * y as f32 / n as f32))).find(|p| body(it, i.q.inverse() * (*p - i.p)) < 0.0)
        })
    }
    // they stand before it: hands on it, and from now on it comes along
    pub(super) fn drag(&mut self, s: &Scene, l: &Limbs, i: usize, with: &[usize]) -> Option<Grab> {
        let it = &s.stage.items[i];
        let me = v2(l.hips());
        let d = dir(l.way);
        let at = At::new(it.at, it.rot);
        let mut g = Grab { on: Some(i), hands: vec![], shape: [OPEN; 2], at: Vec3::ZERO, gap: 0.0, t: 0.0, off: 0.0, away: 0.0, lag: 0.0, bend: [0.0; 8], want: [0.0; 8], last: [At::default(); 2], stood: Quat::IDENTITY };
        let mut mid = Vec3::ZERO;
        for k in with {
            let out = -left(d) * [-1.0f32, 1.0][*k];
            // as far apart as the shoulders, or as it is wide
            let p = [0.19, 0.12, 0.06, 0.0].iter().find_map(|w| Act::edge(it, me + out * *w, d))?;
            let p = Act::edge(it, v2(p) + d * 0.045, d).unwrap_or(p);
            let (f, palm) = (v3(d, 0.0) * 0.86 - Vec3::Y * 0.5, -v3(d, 0.0) * 0.5 - Vec3::Y * 0.86);
            let q = l.hand(*k, f, palm);
            let w = At::new(p - q * l.in_hand(*k, 0.92, 0.014), q);
            g.shape[*k] = l.close(*k, w.p, w.q, &|p| body(it, it.rot.inverse() * (p - it.at)));
            g.hands.push((*k, at.back().of(&w)));
            mid += p / with.len() as f32;
        }
        g.at = it.rot.inverse() * (mid - it.at);
        g.stood = it.rot;
        g.gap = (v2(mid) - me).dot(d).clamp(0.25, 0.6);
        Some(g)
    }
    // something that stands fast within reach: the place on it, the way out of it
    pub(super) fn firm(&self, s: &Scene, me: Vec2, see: Vec2) -> Option<(Vec3, Vec3)> {
        let chest = self.high + self.size.hip + self.size.trunk - 0.06;
        let mut best: Option<(f32, Vec3, Vec3)> = None;
        let mut take = |p: Vec3, n: Vec3| {
            let r = v2(p) - me;
            let c = r.length() + 0.6 * (1.0 - r.normalize_or_zero().dot(see));
            if r.length() < 0.95 && c < 1.1 && best.is_none_or(|b| c < b.0) {
                best = Some((c, p, n));
            }
        };
        for (base, r, h) in &s.stage.trunks {
            let n = (me - v2(*base)).normalize_or(Vec2::X);
            if base.y + h > chest && *r < 1.2 {
                take(v3(v2(*base) + n * *r, chest), v3(n, 0.0));
            }
        }
        // a rock, a stump, a big log: on its top, or against its side where it is higher than that
        if s.stage.debris.iter().any(|d| d.top > self.high + 0.6 && v2(d.pos).distance(me) < d.radius + 1.0) {
            for d in [see, (see + left(see) * 0.7).normalize(), (see - left(see) * 0.7).normalize()] {
                let hit = (4..24).map(|i| me + d * (i as f32 * 0.04)).map(|p| v3(p, s.stage.top(p, f32::MAX))).find(|p| p.y > self.high + 0.60);
                if let Some(p) = hit {
                    if p.y > chest - 0.05 { take(v3(v2(p), chest - 0.05), -v3(d, 0.0)) } else { take(p + v3(d, 0.0) * 0.06, Vec3::Y) }
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }
    pub(super) fn hold_on(&self, s: &Scene, l: &Limbs) -> Option<Grab> {
        let me = v2(l.hips());
        let (p, n) = self.firm(s, me, dir(l.way))?;
        let open = self.hands.open();
        let side = if (v2(p) - me).dot(left(dir(l.way))) > 0.05 { 0 } else if (v2(p) - me).dot(left(dir(l.way))) < -0.05 { 1 } else { 1 - s.c.traits.strong() };
        let k = [side, 1 - side].into_iter().find(|k| open[*k])?;
        let d = (v2(p) - me).normalize_or(dir(l.way));
        let inward = v3(left(d) * [-1.0f32, 1.0][k], 0.0);
        let p = p - inward * 0.10;
        let f = if n.y > 0.5 { v3(d, 0.0) + inward * 0.3 } else { Vec3::Y + inward * 0.55 };
        let q = l.hand(k, f.reject_from(n).normalize_or(Vec3::Y), -n);
        let w = At::new(p - q * l.in_hand(k, 0.80, 0.014), q);
        let mut shape = [OPEN; 2];
        // round a trunk as far as fingers go
        let trunk = s.stage.trunks.iter().map(|t| (v2(t.0), t.1)).min_by(|a, b| (a.0.distance(me) - a.1).total_cmp(&(b.0.distance(me) - b.1))).filter(|_| n.y < 0.5);
        shape[k] = l.close(k, w.p, w.q, &|x| trunk.map_or((x - p).dot(n), |t| v2(x).distance(t.0) - t.1));
        Some(Grab { on: None, hands: vec![(k, w)], shape, at: p, gap: 0.0, t: 0.0, off: 0.0, away: 0.0, lag: 0.0, bend: [0.0; 8], want: [0.0; 8], last: [At::default(); 2], stood: Quat::IDENTITY })
    }
    // what holding something does to where they can go
    pub(super) fn held_back(&mut self, s: &Scene, me: Vec2, w: &mut Want) {
        let t = &s.c.traits;
        let hunger = s.hunger.level();
        let load = goods::load(t, &s.stage.items, self.hands.both(), hunger);
        w.gait = w.gait.min(load.gait);
        w.go *= load.pace;
        if w.gait == 2 {
            w.go *= hunger.run();
        }
        if self.hands.chore.is_some() || self.hands.pass.is_some() || self.hands.dig.is_some() {
            w.gait = w.gait.min(1);
        }
        let Some(g) = self.hands.grab.as_ref().filter(|g| g.off == 0.0) else { return };
        w.gait = 0;
        if let Some(i) = g.on {
            let it = &s.stage.items[i];
            let p = v2(it.at + it.rot * g.at);
            w.face = Some(yaw_of(v3(p - me, 0.0)));
            let kg = goods::weight(&s.stage.items, i);
            let spare = t.pull(g.hands.len()) / (kg * 9.81 * goods::ROUGH);
            w.go *= (0.40 + 0.5 * (spare - 1.0)).clamp(0.35, 0.90) * (1.0 - ((g.lag - 0.10) / 0.22).clamp(0.0, 1.0));
            if w.go.length() < 0.12 {
                w.go = Vec2::ZERO;
            }
        } else {
            let out = me - v2(g.at);
            let far = out.length() / (self.size.arm + self.size.palm);
            let n = out.normalize_or_zero();
            if far > 0.80 {
                w.go -= n * w.go.dot(n).max(0.0) * ((far - 0.80) / 0.15).min(1.0);
            }
        }
    }
    // hands where they hold, the trunk bent for it, the thing pulled after them
    pub(super) fn holding(&mut self, stage: &mut Stage, traits: Traits, l: &Limbs, m: &Mover, idle: bool, hand: &mut [(At, f32, Hand, f32); 2], bend: &mut Bend, see: &mut Option<Vec3>, dt: f32) {
        self.hands.frame = self.hands.frame.wrapping_add(1);
        let Some(mut g) = self.hands.grab.take() else { return };
        let me = m.place();
        g.t += dt;
        let at = g.on.map_or(At::new(Vec3::ZERO, Quat::IDENTITY), |i| At::new(stage.items[i].at, stage.items[i].rot));
        let mut why = None;
        if g.off == 0.0 {
            let p = at.of(&At::new(g.at, Quat::IDENTITY)).p;
            g.hands.iter().for_each(|(k, rel)| g.last[*k] = at.of(rel));
            if self.air || !idle || m.down() {
                why = Some("");
            } else if let Some(i) = g.on {
                // the place they hold goes where their hands are to be
                let to = me + dir(m.facing()) * g.gap;
                let off = to - v2(p);
                g.lag = off.length();
                let v = (m.velocity() + off * 4.0).clamp_length_max(1.3) * upto(g.t, 0.25, 0.5);
                stage.items[i].tow = Some((g.at, v3(v, 0.0), traits.pull(g.hands.len())));
                // (turned over, or stuck: their hands cannot follow it)
                let gone = (at.q * g.stood.inverse() * Vec3::Y).y < 0.70;
                if g.lag > 0.60 || gone || (p.y - self.high).abs() > 1.3 {
                    why = Some("it slips out of their hands");
                }
                *see = Some(p);
            } else {
                stage.steady = upto(g.t, 0.15, 0.35);
                let out = v2(p) - me;
                let walks = self.keys.length() > 0.3 && self.keys.dot(out.normalize_or_zero()) < -0.35 && out.length() > (self.size.arm + self.size.palm) * 0.72;
                g.away = if walks { g.away + dt } else { 0.0 };
                if g.away > 0.30 || out.length() > self.size.arm + self.size.palm + 0.12 || wrap(yaw_of(v3(out, 0.0)) - m.facing()).abs() > 2.2 {
                    why = Some("");
                }
            }
            // the trunk: planned again and again as they go
            if g.on.is_some() && (self.hands.frame % 3 == 0 || g.t <= dt) {
                let side = left(dir(m.facing())) * 0.11;
                let feet = [me + side, me - side].map(|p| v3(p, self.high + self.size.ankle));
                let to: Vec<(usize, Vec3)> = g.hands.iter().map(|(k, _)| (*k, g.last[*k].p)).collect();
                g.want = l.reach(&to, feet, &self.size, if g.t > dt { Some(&g.want) } else { None });
            }
        } else {
            g.off += dt;
        }
        let w = upto(g.t, 0.0, 0.32) * (1.0 - upto(g.off, 0.0, 0.35));
        let e = 1.0 - (-dt * 10.0).exp();
        for i in 0..8 {
            g.bend[i] += (if g.off > 0.0 { 0.0 } else { g.want[i] } - g.bend[i]) * e;
            bend[i] += g.bend[i];
        }
        for (k, _) in &g.hands {
            hand[*k] = (g.last[*k], w, OPEN.mix(&g.shape[*k], upto(g.t, 0.22, 0.36) * w), w);
        }
        let gone = g.off > 0.35;
        self.hands.grab = Some(g);
        if let Some(why) = why {
            self.ungrab(stage, why);
        }
        if gone {
            self.hands.grab = None;
        }
    }

    // ---- what is carried, when the arms are free for it
    pub(super) fn carrying(&mut self, s: &Scene, l: &Limbs, fast: f32, climbed: bool, busy: Option<usize>, hand: &mut [(At, f32, Hand, f32); 2], dt: f32) {
        self.passing(s, l, hand, dt);
        let f = Quat::from_rotation_y(heading(l.turn("spine01")));
        let sack = |i: Option<usize>| i.is_some_and(|i| s.stage.items[i].kind.sack().is_some());
        let self_toss = [0, 1].map(|k| self.tossed(k, f));
        for h in self.hands.held.iter().flatten().filter(|h| Some(h.item) != busy && !sack(Some(h.item))) {
            let it = &s.stage.items[h.item];
            let kg = goods::weight(&s.stage.items, h.item);
            let want = match h.how {
                Hold::Arms => 1.0,
                _ if climbed => 0.0,
                // running, the arm swings again
                Hold::Front => 1.0 - 0.25 * (fast / 1.2).clamp(0.0, 1.0) - 0.40 * ((fast - 1.8) / 1.5).clamp(0.0, 1.0),
                // the arm goes on as recorded; the heavier the thing, the less it swings
                Hold::Side => ((kg - 0.8) / 9.0).clamp(0.0, 0.8),
                Hold::Hang => (0.55 + kg / 18.0).clamp(0.55, 0.92),
            };
            let (_, w) = self.rest(l, it, h);
            for (k, _) in &h.hands {
                let c = &mut self.hands.carry[*k];
                *c += (want - *c) * (1.0 - (-dt * 6.0).exp());
                if hand[*k].1 <= 0.0 {
                    let mut at = w[*k];
                    at.p += self_toss[*k];
                    hand[*k] = (at, c.max(smooth(self_toss[*k].length() / 0.12)), h.shape[*k], 1.0);
                    let mid = (l.joint("upperarm01", 0) + l.joint("upperarm01", 1)) * 0.5;
                    self.hands.kept[*k] = Some((At::new(mid, f).back().of(&at), h.shape[*k]));
                }
            }
        }
        if sack(busy) {
            // picking one up: where the hand is when it has it, for what follows
            for k in (0..2).filter(|k| hand[*k].1 > 0.0) {
                let mid = (l.joint("upperarm01", 0) + l.joint("upperarm01", 1)) * 0.5;
                self.hands.kept[k] = Some((At::new(mid, f).back().of(&hand[k].0), hand[k].2));
            }
        }
        for k in 0..2 {
            if self.hands.item(k).is_none() || sack(self.hands.item(k)) && self.hands.item(k) != busy {
                self.hands.carry[k] *= (-dt * 6.0).exp();
                if let (true, Some((at, shape))) = (hand[k].1 <= 0.0 && self.hands.carry[k] > 0.02, &self.hands.kept[k]) {
                    let mid = (l.joint("upperarm01", 0) + l.joint("upperarm01", 1)) * 0.5;
                    let c = self.hands.carry[k];
                    hand[k] = (At::new(mid, f).of(at), c, OPEN.mix(shape, c * c), c);
                }
            }
        }
    }
    // the free hands go out against what stands before them
    pub(super) fn shoving(&mut self, stage: &mut Stage, t0: Traits, place: Vec2, l: &Limbs, hand: &mut [(At, f32, Hand, f32); 2], dt: f32) {
        let Some(was) = self.hands.push else { return };
        let t = was + dt;
        let f = Quat::from_rotation_y(heading(l.turn("spine01")));
        let w = upto(t, 0.0, 0.10) * (1.0 - upto(t, 0.28, 0.58));
        let (a, open) = (self.size.arm, self.hands.open());
        if let Some(k) = self.hands.fist {
            // from beside the chin straight ahead, the fist turned down; the other one stays up
            let sgn = [1.0f32, -1.0][k];
            let p = l.joint("upperarm01", k) + f * Vec3::new(-sgn * 0.13, 0.04, a * (0.30 + 0.66 * thrust(t)));
            hand[k] = (At::new(p, l.hand(k, f * Vec3::new(-sgn * 0.06, 0.0, 1.0), f * Vec3::new(0.0, -1.0, 0.0))), w, bags::FIST, w);
        }
        for k in (0..2).filter(|k| open[*k] && self.hands.fist.is_none()) {
            let sgn = [1.0f32, -1.0][k];
            let p = l.joint("upperarm01", k) + f * Vec3::new(-sgn * 0.05, -0.10, a * (0.34 + 0.58 * thrust(t)));
            hand[k] = (At::new(p, l.hand(k, f * Vec3::new(-sgn * 0.12, 0.9, 0.34), f * Vec3::new(0.0, -0.2, 1.0))), w, OPEN, w);
        }
        if was < 0.15 && t >= 0.15 {
            let hard = open.iter().enumerate().filter(|o| *o.1).map(|(k, _)| t0.skill(k)).sum::<f32>() * 0.5;
            let f = v2(f * Vec3::Z);
            let newton = (520.0 + 95.0 * t0.strength) * hard;
            (self.hands.struck, self.hands.harm) = match self.hands.fist {
                Some(k) => (Some((300.0 + 60.0 * t0.strength) * t0.skill(k)), (0.10 + 0.02 * t0.strength) * t0.skill(k)),
                None => (Some(newton), 0.0),
            };
            // things in the way go as well
            for i in 0..stage.items.len() {
                let d = v2(stage.items[i].at) - place;
                let it = &stage.items[i];
                if it.loose() && d.length() < 1.05 && d.normalize_or_zero().dot(f) > 0.7 && it.at.y > self.high - 0.1 && it.at.y < self.high + 1.5 {
                    let v = (newton * 0.055 / goods::weight(&stage.items, i).max(0.5)).min(2.4);
                    let it = &mut stage.items[i];
                    (it.still, it.had, it.v) = (false, Had::Kept, it.v + v3(f * v, v * 0.25));
                }
            }
        }
        self.hands.push = (t < 0.58).then_some(t);
    }
    // the things follow the hands that hold them
    pub(super) fn follow(&mut self, stage: &mut Stage, place: Vec2, l: &Limbs, way: f32, busy: Option<usize>, dt: f32) {
        let f = Quat::from_rotation_y(heading(l.turn("spine01")));
        let me = At::new(v3(place, self.high), Quat::from_rotation_y(way));
        for h in self.hands.held.iter_mut().flatten() {
            if stage.items[h.item].kind.sack().is_some() {
                (stage.items[h.item].place, stage.items[h.item].still) = (Place::Hand, false);
                h.ease = None;
                continue;
            }
            let wrist = |k: usize| At::new(l.joint("wrist", k), l.held("wrist", k));
            let of = |(k, rel): &(usize, At)| wrist(*k).of(&rel.back());
            let it = &stage.items[h.item];
            let mut at = match h.how {
                Hold::Arms if h.hands.len() == 2 => of(&h.hands[0]).mix(&of(&h.hands[1]), 0.5),
                Hold::Hang => {
                    let mut a = Act::hung(it, h, &wrist(h.hands[0].0), f);
                    if busy == Some(h.item) {
                        // still on its way up: turned as it is
                        let place = it.kind.grip.map_or(Vec3::ZERO, |g| g.0);
                        a = At::new(a.p + a.q * place - it.rot * place, it.rot);
                    }
                    a
                }
                _ => of(&h.hands[0]),
            };
            if let Some((from, t)) = &mut h.ease {
                *t += dt;
                at = me.of(from).mix(&at, upto(*t, 0.0, 0.26));
                if *t > 0.26 {
                    h.ease = None;
                }
            }
            if h.how == Hold::Hang && busy != Some(h.item) {
                h.lie = (f.inverse() * at.q).normalize(); // (the same end stays in front)
            }
            let it = &mut stage.items[h.item];
            (it.at, it.rot, it.place, it.still) = (at.p, at.q.normalize(), Place::Hand, false);
        }
    }
    // what is near enough to be used, best first by distance and by where the camera looks
    pub(super) fn notice(&mut self, s: &Scene, l: &Limbs) {
        self.near = None;
        if self.busy() || self.hands.grab.is_some() || self.hands.pass.is_some() || (s.stage.world_mode && !self.hands.mine) {
            return;
        }
        let me = v2(l.hips());
        let see = self.cam.map_or(dir(l.way), |c| v2(c.1).normalize_or(dir(l.way)));
        let most = self.high + self.size.hip + self.size.trunk + self.size.arm + 0.12;
        let fast = s.mover.as_ref().map_or(0.0, |m| m.speed());
        let soon = 0.35 * fast;
        let on = if fast > 1.8 { self.keys } else { Vec2::ZERO };
        let score = |p: Vec3| {
            let d = v2(p) - me;
            let r = d.length();
            // (at a jog or a run nobody turns back for what lies behind them)
            if d.dot(on) < 0.0 && r > 0.35 {
                return f32::MAX;
            }
            // (the faster they go the sooner they see to it. What lies right by their feet they know of, also behind them)
            if r > 1.9 + soon * d.normalize_or_zero().dot(dir(l.way)).max(0.0) || p.y < self.high - 0.7 || p.y > most { f32::MAX } else { r + 0.9 * (r / 0.8).min(1.0) * (1.0 - d.normalize_or_zero().dot(see)) }
        };
        // in a house: what is in the same room, not what lies behind the wall
        let here = super::super::stores::room_of(s.place, self.high);
        let open = |i: usize| super::super::stores::open_to(&s.stage.items[i], here, s.place, self.high);
        // (farther off than that they were put there: nothing is heard of it)
        walked_from(&mut self.hands.at, open, |i| v2(s.stage.items[i].at).distance(s.place) < 4.0, &mut self.deeds);
        let mut all: Vec<(f32, Thing)> = s.stage.items.iter().enumerate().filter(|(_, i)| i.loose() && (i.home.is_none() || i.home == here)).map(|(k, i)| (score(grip_of(i)), Thing::Item(k))).collect();
        for (k, i) in s.stage.items.iter().enumerate().filter(|(_, i)| i.place == Place::Stands && v2(i.at).distance(me) < 3.0) {
            if super::super::stores::open_to(i, here, me, self.high) {
                let p = super::super::stores::front(i, me, self.high + 0.9).1;
                all.push((score(Vec3::new(p.x, p.y.max(self.high + 0.3), p.z)) + 0.30, Thing::Item(k)));
            }
        }
        if s.stage.world_mode {
            // what grew there: only when nothing better is at hand. What nobody could move is left out
            for d in s.stage.debris.iter().filter(|d| v2(d.pos).distance(me) < 1.9 + d.radius + soon) {
                let Some(i) = s.stage.as_item(d) else { continue };
                let heavy = goods::heft(i.kind.kg, i.shape.size(), false) > goods::Heft::Medium;
                if heavy && i.kind.kg > s.c.traits.both() && !goods::drags(&s.c.traits, i.kind.kg, 2) {
                    continue;
                }
                all.push((score(grip_of(&i)) + if heavy { 0.6 } else { 0.35 }, Thing::Grown(d.slot)));
            }
        } else if s.stage.door.angle.abs() < 0.35 {
            all.push((score(where_is(&s.stage, Thing::Door, me)), Thing::Door));
        }
        self.near = all.into_iter().filter(|a| a.0 < 2.3 + soon).min_by(|a, b| a.0.total_cmp(&b.0)).map(|a| a.1);
        if self.near.is_none() && s.stage.world_mode && self.hands.open().contains(&true) {
            self.near = self.firm(s, me, see).map(|f| Thing::Fixed(f.0));
        }
    }
}
// how heavy somebody's things are, for what shows it
pub fn load(s: &Scene) -> goods::Load {
    goods::load(&s.c.traits, &s.stage.items, s.act.hands.both(), s.hunger.level())
}
#[allow(dead_code)]
pub fn strong_hand(t: &Traits) -> &'static str {
    HAND[t.strong()]
}

#[cfg(test)]
#[path = "review.rs"]
mod review;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys_test::Try;
    // one thing alone, so far before them; they look at it
    fn lay(t: &mut Try, what: &str, ahead: f32, turned: f32) -> usize {
        let s = &mut t.sc;
        let (kind, shape, tint) = goods::ware(what).unwrap();
        let n = s.stage.items.len() as f32;
        let d = dir(s.mover.as_ref().unwrap().facing());
        let p = s.place + d * ahead + left(d) * if n > 0.0 { (n - 2.5) * 0.40 } else { 0.0 };
        let mut i = Item::new(kind, shape, v3(p, crate::world::terrain_h(p.x, p.y) + shape.half() + 0.02), tint);
        i.rot = Quat::from_rotation_y(turned);
        s.stage.items.push(i);
        s.stage.items.len() - 1
    }
    fn clear(t: &mut Try) {
        let s = &mut t.sc;
        s.act.fell(&mut s.stage, Vec3::ZERO);
        s.stage.afresh();
        s.act.hands = Hands { mine: true, ..Default::default() };
    }
    // how far the hands are from where they ought to hold it, as drawn; its lowest point over the ground
    fn fits(t: &Try) -> (f32, f32) {
        let s = &t.sc;
        let mut off = 0.0f32;
        let mut low = f32::MAX;
        for h in s.act.hands.held.iter().flatten() {
            let it = &s.stage.items[h.item];
            let (p, q) = it.shown;
            for (k, rel) in &h.hands {
                let w = s.pose.t[s.d.bone(["wrist.L", "wrist.R"][*k])];
                let want = if h.how == Hold::Hang {
                    // the fist is round the handle
                    let fist = rel.back().of(&At::new(it.kind.grip.unwrap().0, Quat::IDENTITY)).p;
                    (w + s.pose.r[s.d.bone(["wrist.L", "wrist.R"][*k])] * fist).distance(p + q * it.kind.grip.unwrap().0)
                } else {
                    w.distance(p + q * rel.p)
                };
                off = off.max(want);
            }
            low = low.min(p.y - half_along(it, q, Vec3::Y) - crate::world::terrain_h(p.x, p.z));
        }
        (off, low)
    }
    // the farthest neck and wrists were bent, each way, and when: whatever people cannot do themselves looks broken
    #[derive(Default)]
    struct Bent([(f32, f32); 9]);
    impl Bent {
        fn see(&mut self, t: &Try, at: f32) {
            let s = &t.sc;
            let l = Limbs::new(&s.rig, &s.d, &s.rest, super::twin(&s.pose), 0.0);
            for (k, v) in l.bends().iter().flat_map(|v| v.to_array()).enumerate() {
                if v.abs() > self.0[k].0.abs() { self.0[k] = (v, at); }
            }
        }
        fn fine(&self) -> bool {
            self.0.iter().zip([60.0f32, 70.0, 36.0, 74.0, 36.0, 88.0, 74.0, 36.0, 88.0]).all(|(b, most)| b.0.abs() < most)
        }
        fn say(&self) -> String {
            let n = |k: usize| format!("{:.0}@{:.2}", self.0[k].0, self.0[k].1);
            format!("neck {} {} {}, left wrist {} {} {}, right {} {} {}", n(0), n(1), n(2), n(3), n(4), n(5), n(6), n(7), n(8))
        }
    }
    fn go(t: &mut Try, to: Vec2, gait: usize, secs: f32) -> (f32, f32) {
        let mut worst = (0.0f32, f32::MAX);
        for _ in 0..(secs * 10.0) as usize {
            t.go(to, None, gait, 0.1);
            let f = fits(t);
            worst = (worst.0.max(f.0), worst.1.min(f.1));
        }
        worst
    }
    #[test]
    fn hands_take_and_put() {
        needs!(Assets);
        let mut t = Try::new();
        for what in ["Tin of beans", "Water bottle", "Torch", "Hand axe", "Crowbar", "Toolbox", "Sling", "Backpack", "Duffle", "Crate", "Generator"] {
            for turned in [0.3, 1.4] {
                clear(&mut t);
                t.begin(what);
                let i = lay(&mut t, what, 0.9, turned);
                t.go(Vec2::ZERO, None, 1, 0.4);
                let said = hint(&t.sc);
                use_it(&mut t.sc, None);
                let t0 = t.t;
                while t.t < t0 + 7.0 && (t.sc.act.busy() || t.t < t0 + 0.1) {
                    t.go(Vec2::ZERO, None, 1, 0.05);
                }
                let took = t.t - t0;
                let a = go(&mut t, Vec2::ZERO, 1, 0.8);
                let pops = t.pops.len();
                let w = go(&mut t, Vec2::Y, 0, 2.0);
                let r = go(&mut t, Vec2::Y, 2, 2.5);
                let fast = t.sc.mover.as_ref().unwrap().speed();
                let held: Vec<String> = t.sc.act.hands.held.iter().flatten().map(|h| format!("{:?} {:?}", h.how, h.hands.iter().map(|x| x.0).collect::<Vec<_>>())).collect();
                go(&mut t, Vec2::ZERO, 1, 1.5);
                let (wrong, p1) = (t.sc.stage.items[i].place != Place::Hand, t.pops.len());
                drop_it(&mut t.sc);
                let t1 = t.t;
                while t.t < t1 + 7.0 && (t.sc.act.busy() || t.t < t1 + 0.1) {
                    t.go(Vec2::ZERO, None, 1, 0.05);
                }
                let put = t.t - t1;
                t.go(Vec2::ZERO, None, 1, 1.0);
                let it = &t.sc.stage.items[i];
                let over = it.at.y - half_along(it, it.rot, Vec3::Y) - crate::world::terrain_h(it.at.x, it.at.z);
                println!("RESULT {what:<13} {turned:.1} | {} | {held:?} took {took:.1} s, hands off by {:.0} mm standing {:.0} walking {:.0} running at {fast:.1} m/s, lowest {:.2} {:.2} m | put {put:.1} s, {:?}, {:.0} mm over the ground, {:.1} m away, speed {:.2} | pops {} {} {}{}", said.map_or("no hint".into(), |h| format!("{} {} {}", h.0, h.1, h.2)), a.0 * 1000.0, w.0 * 1000.0, r.0 * 1000.0, w.1, r.1, it.place, over * 1000.0, v2(it.at).distance(t.sc.place), it.v.length(), pops, p1 - pops, t.pops.len() - p1, if wrong { "  NOT TAKEN" } else { "" });
                t.end();
                for l in t.sc.act.log.drain(..) { println!("   log {l}"); }
                if !t.sc.act.said.is_empty() { println!("   said {}", std::mem::take(&mut t.sc.act.said)); }
            }
        }
    }
    // E pressed while they walk, jog or run, with the thing ahead, off to a side, on the ground or on a table: they take it without
    // stopping and without having to aim, the hand is there when it closes, and they go on the way they were going
    #[test]
    fn hands_on_the_move() {
        needs!(Assets);
        let mut t = Try::new();
        let mut bad = vec![];
        let say = std::env::var("SAY").ok();
        for place in ["ground", "table"] {
            for what in ["Tin of beans", "Water bottle", "Hand axe", "Torch"] {
                for gait in 0..3 {
                    for aside in [0.0f32, 0.35, -0.35, 0.8, -0.8] {
                        if place == "table" && aside.abs() < 0.7 { continue; }
                        let me = format!("{what} {place} {gait} {aside}");
                        if say.as_ref().is_some_and(|q| *q != me) { continue; }
                        clear(&mut t);
                        t.sc.stage = Default::default();
                        t.sc.stage.on = true;
                        t.sc.stage.items.clear();
                        t.sc.stage.blocks.clear();
                        t.sc.act.hands = Hands { mine: true, ..Default::default() };
                        t.sc.stage.world_mode = place == "ground";
                        let at = if place == "ground" { t.spot } else { Vec2::new(0.0, -8.0) };
                        if place == "ground" { t.sc.place_world(at, 0.0) } else { t.sc.place_world_on(at, 0.0, 0.0) }
                        t.fresh();
                        t.go(Vec2::ZERO, None, 1, 0.3);
                        t.go(Vec2::Y, None, gait, 1.6);
                        let from = t.sc.place;
                        let ahead = [1.2f32, 1.7, 2.6][gait];
                        let p = from + Vec2::Y * ahead + Vec2::X * aside;
                        let i = lay(&mut t, what, 1.0, 0.7);
                        let half = t.sc.stage.items[i].shape.half();
                        let mut y = crate::world::terrain_h(p.x, p.y) + half + 0.01;
                        if place == "table" {
                            y = 0.76 + half + 0.01;
                            let (a, b) = if aside > 0.0 { (0.55, 1.35) } else { (-1.35, -0.55) };
                            t.sc.stage.blocks.push(super::super::super::stage::Block { lo: Vec3::new(from.x + a, 0.0, p.y - 0.6), hi: Vec3::new(from.x + b, 0.76, p.y + 0.6), tint: [0.3; 3] });
                        }
                        t.sc.stage.items[i].at = v3(p, y);
                        t.sc.act.log.clear();
                        t.pops.clear();
                        let before = t.sc.mover.as_ref().unwrap().speed();
                        let (mut pressed, mut got, mut slow, mut least, mut off, mut free, mut jump) = (false, None::<f32>, 0.0f32, f32::MAX, 0.0f32, None::<f32>, 0.0f32);
                        let mut was: Option<Vec3> = None;
                        let mut bent = Bent::default();
                        for k in 0..270 {
                            let near = v2(t.sc.stage.items[i].at).distance(t.sc.place) < 1.75;
                            if !pressed && near {
                                pressed = true;
                                use_it(&mut t.sc, None);
                            }
                            t.go(Vec2::Y, None, gait, 1.0 / 60.0);
                            let clock = k as f32 / 60.0;
                            if pressed && free.is_none() { bent.see(&t, clock - got.unwrap_or(0.0)); }
                            let v = t.sc.mover.as_ref().unwrap().speed();
                            let done = free.is_some_and(|f| clock > f + 0.5);
                            if pressed && !done {
                                least = least.min(v);
                                if v < before.min(1.5) * 0.6 { slow += 1.0 / 60.0; }
                            }
                            let shown = t.sc.stage.items[i].at - t.sc.world_hips();
                            if let Some(w) = was { if pressed && got.is_some() { jump = jump.max((shown - w).length() * 60.0); } }
                            was = Some(shown);
                            if t.sc.act.hands.slot(i).is_some() {
                                if got.is_none() { got = Some(clock); }
                                off = off.max(fits(&t).0);
                                if free.is_none() && !t.sc.act.busy() { free = Some(clock); }
                                if free.is_some_and(|f| clock > f + 0.6) { break; }
                            }
                            if say.is_some() { println!("  {clock:.2} v {v:.1} way {:.0} item {:.2?} {} {}", t.sc.mover.as_ref().unwrap().facing().to_degrees(), shown, t.sc.act.name(), t.sc.world_trace().clip); }
                        }
                        let pop = t.pops.iter().map(|p| p.1).fold(0.0f32, f32::max);
                        let way = t.sc.mover.as_ref().unwrap().velocity();
                        let ok = got.is_some() && slow < 0.05 && off < 0.03 && jump < 9.0 && pop < 12.0 && way.normalize_or_zero().y > 0.95 && bent.fine();
                        println!("{} {me}: {before:.1} m/s, in hand after {:.2} s, free after {:.2} s, slowest {least:.1}, too slow for {slow:.2} s, hand off by {:.0} mm, thing at most {jump:.1} m/s, pops {pop:.0}, way {way:.1?} | {} {}", if ok { "  " } else { "!!" }, got.unwrap_or(f32::NAN), free.unwrap_or(f32::NAN), off * 1000.0, t.sc.act.log.join(" | "), std::mem::take(&mut t.sc.act.said));
                        if !ok || say.is_some() { t.pops.iter().take(5).for_each(|p| println!("        {:.2} s {:.0} m/s {}", p.0, p.1, p.2)); }
                        println!("      bent: {}", bent.say());
                        if !ok { bad.push(me); }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} are not right: {}", bad.len(), bad.join("; "));
    }
    // Nobody has to stand just so: whatever is within reach is taken from there, from any side. Two things in a row are taken without a pause,
    // and looking round meanwhile does not call it off
    #[test]
    fn hands_from_anywhere() {
        needs!(Assets);
        let mut t = Try::new();
        let mut bad = vec![];
        for what in ["Tin of beans", "Hand axe"] {
            for (far, deg) in [(0.45f32, 0.0f32), (0.45, 60.0), (0.45, -60.0), (0.60, 110.0), (0.60, 180.0), (0.15, 0.0), (1.1, 30.0)] {
                clear(&mut t);
                t.begin("");
                let i = lay(&mut t, what, 1.0, 0.4);
                let p = t.sc.place + dir(t.sc.mover.as_ref().unwrap().facing() + deg.to_radians()) * far;
                t.sc.stage.items[i].at = v3(p, crate::world::terrain_h(p.x, p.y) + t.sc.stage.items[i].shape.half() + 0.01);
                t.go(Vec2::ZERO, None, 1, 0.3);
                t.pops.clear();
                let (from, t0) = (t.sc.place, t.t);
                use_it(&mut t.sc, None);
                let mut got = None;
                let mut bent = Bent::default();
                while t.t < t0 + 6.0 && (got.is_none() || t.sc.act.busy()) {
                    t.go(Vec2::ZERO, None, 1, 1.0 / 60.0);
                    bent.see(&t, t.t - t0);
                    if got.is_none() && t.sc.act.hands.slot(i).is_some() { got = Some(t.t - t0); }
                }
                let (off, pop) = (fits(&t).0, t.pops.iter().map(|p| p.1).fold(0.0f32, f32::max));
                let ok = got.is_some_and(|g| g < 1.9 + far) && off < 0.03 && pop < 12.0 && bent.fine();
                println!("{} {what} {far:.2} m off at {deg:4}: in hand after {:.2} s, done after {:.2} s, went {:.2} m, hand off by {:.0} mm, pops {pop:.0} | {}", if ok { "  " } else { "!!" }, got.unwrap_or(f32::NAN), t.t - t0, t.sc.place.distance(from), off * 1000.0, t.sc.act.log.join(" | "));
                println!("      bent: {}", bent.say());
                t.sc.act.log.clear();
                if !ok { bad.push(format!("{what} {far} {deg}")); }
            }
        }
        for gait in 0..3 {
            for apart in [0.7f32, 1.5, 3.0] {
                clear(&mut t);
                t.begin("");
                t.go(Vec2::Y, None, gait, 1.6);
                let from = t.sc.place;
                let two = [(0.3f32, 1.5 + gait as f32 * 0.6), (-0.3, 1.5 + gait as f32 * 0.6 + apart)].map(|(x, y)| {
                    let i = lay(&mut t, "Tin of beans", 1.0, 0.4);
                    let p = from + Vec2::new(x, y);
                    t.sc.stage.items[i].at = v3(p, crate::world::terrain_h(p.x, p.y) + t.sc.stage.items[i].shape.half() + 0.01);
                    i
                });
                t.sc.act.log.clear();
                let mut least = f32::MAX;
                for k in 0..260 {
                    // (E again and again, as people do, and they look round while it is under way)
                    if k % 9 == 0 { use_it(&mut t.sc, None); }
                    let a = if (20..50).contains(&k) { 0.5f32 } else { 0.0 };
                    t.go(Vec2::new(a.sin(), a.cos()), None, gait, 1.0 / 60.0);
                    if two.iter().all(|i| t.sc.act.hands.slot(*i).is_some()) { break; }
                    least = least.min(t.sc.mover.as_ref().unwrap().speed());
                }
                let n = two.iter().filter(|i| t.sc.act.hands.slot(**i).is_some()).count();
                let ok = least > 0.7 && (n == 2 || gait > 0 && apart < 2.0 && n == 1);
                println!("{} two in a row, {apart} m apart, {}: {n} taken, slowest {least:.1} m/s | {}", if ok { "  " } else { "!!" }, ["walk", "jog", "run"][gait], t.sc.act.log.join(" | "));
                if !ok { bad.push(format!("two {apart} {gait}")); }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("; "));
    }
    #[test]
    fn hands_shut_what_they_leave() {
        let mut d = Deeds::default();
        let (mut at, mut seen) = (Some(3), 0);
        walked_from(&mut at, |_| true, |_| true, &mut d);
        assert!(at == Some(3) && d.since(&mut seen).count() == 0);
        walked_from(&mut at, |_| false, |_| true, &mut d);
        walked_from(&mut at, |_| false, |_| true, &mut d);
        assert!(at.is_none() && d.since(&mut seen).eq([Deed::Shut]), "once");
        at = Some(3);
        walked_from(&mut at, |_| false, |_| false, &mut d);
        assert!(at.is_none() && d.since(&mut seen).count() == 0, "put down elsewhere");
    }
    // taking a thing, putting it down and shoving are each noted once, for sound.rs
    #[test]
    fn hands_are_heard() {
        needs!(Assets);
        let mut t = Try::new();
        clear(&mut t);
        t.begin("heard");
        let i = lay(&mut t, "Tin of beans", 0.9, 0.0);
        let kg = t.sc.stage.items[i].kind.kg;
        t.go(Vec2::ZERO, None, 1, 0.4);
        let mut seen = 0;
        t.sc.act.deeds.since(&mut seen).count();
        let mut after = |t: &mut Try| {
            t.go(Vec2::ZERO, None, 1, 7.0);
            t.sc.act.deeds.since(&mut seen).collect::<Vec<_>>()
        };
        use_it(&mut t.sc, None);
        assert_eq!(after(&mut t), [Deed::Take(kg)]);
        drop_it(&mut t.sc);
        assert_eq!(after(&mut t), [Deed::Set(kg)]);
        assert!(shove(&mut t.sc));
        assert_eq!(after(&mut t), [Deed::Shove]);
        t.end();
    }
    #[test]
    fn hands_shove() {
        needs!(Assets);
        let mut t = Try::new();
        for (what, ahead) in [("Crate", 0.8), ("Generator", 0.8), ("Hand axe", 0.6)] {
            clear(&mut t);
            t.begin(what);
            let i = lay(&mut t, what, ahead, 0.0);
            t.go(Vec2::ZERO, None, 1, 0.6);
            if what == "Hand axe" {
                use_it(&mut t.sc, None);
                t.go(Vec2::ZERO, None, 1, 3.0);
            }
            let was = t.sc.stage.items[i].at;
            let ok = shove(&mut t.sc);
            let (mut hit, mut far) = (None, 0.0f32);
            for _ in 0..70 {
                t.go(Vec2::ZERO, None, 1, 1.0 / 60.0);
                hit = t.sc.act.hands.struck.take().or(hit);
                let s = &t.sc;
                let p = s.pose.t[s.d.bone("wrist.R")] - s.pose.t[s.d.bone("upperarm01.R")];
                far = far.max(p.length());
            }
            println!("RESULT shove {what}: {ok}, hit {hit:?} N, arm out {far:.2} m, it went {:.2} m, said {:?}", was.distance(t.sc.stage.items[i].at), t.sc.act.said);
            assert!(ok && hit.is_some());
            t.end();
        }
    }
    // in the fighting stance it is a blow: one fist after the other goes straight ahead, at the height of chest and chin, and comes back. It does harm
    #[test]
    fn hands_strike() {
        needs!(Assets);
        let mut t = Try::new();
        clear(&mut t);
        t.begin("strikes");
        t.sc.world_guard(true);
        t.go(Vec2::ZERO, None, 1, 1.5);
        let mut were = vec![];
        for _ in 0..3 {
            assert!(shove(&mut t.sc) && t.sc.act.hands.strikes());
            let k = t.sc.act.hands.fist.unwrap();
            let (mut far, mut side, mut high, mut struck) = (0.0f32, 0.0, 0.0, None);
            for _ in 0..60 {
                t.go(Vec2::ZERO, None, 1, 1.0 / 60.0);
                let s = &t.sc;
                struck = s.act.hands.struck.map(|n| (n, s.act.hands.harm)).or(struck);
                let at = |b: &str| s.pose.t[s.d.bone(b)];
                let ahead = Quat::from_rotation_y(s.world_facing());
                let d = ahead.inverse() * (at(["wrist.L", "wrist.R"][k]) - at("spine01"));
                if d.z > far {
                    (far, side) = (d.z, d.x);
                    high = (at(["wrist.L", "wrist.R"][k]).y - at("root").y) / (at("head").y - at("root").y);
                }
            }
            println!("RESULT blow with hand {k}: {struck:?} (N, harm), {far:.2} m ahead of the chest, {side:+.2} m to the left, at {high:.2} of the way from hips to head");
            assert!(far > 0.45 && side.abs() < 0.20 && (0.6..1.1).contains(&high));
            assert!(struck.is_some_and(|(n, harm)| n > 300.0 && (0.1..0.3).contains(&harm)) && !t.sc.act.hands.strikes());
            were.push(k);
        }
        assert!(were[0] != were[1] && were[0] == were[2], "always the same hand: {were:?}");
        // hands down again: pushing hurts nobody
        t.sc.world_guard(false);
        t.go(Vec2::ZERO, None, 1, 1.0);
        assert!(shove(&mut t.sc) && !t.sc.act.hands.strikes());
        t.end();
    }
    // a tin is eaten from the ground, from the hand and out of the bag: it is gone, and they are less hungry. Then they starve
    #[test]
    fn hands_eat() {
        needs!(Assets);
        use crate::hunger::{Hunger, Level, LAST};
        let mut t = Try::new();
        for from in ["ground", "hand", "bag"] {
            clear(&mut t);
            t.begin(&format!("eats from the {from}"));
            let tin = lay(&mut t, "Tin of beans", 0.8, 0.0);
            match from {
                "hand" => put_back(&mut t.sc, tin, &[1]),
                "bag" => {
                    let pack = lay(&mut t, "Backpack", 0.8, 0.0);
                    put_back(&mut t.sc, pack, &[]);
                    t.sc.stage.items[tin].place = Place::In(pack);
                }
                _ => {}
            }
            t.sc.hunger = Hunger { kcal: crate::hunger::FULL, starved: 0.0 };
            assert!(may(&t.sc, Thing::Item(tin), To::Eat).is_err(), "nobody eats who is full");
            t.sc.hunger = Hunger { kcal: 0.0, starved: 10.0 };
            order(&mut t.sc, Thing::Item(tin), To::Eat).unwrap();
            t.go(Vec2::ZERO, None, 1, 1.0);
            assert_eq!(t.sc.hunger.kcal, 0.0, "it takes a moment");
            t.go(Vec2::ZERO, None, 1, 8.0);
            let s = &t.sc;
            println!("RESULT from the {from}: {:?}, said {:?}", s.hunger, s.act.said);
            assert!(s.stage.items[tin].place == Place::Gone && s.hunger.kcal > 0.0 && s.act.hands.idle() && s.act.hands.item(1).is_none());
            t.end();
        }
        // no running for who starves
        clear(&mut t);
        let mut fast = |t: &mut Try, kcal: f32| {
            t.begin("runs");
            t.sc.hunger = Hunger { kcal, starved: 0.0 };
            t.go(Vec2::Y, None, 2, 3.0);
            (t.sc.mover.as_ref().unwrap().speed(), t.sc.world_runs())
        };
        let (fed, hungry, starving) = (fast(&mut t, 2000.0), fast(&mut t, 300.0), fast(&mut t, 0.0));
        println!("RESULT m/s: fed {fed:.2?}, hungry {hungry:.2?}, starving {starving:.2?}");
        assert!(fed.0 > hungry.0 && hungry.0 > starving.0 && fed.1 && hungry.1 && !starving.1);
        // the dead lie down and stay there, whatever is pressed
        t.begin("dies");
        t.sc.hunger = Hunger { kcal: 0.0, starved: LAST };
        assert_eq!(t.sc.hunger.level(), Level::Dead);
        for _ in 0..10 {
            let _ = t.sc.world_death(1);
            t.go(Vec2::Y, None, 2, 0.5);
        }
        t.sc.world_jump();
        t.go(Vec2::Y, None, 1, 3.0);
        println!("RESULT dead: hips {:.2} m", t.hips());
        assert!(t.hips() < 0.5 && t.sc.mover.as_ref().unwrap().down());
    }
    // what lies anywhere around them is walked up to and taken
    #[test]
    fn hands_all_around() {
        needs!(Assets);
        let mut t = Try::new();
        let mut bad = 0;
        for (far, n) in [(0.7, 8), (1.2, 8), (1.8, 6)] {
            for k in 0..n {
                let a = k as f32 / n as f32 * 2.0 * PI;
                clear(&mut t);
                t.begin("");
                t.go(Vec2::ZERO, None, 1, 0.3);
                let i = lay(&mut t, "Tin of beans", 0.0, 0.0);
                let p = t.sc.place + dir(t.sc.mover.as_ref().unwrap().facing() + a) * far;
                t.sc.stage.items[i].at = v3(p, crate::world::terrain_h(p.x, p.y) + 0.07);
                let t0 = t.t;
                let o = order(&mut t.sc, Thing::Item(i), To::Hand(1));
                while t.t < t0 + 6.0 && (t.sc.act.busy() || !t.sc.act.hands.idle() || t.t < t0 + 0.1) { t.go(Vec2::ZERO, None, 1, 0.05); }
                let ok = t.sc.act.hands.item(1) == Some(i);
                bad += !ok as i32;
                println!("RESULT {far:.1} m at {:.0} degrees: {} in {:.1} s {o:?} {:?}", a.to_degrees(), if ok { "taken" } else { "NOT TAKEN" }, t.t - t0, t.sc.act.said);
                if !ok { for l in &t.sc.act.log { println!("   log {l}"); } }
                t.sc.act.log.clear();
                t.end();
            }
        }
        assert!(bad == 0, "{bad} not taken");
    }
    // the real bags: from the ground into a hand, into the other one, on the back, two of them changing places, looked through, put down.
    // Nothing of it may jump, neither the bag nor an arm
    #[test]
    fn hands_sacks() {
        needs!(Assets);
        let mut t = Try::new();
        clear(&mut t);
        t.begin("bags");
        let duffle = lay(&mut t, "Duffle", 0.8, 0.5);
        let pack = lay(&mut t, "Backpack", 1.0, 1.2);
        let tin = lay(&mut t, "Tin of beans", 0.9, 0.0);
        t.sc.stage.items[tin].place = Place::In(duffle);
        t.go(Vec2::ZERO, None, 1, 0.4);
        let mut worst: Vec<String> = vec![];
        let mut was: [Option<(Vec3, Quat)>; 2] = [None; 2];
        let mut seen = |t: &mut Try, secs: f32, what: &str, busy: bool, go: Vec2| {
            let (t0, mut top, mut said) = (t.t, [(0.0f32, 0.0f32); 2], String::new());
            let wall = std::time::Instant::now();
            let mut n = 0;
            while t.t < t0 + secs && (!busy || t.t < t0 + 0.1 || t.sc.act.busy() || !t.sc.act.hands.idle() || t.sc.bags.moving() || t.sc.bags.digging()) {
                let (p0, n0) = (t.pops.len(), t.sc.act.name());
                let w = |t: &Try| { let j = |n: &str| t.sc.pose.t[t.sc.d.bone(n)] - t.sc.world_hips(); [j("wrist.L"), j("wrist.R"), j("lowerarm01.R")] };
                let a = w(t);
                t.go(go, None, 1, 1.0 / 60.0);
                n += 1;
                if t.pops.len() > p0 { println!("   POP {what} {:.2} s {n0} > {}: left {:.2?} > {:.2?}, right {:.2?} > {:.2?}, elbow {:.2?} > {:.2?}", t.t - t0, t.sc.act.name(), a[0], w(t)[0], a[1], w(t)[1], a[2], w(t)[2]); }
                for (k, i) in [duffle, pack].into_iter().enumerate() {
                    let it = &t.sc.stage.items[i];
                    let now = it.kind.sack().and_then(|k| t.sc.bags.pose(k)).unwrap_or((it.at, it.rot));
                    if let Some(w) = was[k] {
                        let d = now.0.distance(w.0);
                        if d > top[k].0 { top[k] = (d, t.t - t0); }
                        if d > 0.13 { println!("   HOP {what} {:.2} s {} {:?}: {:.2?} {:.2?} > {:.2?} {:.2?}, {}", t.t - t0, it.kind.name, it.place, w.0 - t.sc.world_hips(), w.1.to_scaled_axis(), now.0 - t.sc.world_hips(), now.1.to_scaled_axis(), t.sc.act.name()); }
                    }
                    was[k] = Some(now);
                }
                if !t.sc.act.said.is_empty() { said = std::mem::take(&mut t.sc.act.said); }
            }
            let on: Vec<String> = t.sc.bags.on.iter().map(|b| b.as_ref().map_or("-".into(), |b| b.kind.name().to_string())).collect();
            let per = wall.elapsed().as_secs_f32() * 1000.0 / n as f32;
            println!("RESULT {what:<34} {:.1} s, left/right/back {on:?}, hands {:?}; most in one picture: duffle {:.0} mm at {:.2} s, backpack {:.0} mm at {:.2} s; {per:.2} ms a step; said {said:?}; pops {}", t.t - t0, [0, 1].map(|k| t.sc.act.hands.item(k).map(|i| t.sc.stage.items[i].kind.name)), top[0].0 * 1000.0, top[0].1, top[1].0 * 1000.0, top[1].1, t.pops.len());
            for p in t.pops.drain(..) { worst.push(format!("{what}: {:.2} s {:.0} m/s {}", p.0 - t0, p.1, p.2)); }
            let far = top[0].0.max(top[1].0);
            if far > 0.13 { worst.push(format!("{what}: a bag jumps {far:.2} m")); }
        };
        let ask = |t: &mut Try, i: usize, to: To| { let name = t.sc.stage.items[i].kind.name; println!("ask {name} {to:?}: {:?}", order(&mut t.sc, Thing::Item(i), to)) };
        seen(&mut t, 0.5, "nothing", false, Vec2::ZERO);
        ask(&mut t, duffle, To::Hand(0)); seen(&mut t, 7.0, "duffle left", true, Vec2::ZERO);
        seen(&mut t, 3.0, "runs with it", false, Vec2::Y);
        seen(&mut t, 1.5, "stops", false, Vec2::ZERO);
        swap_it(&mut t.sc); seen(&mut t, 2.0, "into the other hand", false, Vec2::ZERO);
        ask(&mut t, duffle, To::Back); seen(&mut t, 5.0, "on the back", true, Vec2::ZERO);
        { let p = t.sc.place + dir(t.sc.mover.as_ref().unwrap().facing()) * 0.8; t.sc.stage.items[pack].at = v3(p, crate::world::terrain_h(p.x, p.y) + 0.24); t.sc.stage.items[pack].v = Vec3::Y * 0.01; }
        seen(&mut t, 0.5, "(the backpack is put before them)", false, Vec2::ZERO);
        worst_clear(&mut t);
        ask(&mut t, pack, To::Hand(1)); seen(&mut t, 7.0, "backpack right", true, Vec2::ZERO);
        ask(&mut t, pack, To::Back); seen(&mut t, 15.0, "they change places", true, Vec2::ZERO);
        println!("ask look: {:?}", search(&mut t.sc)); seen(&mut t, 30.0, "looks through the one in the hand", true, Vec2::ZERO);
        println!("ask tin: {:?}", order(&mut t.sc, Thing::Item(tin), To::Hand(1))); seen(&mut t, 12.0, "tin out of it", true, Vec2::ZERO);
        println!("ask look at the back with a full hand: {:?}", order(&mut t.sc, Thing::Item(pack), To::Open));
        drop_it(&mut t.sc); seen(&mut t, 12.0, "puts one down", true, Vec2::ZERO);
        drop_it(&mut t.sc); seen(&mut t, 12.0, "puts the other down", true, Vec2::ZERO);
        println!("ask look at the back: {:?}", order(&mut t.sc, Thing::Item(pack), To::Open)); seen(&mut t, 30.0, "looks through the one on the back", true, Vec2::ZERO);
        ask(&mut t, pack, To::Hand(1)); seen(&mut t, 2.5, "into the hand", false, Vec2::ZERO);
        println!("ask look in the hand: {:?}", order(&mut t.sc, Thing::Item(pack), To::Open)); seen(&mut t, 30.0, "looks through it in the hand", true, Vec2::ZERO);
        ask(&mut t, pack, To::Back); seen(&mut t, 2.5, "back on the back", false, Vec2::ZERO);
        ask(&mut t, pack, To::Ground); seen(&mut t, 15.0, "off the back, on the ground", true, Vec2::ZERO);
        seen(&mut t, 1.0, "rests", false, Vec2::ZERO);
        for l in &t.sc.act.log { println!("   log {l}"); }
        drop(seen);
        for w in &worst { println!("WORST {w}"); }
        let s = &t.sc;
        assert!(s.stage.items[pack].loose() && s.stage.items[duffle].loose() && s.stage.items[tin].loose());
        assert!(!worst.iter().any(|w| w.contains("knee") || w.contains("foot")), "a leg jumps");
    }
    // what the hands hold may change while they are on their way to something: nothing gets lost by it
    #[test]
    fn hands_change_on_the_way() {
        if !std::path::Path::new("assets/humans").is_dir() {
            return println!("SKIPPED: no assets/humans/");
        }
        for case in ["swap on the way to it", "swap and at once reach", "swap on the way to put it down"] {
            let mut t = Try::new();
            clear(&mut t);
            let a = lay(&mut t, "Torch", 0.6, 0.0);
            let b = lay(&mut t, "Crowbar", 1.8, 0.0);
            t.go(Vec2::ZERO, None, 1, 0.5);
            order(&mut t.sc, Thing::Item(a), To::Hand(0)).unwrap();
            t.go(Vec2::ZERO, None, 1, 6.0);
            assert!(t.sc.act.hands.item(0) == Some(a), "{case}: the torch is not in the left hand");
            match case {
                "swap on the way to it" => { use_it(&mut t.sc, Some("Crowbar")); t.go(Vec2::ZERO, None, 1, 0.1); swap_it(&mut t.sc); }
                "swap and at once reach" => { swap_it(&mut t.sc); use_it(&mut t.sc, Some("Crowbar")); }
                _ => { order(&mut t.sc, Thing::Item(a), To::Ground).unwrap(); t.go(Vec2::ZERO, None, 1, 0.1); swap_it(&mut t.sc); }
            }
            t.go(Vec2::ZERO, None, 1, 10.0);
            let held: Vec<usize> = [0, 1].iter().filter_map(|k| t.sc.act.hands.item(*k)).collect();
            println!("RESULT {case}: holds {held:?}, torch {:?}, crowbar {:?}", t.sc.stage.items[a].place, t.sc.stage.items[b].place);
            for i in [a, b] {
                assert_eq!(t.sc.stage.items[i].place == Place::Hand, held.contains(&i), "{case}: {} is lost", t.sc.stage.items[i].kind.name);
            }
        }
    }
    // strength and the better hand are kept with the person
    #[test]
    fn hands_traits_kept() {
        needs!(Assets);
        let mut t = Try::new();
        t.sc.c.traits = Traits { strength: 7.5, left: true };
        let saved = t.sc.text();
        t.sc.c.traits = Traits::default();
        t.sc.read(&saved);
        println!("RESULT traits after saving and loading: {:?}", t.sc.c.traits);
        assert!(t.sc.c.traits == Traits { strength: 7.5, left: true });
    }
    // a sling comes off over the hand it was put on with and goes on to the other one: the hands have to know where it is meanwhile
    #[test]
    fn hands_bag_off_the_back() {
        if !std::path::Path::new("assets/humans").is_dir() {
            return println!("SKIPPED: no assets/humans/");
        }
        let mut t = Try::new();
        clear(&mut t);
        let bag = lay(&mut t, "Sling", 0.7, 0.0);
        let bar = lay(&mut t, "Crowbar", 1.6, 0.0);
        t.go(Vec2::ZERO, None, 1, 0.5);
        order(&mut t.sc, Thing::Item(bag), To::Hand(1)).unwrap();
        t.go(Vec2::ZERO, None, 1, 8.0);
        order(&mut t.sc, Thing::Item(bag), To::Back).unwrap();
        t.go(Vec2::ZERO, None, 1, 8.0);
        assert!(t.sc.stage.items[bag].place == Place::Back, "the sling is not on their back: {:?}", t.sc.stage.items[bag].place);
        use_it(&mut t.sc, Some("Sling"));
        t.go(Vec2::ZERO, None, 1, 10.0);
        println!("RESULT the sling is off: {:?}, noted {:?}", t.sc.bags.places(), t.sc.act.hands.held.each_ref().map(|h| h.as_ref().map(|h| h.hands[0].0)));
        use_it(&mut t.sc, Some("Crowbar"));
        t.go(Vec2::ZERO, None, 1, 8.0);
        let held: Vec<usize> = [0, 1].iter().filter_map(|k| t.sc.act.hands.item(*k)).collect();
        println!("RESULT holds {held:?}, bags {:?}, sling {:?}, crowbar {:?}", t.sc.bags.places(), t.sc.stage.items[bag].place, t.sc.stage.items[bar].place);
        for i in [bag, bar] {
            assert_eq!(t.sc.stage.items[i].place == Place::Hand, held.contains(&i), "{} is lost", t.sc.stage.items[i].kind.name);
        }
    }
    // the strap may come off over a hand that has something: that stays in it
    #[test]
    fn hands_bag_off_past_a_full_hand() {
        if !std::path::Path::new("assets/humans").is_dir() {
            return println!("SKIPPED: no assets/humans/");
        }
        for (on, full) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            let mut t = Try::new();
            clear(&mut t);
            let bag = lay(&mut t, "Sling", 0.7, 0.0);
            let torch = lay(&mut t, "Torch", 1.6, 0.0);
            t.go(Vec2::ZERO, None, 1, 0.5);
            for (i, to) in [(bag, To::Hand(on)), (bag, To::Back), (torch, To::Hand(full))] {
                order(&mut t.sc, Thing::Item(i), to).unwrap();
                t.go(Vec2::ZERO, None, 1, 8.0);
            }
            assert!(t.sc.stage.items[bag].place == Place::Back && t.sc.act.hands.item(full) == Some(torch));
            use_it(&mut t.sc, Some("Sling"));
            t.go(Vec2::ZERO, None, 1, 10.0);
            assert_eq!((t.sc.act.hands.item(full), t.sc.act.hands.item(1 - full)), (Some(torch), Some(bag)), "put on with {on}, the torch in {full}");
        }
    }
    fn worst_clear(t: &mut Try) {
        t.pops.clear();
    }
    #[test]
    fn hands_twitch() {
        needs!(Assets);
        let mut t = Try::new();
        for (what, turned) in [("Torch", 1.4), ("Hand axe", 0.3), ("Crowbar", 1.4)] {
            clear(&mut t);
            t.begin(what);
            lay(&mut t, what, 0.9, turned);
            t.go(Vec2::ZERO, None, 1, 0.4);
            use_it(&mut t.sc, None);
            let mut was = Vec3::ZERO;
            for _ in 0..130 {
                t.go(Vec2::ZERO, None, 1, 1.0 / 60.0);
                let s = &t.sc;
                let j = |n: &str| s.pose.t[s.d.bone(n)];
                let head = j("head") - (j("upperleg01.L") + j("upperleg01.R")) * 0.5;
                if head.distance(was) > 0.05 {
                    let l = |a: &str, b: &str| j(a).distance(j(b));
                    println!("JUMP {what} {:.3} s {:.0} cm: head {head:.2?} before {was:.2?}, trunk {:.2}, hips {:.2} over the ground, doing {}, shown body {}, sunk {:.2}", t.t, head.distance(was) * 100.0, l("spine05", "spine01"), j("root").y - s.act.high, s.act.name(), s.world_trace().body, s.act.sunk);
                    for l in &s.act.log { println!("   log {l}"); }
                }
                was = head;
            }
            t.sc.act.log.clear();
            t.end();
        }
    }
    #[test]
    fn hands_pack_and_swap() {
        needs!(Assets);
        let mut t = Try::new();
        clear(&mut t);
        t.begin("packing");
        let l: Vec<usize> = [("Duffle", 0.8), ("Backpack", 0.9), ("Tin of beans", 0.6), ("Crowbar", 1.0), ("Hand axe", 0.7)].iter().map(|(n, d)| lay(&mut t, n, *d, 0.4)).collect();
        let (duffle, pack, tin, bar, axe) = (l[0], l[1], l[2], l[3], l[4]);
        let wait = |t: &mut Try, what: &str| {
            let t0 = t.t;
            while t.t < t0 + 12.0 && (t.sc.act.busy() || !t.sc.act.hands.idle() || t.t < t0 + 0.1) { t.go(Vec2::ZERO, None, 1, 0.05); }
            let s = &mut t.sc;
            println!("RESULT {what}: {:.1} s; hands {:?}; places {:?}; carries {:.1} kg; said {:?}", t.t - t0, [0, 1].map(|k| s.act.hands.item(k).map(|i| s.stage.items[i].kind.name)), s.stage.items.iter().map(|i| format!("{}: {:?}", i.kind.name, i.place)).collect::<Vec<_>>(), load(s).kg, std::mem::take(&mut s.act.said));
            for l in s.act.log.drain(..) { println!("   log {l}"); }
            let f = fits(t);
            println!("   hands off by {:.0} mm, lowest {:.2}", f.0 * 1000.0, f.1);
        };
        let ask = |t: &mut Try, i: usize, to: To| println!("ask {:?}", order(&mut t.sc, Thing::Item(i), to));
        ask(&mut t, duffle, To::Hand(0)); wait(&mut t, "duffle into the left hand");
        ask(&mut t, tin, To::Bag(duffle)); ask(&mut t, bar, To::Bag(duffle)); wait(&mut t, "tin and crowbar into the duffle");
        ask(&mut t, pack, To::Back); wait(&mut t, "backpack on the back");
        ask(&mut t, axe, To::Hand(1)); wait(&mut t, "axe into the right hand");
        swap_it(&mut t.sc); wait(&mut t, "swap");
        println!("ask crowbar into the backpack {:?}", order(&mut t.sc, Thing::Item(bar), To::Bag(pack)));
        ask(&mut t, tin, To::Bag(pack)); wait(&mut t, "tin into the backpack with both hands full");
        ask(&mut t, axe, To::Bag(pack)); wait(&mut t, "axe into the backpack");
        ask(&mut t, tin, To::Bag(pack)); wait(&mut t, "tin into the backpack");
        ask(&mut t, bar, To::Hand(1)); wait(&mut t, "crowbar out");
        ask(&mut t, pack, To::Ground); wait(&mut t, "backpack down");
        go(&mut t, Vec2::Y, 2, 2.0);
        t.sc.act.hands.mine = true;
        let sc = &mut t.sc;
        let i = fell_all(sc);
        println!("RESULT fell: let go of {i:?}");
        t.end();
    }
    fn fell_all(s: &mut Scene) -> Vec<usize> {
        let mut a = std::mem::take(&mut s.act);
        let l = a.fell(&mut s.stage, Vec3::ZERO);
        s.act = a;
        l
    }
    #[test]
    fn hands_drag_and_hold() {
        needs!(Assets);
        let mut t = Try::new();
        for (what, strength, go_to) in [("Generator", 3.0, -1.0f32), ("Generator", 3.0, 1.0), ("Generator", 2.5, -1.0), ("Generator", 1.0, -1.0)] {
            clear(&mut t);
            t.sc.c.traits.strength = strength;
            t.begin(&format!("drag {what}, strength {strength}"));
            let i = lay(&mut t, what, 0.9, 0.3);
            t.go(Vec2::ZERO, None, 1, 0.4);
            println!("RESULT hint {:?}", hint(&t.sc));
            use_it(&mut t.sc, None);
            let t0 = t.t;
            while t.t < t0 + 6.0 && t.sc.act.hands.drags().is_none() { t.go(Vec2::ZERO, None, 1, 0.05); }
            t.go(Vec2::ZERO, None, 1, 0.6);
            let a = t.sc.stage.items[i].at;
            let me = t.sc.place;
            for k in 0..8 {
                t.go(Vec2::Y * go_to, None, 1, 0.5);
                let s = &t.sc;
                if let Some(g) = &s.act.hands.grab {
                    let it = &s.stage.items[i];
                    let off = g.hands.iter().map(|(k, rel)| s.pose.t[s.d.bone(["wrist.L", "wrist.R"][*k])].distance(it.shown.0 + it.shown.1 * rel.p)).fold(0.0f32, f32::max);
                    println!("   {:.1} s: she went {:.2} m, it {:.2} m, lag {:.2}, hands off by {:.0} mm, bend {:.2?}", k as f32 * 0.5 + 0.5, s.place.distance(me), v2(it.at).distance(v2(a)), g.lag, off * 1000.0, g.bend);
                }
            }
            println!("RESULT dragged {:.2} m in 4 s, she went {:.2} m", v2(t.sc.stage.items[i].at).distance(v2(a)), t.sc.place.distance(me));
            use_it(&mut t.sc, None);
            t.go(Vec2::ZERO, None, 1, 1.0);
            println!("RESULT let go: {}", t.sc.act.hands.grab.is_none());
            t.end();
            for l in t.sc.act.log.drain(..) { println!("   log {l}"); }
        }
        t.sc.c.traits.strength = 5.0;
        // a tree before them: hold on, get shoved, walk off
        for hold in [false, true] {
            clear(&mut t);
            t.begin(&format!("shoved, holding on: {hold}"));
            let p = t.sc.place + Vec2::new(0.15, 0.75);
            t.sc.stage.trunks = vec![(v3(p, crate::world::terrain_h(p.x, p.y)), 0.22, 12.0)];
            t.sc.stage.trunks_dirty = true;
            t.go(Vec2::ZERO, None, 1, 0.4);
            if hold {
                println!("RESULT hint {:?}", hint(&t.sc));
                use_it(&mut t.sc, None);
                t.go(Vec2::ZERO, None, 1, 2.0);
                println!("RESULT holds on {} steady {:.1}, {:.2} m from the middle of the trunk", t.sc.act.hands.holds_on(), t.sc.stage.steady, t.sc.place.distance(p));
            }
            let me = t.sc.place;
            t.sc.stage.body.as_mut().unwrap().shove(crate::creator::stage::body::PART_CHEST, Vec3::new(-420.0, 0.0, 60.0), 0.22);
            let mut far = 0.0f32;
            for _ in 0..40 { t.go(Vec2::ZERO, None, 1, 0.05); far = far.max(t.sc.place.distance(me)); }
            println!("RESULT shoved: at most {far:.2} m away, body {}", t.sc.world_trace().body);
            t.go(-Vec2::Y, None, 1, 1.2);
            println!("RESULT walked off: holds on {}", t.sc.act.hands.holds_on());
            for l in t.sc.act.log.drain(..) { println!("   log {l}"); }
            t.sc.stage.trunks.clear();
            t.sc.stage.trunks_dirty = true;
            t.end();
        }
    }
}
