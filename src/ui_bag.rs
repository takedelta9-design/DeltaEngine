// The inventory: what somebody has on them, what is in their bags, what lies within reach. One for each player, in their part of the
// screen, for mouse and controller alike. The world goes on meanwhile: every move takes its time and is done by the hands (hands.rs).
// Beside it what of this is seen while playing: what the use button would do, what is in the hands.
use crate::creator::act::hands::{self, To};
use crate::creator::act::Thing;
use crate::creator::goods::{self, Look, Place};
use crate::creator::stage::Item;
use crate::creator::Scene;
use crate::gamepad::*;
use crate::hunger::{Hunger, Level};
use crate::ui_kit::{rgba, InputMode, Rect, UiCtx, PLAYER_COLORS};

const INK: [f32; 4] = [0.93, 0.91, 0.88, 0.96];
const MUTED: [f32; 4] = [0.60, 0.58, 0.54, 0.95];
const DIM: [f32; 4] = [0.44, 0.43, 0.40, 0.90];
const RULE: [f32; 4] = [0.92, 0.89, 0.84, 0.11];
const GOOD: [f32; 4] = [0.50, 0.72, 0.56, 1.0];
const WARN: [f32; 4] = [0.85, 0.66, 0.36, 1.0];
const BAD: [f32; 4] = [0.80, 0.42, 0.34, 1.0];
const REACH: f32 = 2.0; // how far off something may lie to be in the list, m

type May<'a> = &'a dyn Fn(Thing, To) -> Result<(), String>;

fn soft(c: [f32; 4], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], c[3] * a]
}

// ---------------------------------------------------------------- what there is to show
#[derive(Clone, Debug)]
pub struct Row {
    pub what: Thing,
    pub name: String,
    pub kg: f32,
    pub litres: f32,
    pub note: &'static str, // light, medium ...: what it takes to carry it
    pub look: Look,
    pub wear: bool, // goes on the back
    pub bag: bool,
    pub far: f32,
    pub kcal: f32, // to eat; 0: no food
}
// a bag that can be got at, or the ground
#[derive(Clone, Debug)]
pub struct Zone {
    pub to: To,
    pub name: String,
    pub sub: &'static str,
    pub room: Option<(f32, f32)>, // litres in it, and how many go in
    pub kg: f32,
    pub rows: Vec<Row>,
    pub mine: bool,
}
#[derive(Clone, Debug)]
pub struct View {
    pub hands: [Option<Row>; 2],
    pub both: bool,
    pub back: Option<Row>,
    pub strong: usize,
    pub load: goods::Load,
    pub hunger: Hunger,
    pub zones: Vec<Zone>,
    pub work: Option<(Thing, f32)>, // what is being moved, how far that is (0 .. 1)
    pub next: Vec<Thing>,           // and what after it
}
fn row(items: &[Item], i: usize, far: f32) -> Row {
    let (it, kg) = (&items[i], goods::weight(items, i));
    Row {
        what: Thing::Item(i),
        name: it.kind.name.into(),
        kg,
        litres: it.kind.litres,
        note: goods::heft(kg, it.shape.size(), it.kind.handle).name(),
        look: it.kind.look,
        wear: it.kind.bag.is_some_and(|b| b.back),
        bag: it.kind.bag.is_some(),
        far,
        kcal: goods::kcal(&it.kind),
    }
}
pub fn view(s: &Scene) -> View {
    let items = &s.stage.items;
    let h = &s.act.hands;
    let flat = |p: glam::Vec3| glam::Vec2::new(p.x, p.z).distance(s.place);
    use crate::creator::stores;
    let here = stores::room_of(s.place, s.act.ground());
    let near = |i: &Item| i.place == Place::Loose && flat(i.at) < REACH && (i.at.y - s.act.ground()).abs() < 2.1 && (i.home.is_none() || i.home == here);
    let mut lie: Vec<Row> = (0..items.len()).filter(|i| near(&items[*i])).map(|i| row(items, i, flat(items[i].at))).collect();
    lie.sort_by(|a, b| a.far.total_cmp(&b.far));
    // what nobody lifts is left out, it would only be in the way
    let grown = |d: &crate::props::Debris| {
        let i = s.stage.as_item(d).filter(|i| i.kind.kg < s.c.traits.both())?;
        Some(Row { what: Thing::Grown(d.slot), far: flat(d.pos), ..row(&[i], 0, 0.0) })
    };
    let mut grown: Vec<Row> = s.stage.debris.iter().filter(|d| flat(d.pos) < REACH).filter_map(grown).collect();
    grown.sort_by(|a, b| a.far.total_cmp(&b.far));
    grown.truncate(10);
    let back = items.iter().position(|i| i.place == Place::Back);
    let held = [0, 1].map(|k| h.item(k));
    let mut open: Vec<(usize, &'static str, bool)> = back.map(|b| (b, "on the back", true)).into_iter().collect();
    open.extend(held[0].map(|b| (b, "in the left hand", true)));
    open.extend(held[1].filter(|b| held[0] != Some(*b)).map(|b| (b, "in the right hand", true)));
    open.extend(lie.iter().filter_map(|r| if let Thing::Item(i) = r.what { Some((i, "on the ground", false)) } else { None }));
    // the furniture they stand at, the nearest first; the one they have just opened before all others
    let mut stands: Vec<(f32, usize)> = (0..items.len()).filter(|i| stores::open_to(&items[*i], here, s.place, s.act.ground())).map(|i| (if s.act.hands.at == Some(i) { -1.0 } else { stores::front(&items[i], s.place, 0.0).0 }, i)).collect();
    stands.sort_by(|a, b| a.0.total_cmp(&b.0));
    let own = open.iter().take_while(|o| o.2).count();
    open.splice(own..own, stands.iter().map(|x| (x.1, STANDS, false)));
    let mut zones = Vec::new();
    for (b, sub, mine) in open {
        if let Some(k) = items[b].kind.bag {
            let rows = goods::inside(items, b).map(|i| row(items, i, 0.0)).collect();
            zones.push(Zone { to: To::Bag(b), name: items[b].kind.name.into(), sub, room: Some((goods::filled(items, b), k.litres)), kg: goods::weight(items, b), rows, mine });
        }
    }
    lie.extend(grown);
    zones.push(Zone { to: To::Ground, name: "Ground".into(), sub: "within reach", room: None, kg: 0.0, rows: lie, mine: false });
    View {
        both: h.both(),
        hands: held.map(|i| i.map(|i| row(items, i, 0.0))),
        back: back.map(|i| row(items, i, 0.0)),
        strong: s.c.traits.strong(),
        load: hands::load(s),
        hunger: s.hunger,
        zones,
        work: h.chore.as_ref().map(|c| (Thing::Item(c.item), (c.t / c.long.max(0.01)).min(1.0))),
        next: h.waiting().map(|w| Thing::Item(w.0)).collect(),
    }
}
impl View {
    // where a thing is now
    fn at(&self, t: Thing) -> Option<(&Row, To)> {
        let is = |r: &&Row| r.what == t;
        let hand = |k: usize| self.hands[k].as_ref().filter(is).map(|r| (r, To::Hand(k)));
        let back = || self.back.as_ref().filter(is).map(|r| (r, To::Back));
        hand(0).or_else(|| hand(1)).or_else(back).or_else(|| self.zones.iter().find_map(|z| z.rows.iter().find(is).map(|r| (r, z.to))))
    }
    fn called(&self, to: To) -> String {
        match to {
            To::Hand(0) => "Left hand".into(),
            To::Hand(_) => "Right hand".into(),
            To::Back => "On the back".into(),
            To::Ground => "Put down".into(),
            To::Open => "Look through it".into(),
            To::Eat => "Eat".into(),
            To::Bag(_) => self.zones.iter().find(|z| z.to == to).map_or("Bag".into(), |z| format!("{}{}", z.name, if z.mine || z.sub == STANDS { "" } else { " on the ground" })),
        }
    }
    // Where it could go, the best place first: what lies there goes into a bag, what is in a bag into the hand, what is in the hand into a bag
    fn choices(&self, t: Thing, may: May) -> Vec<(To, String, Result<(), String>)> {
        let Some((r, at)) = self.at(t) else { return vec![] };
        let hand = [To::Hand(self.strong), To::Hand(1 - self.strong)];
        let bags = |mine: bool| self.zones.iter().filter(|z| z.mine == mine && matches!(z.to, To::Bag(_))).map(|z| z.to).collect::<Vec<_>>();
        let mut all: Vec<To> = Vec::new();
        if r.wear {
            all.push(To::Back);
        }
        let parts: [&[To]; 4] = match at {
            To::Ground if !r.bag => [&bags(true), &hand, &[], &bags(false)],
            To::Hand(_) if !r.bag => [&bags(true), &[To::Ground], &hand, &bags(false)],
            To::Hand(_) => [&[To::Ground], &hand, &bags(true), &bags(false)],
            _ => [&hand, &[To::Ground], &bags(true), &bags(false)],
        };
        all.extend(parts.concat());
        if r.bag {
            all.push(To::Open);
        }
        if r.kcal > 0.0 {
            all.push(To::Eat);
        }
        let me = if let Thing::Item(i) = t { Some(To::Bag(i)) } else { None };
        all.retain(|to| *to != at && Some(*to) != me && !(self.both && matches!((at, to), (To::Hand(_), To::Hand(_)))));
        let mut o: Vec<_> = all.into_iter().map(|to| (to, self.called(to), may(t, to))).collect();
        o.sort_by_key(|c| c.2.is_err());
        o
    }
    // where a double click or E brings it. Never into the mouth: nobody eats by mistake because the bag is full
    fn best(&self, t: Thing, may: May) -> Option<(To, String, Result<(), String>)> {
        self.choices(t, may).into_iter().find(|c| c.0 != To::Eat)
    }
    // the hand it goes into when it is to go into a hand: the other one than now, else the free one, best the strong one
    fn other(&self, at: To) -> To {
        match at {
            To::Hand(k) => To::Hand(1 - k),
            _ => To::Hand(if self.hands[self.strong].is_some() && self.hands[1 - self.strong].is_none() { 1 - self.strong } else { self.strong }),
        }
    }
    fn held(&self, s: Spot) -> Option<Thing> {
        match s {
            Spot::Hand(k) => self.hands[k].as_ref().map(|r| r.what),
            Spot::Back => self.back.as_ref().map(|r| r.what),
            Spot::Row(t) => Some(t),
            Spot::Zone(_) => None,
        }
    }
}

// ---------------------------------------------------------------- what the player does with it
#[derive(Clone, Copy, PartialEq, Debug)]
enum Spot {
    Hand(usize),
    Back,
    Row(Thing),
    Zone(To),
}
struct Menu {
    of: Thing,
    at: (f32, f32),
    on: usize,
}
struct Drag {
    what: Thing,
    from: (f32, f32),
    moved: bool,
}
#[derive(Default)]
pub struct BagUi {
    pub open: bool,
    pub anim: f32,
    on: Option<Spot>,
    on_at: (f32, f32), // where that was: if it is gone, the next one there takes its place
    drag: Option<Drag>,
    menu: Option<Menu>,
    click: (f32, Option<Thing>),
    hold: [f32; 4],
    mouse: (f32, f32),
    scroll: f32,
    to: f32,
}
impl BagUi {
    pub fn shut(&mut self) {
        (self.open, self.menu, self.drag) = (false, None, None);
    }
    #[cfg(test)]
    pub fn point(&mut self, t: Thing, list: Option<(f32, f32)>) {
        self.on = Some(Spot::Row(t));
        self.menu = list.map(|at| Menu { of: t, at, on: 0 });
    }
    // What is pointed at, for the keys that also work in the world: use (E), put down (G), other hand (F)
    pub fn key(&self, v: &View, k: char, may: May) -> Option<(Thing, To)> {
        let t = v.held(self.on?)?;
        let to = match k {
            'G' => To::Ground,
            'V' => To::Open,
            'F' => v.other(v.at(t)?.1),
            _ => v.best(t, may).filter(|c| c.2.is_ok())?.0,
        };
        Some((t, to))
    }
}
#[derive(Default)]
pub struct Asked {
    pub moves: Vec<(Thing, To)>,
    pub close: bool,
    pub over: bool, // the mouse is over it
}
struct Node {
    spot: Spot,
    to: To, // what is dropped here goes there
    r: Rect,
    col: usize, // 0 on the body, 1 the bags
    top: bool,  // the first of its part: the shoulder buttons jump from one of these to the next
}

const STANDS: &str = "in front of them";
// a small drawing of it
fn icon(ui: &mut UiCtx, l: Look, x: f32, y: f32, a: f32) {
    let c = soft(rgba(214, 202, 180, 0.80), a);
    let d = soft(rgba(214, 202, 180, 0.38), a);
    let hole = soft(rgba(14, 15, 14, 0.75), a);
    let parts: &[([f32; 5], [f32; 4])] = match l {
        Look::Plain => &[([5.0, 3.0, 8.0, 12.0, 2.0], c)],
        Look::Axe => &[([2.0, 8.0, 13.0, 2.0, 1.0], c), ([11.0, 4.0, 4.0, 8.0, 1.5], c)],
        Look::Bar => &[([2.0, 8.0, 14.0, 2.0, 1.0], c), ([2.0, 5.0, 2.0, 4.0, 1.0], c)],
        Look::Torch => &[([2.0, 7.0, 9.0, 4.0, 1.0], d), ([11.0, 5.5, 4.5, 7.0, 1.5], c)],
        Look::Toolbox => &[([2.0, 7.0, 14.0, 8.0, 1.5], c), ([6.0, 4.0, 6.0, 1.5, 0.7], d), ([6.0, 4.0, 1.5, 3.0, 0.5], d), ([10.5, 4.0, 1.5, 3.0, 0.5], d)],
        Look::Motor => &[([2.0, 5.0, 14.0, 10.0, 2.0], d), ([4.0, 7.0, 5.0, 5.0, 2.5], c), ([11.0, 7.0, 3.5, 5.0, 1.0], c)],
        Look::Sling => &[([4.0, 8.0, 10.0, 7.0, 2.5], c), ([5.0, 3.0, 1.5, 6.0, 0.7], d), ([11.5, 3.0, 1.5, 6.0, 0.7], d)],
        Look::Pack => &[([4.0, 3.0, 10.0, 12.0, 3.0], c), ([6.0, 9.0, 6.0, 4.0, 1.2], hole)],
        Look::Duffle => &[([2.0, 7.0, 14.0, 8.0, 3.5], c), ([6.0, 4.0, 6.0, 1.5, 0.7], d), ([6.0, 4.0, 1.5, 4.0, 0.5], d), ([10.5, 4.0, 1.5, 4.0, 0.5], d)],
        Look::Thing(k) => match crate::things::all().get(k as usize).map_or("", |m| m.kind.as_str()) {
            "food" => &[([5.0, 6.0, 8.0, 9.0, 2.5], c), ([6.5, 3.0, 5.0, 3.5, 1.0], d)],
            "tool" => &[([2.0, 8.0, 13.0, 2.0, 1.0], d), ([11.0, 4.5, 4.0, 8.0, 1.0], c)],
            "weapon" => &[([1.5, 7.0, 15.0, 2.2, 0.8], c), ([2.0, 8.5, 5.0, 4.0, 1.2], d)],
            "medicine" => &[([3.0, 4.0, 12.0, 11.0, 2.0], d), ([7.8, 5.5, 2.4, 8.0, 0.4], c), ([5.0, 8.3, 8.0, 2.4, 0.4], c)],
            "clothes" => &[([5.0, 4.0, 8.0, 11.0, 1.2], c), ([2.0, 4.5, 3.5, 6.0, 1.0], d), ([12.5, 4.5, 3.5, 6.0, 1.0], d)],
            "book" => &[([4.0, 3.0, 10.0, 12.0, 1.0], c), ([5.5, 5.0, 7.0, 1.4, 0.4], hole), ([5.5, 7.4, 4.5, 1.2, 0.4], hole)],
            "material" => &[([2.5, 9.0, 13.0, 5.5, 1.0], c), ([4.5, 4.5, 9.0, 4.0, 1.0], d)],
            _ => &[([4.0, 4.0, 10.0, 11.0, 2.0], c), ([6.0, 6.0, 6.0, 3.0, 0.8], hole)],
        },
        Look::Forest(_) => &[([2.0, 9.0, 14.0, 2.5, 1.2], c), ([6.0, 5.0, 2.0, 5.0, 1.0], d), ([11.0, 10.0, 2.0, 5.0, 1.0], d)],
    };
    for (r, c) in parts {
        ui.rect(Rect::new(x + r[0], y + r[1], r[2], r[3]), r[4], *c);
    }
}
// The body from behind, as the camera sees it: x to the right and y down, as parts of its height. One piece for each limb, so that each can
// be hurt by itself later
const LIMBS: [(&str, [f32; 4], f32); 13] = [
    ("head", [-0.048, 0.000, 0.096, 0.115], 0.046),
    ("trunk", [-0.098, 0.140, 0.196, 0.215], 0.035),
    ("belly", [-0.085, 0.362, 0.170, 0.130], 0.030),
    ("left upper arm", [-0.152, 0.150, 0.046, 0.175], 0.022),
    ("right upper arm", [0.106, 0.150, 0.046, 0.175], 0.022),
    ("left forearm", [-0.160, 0.332, 0.040, 0.150], 0.019),
    ("right forearm", [0.120, 0.332, 0.040, 0.150], 0.019),
    ("left hand", [-0.162, 0.489, 0.040, 0.050], 0.016),
    ("right hand", [0.122, 0.489, 0.040, 0.050], 0.016),
    ("left thigh", [-0.084, 0.500, 0.076, 0.225], 0.030),
    ("right thigh", [0.008, 0.500, 0.076, 0.225], 0.030),
    ("left shin", [-0.076, 0.733, 0.056, 0.230], 0.024),
    ("right shin", [0.020, 0.733, 0.056, 0.230], 0.024),
];
fn fit(ui: &mut UiCtx, px: f32, bold: bool, s: &str, most: f32) -> String {
    if ui.measure(px, bold, s).0 <= most {
        return s.into();
    }
    let mut t: String = s.into();
    while t.pop().is_some() && ui.measure(px, bold, &format!("{t}...")).0 > most {}
    format!("{}...", t.trim_end())
}
fn hungry(l: Level) -> [f32; 4] {
    match l {
        Level::Fed => GOOD,
        Level::Hungry => WARN,
        _ => BAD,
    }
}
fn says(h: &Hunger) -> String {
    let l = h.level();
    if l == Level::Starving { format!("{}, {:.0} h left", l.name(), h.left().ceil()) } else { l.name().into() }
}
fn kilos(x: f32) -> String {
    if x < 10.0 { format!("{x:.1} kg") } else { format!("{x:.0} kg") }
}
// text that ends at x
fn ends_at(ui: &mut UiCtx, x: f32, y: f32, px: f32, s: &str, c: [f32; 4]) -> f32 {
    let w = ui.measure(px, false, s).0;
    ui.text(x - w, y, px, false, s, c);
    w
}

// p: whose it is, vp: their part of the screen
pub fn draw(ui: &mut UiCtx, p: usize, vp: Rect, v: &View, may: May) -> Asked {
    let mut b = std::mem::take(&mut ui.state.players[p].bag);
    let mut out = Asked::default();
    b.anim += (b.open as i32 as f32 - b.anim) * (1.0 - (-ui.input.dt * 16.0).exp());
    if b.anim > 0.01 {
        ui.scope_viewport(p, vp, |ui| page(ui, &mut b, p, vp, v, may, &mut out));
    }
    ui.state.players[p].bag = b;
    out
}

const ROW: f32 = 27.0;
const HEAD: f32 = 42.0;
const INFO: f32 = 48.0;

fn slot(ui: &mut UiCtx, r: Rect, label: &str, what: Option<&Row>, empty: &str, on: bool, faint: bool, work: Option<f32>, acc: [f32; 4], a: f32) {
    let fill = if on { soft(acc, 0.16 * a) } else { rgba(255, 250, 240, 0.035 * a) };
    ui.rect_grad(r, 3.0, fill, fill, 1.0, if on { soft(acc, 0.75 * a) } else { soft(RULE, a) }, 0.0);
    ui.text(r.x + 8.0, r.y + 5.0, 10.0, false, label, soft(DIM, a));
    let Some(t) = what else {
        ui.text(r.x + 8.0, r.y + 19.0, 12.0, false, empty, soft(DIM, 0.8 * a));
        return;
    };
    let k = if faint { 0.45 } else { 1.0 } * a;
    icon(ui, t.look, r.x + 7.0, r.y + 18.0, k);
    let s = kilos(t.kg);
    let mut room = r.w - 38.0;
    if r.w > 150.0 {
        room -= ends_at(ui, r.x + r.w - 9.0, r.y + 20.0, 11.0, &s, soft(MUTED, k)) + 10.0;
    } else {
        ui.text(r.x + 29.0, r.y + 35.0, 11.0, false, &s, soft(MUTED, k));
    }
    let n = fit(ui, 13.0, false, &t.name, room);
    ui.text(r.x + 29.0, r.y + 18.5, 13.0, false, &n, soft(INK, k));
    if let Some(f) = work {
        ui.rect(Rect::new(r.x, r.y + r.h - 2.0, r.w * f, 2.0), 0.0, soft(acc, a));
    }
}

fn page(ui: &mut UiCtx, b: &mut BagUi, p: usize, vp: Rect, v: &View, may: May, out: &mut Asked) {
    let (a, live) = (b.anim, b.open);
    let acc = PLAYER_COLORS[p];
    let pad = ui.pads.pads[p];
    // ---- who steers: mouse or controller
    let m = ui.input.mouse;
    let mouse = p == 0 && !ui.input.grabbed && live;
    if mouse && ((m.0 - b.mouse.0).hypot(m.1 - b.mouse.1) > 2.0 || ui.input.mouse_pressed || ui.input.right_pressed) {
        ui.state.players[p].input_mode = InputMode::Kbm;
    }
    b.mouse = m;
    let by_pad = ui.state.players[p].input_mode == InputMode::Gamepad;
    let mouse = mouse && !by_pad;
    let mut nav = [false; 4];
    for (k, btn) in [BTN_DPAD_UP, BTN_DPAD_DOWN, BTN_DPAD_LEFT, BTN_DPAD_RIGHT].into_iter().enumerate() {
        if live && pad.down(btn) {
            nav[k] = if b.hold[k] == 0.0 { pad.just_pressed(btn) } else { b.hold[k] > 0.36 };
            b.hold[k] = if b.hold[k] > 0.36 { 0.25 } else { b.hold[k] + ui.input.dt };
        } else {
            b.hold[k] = 0.0;
        }
    }
    let hit = |btn: u16| live && pad.just_pressed(btn);
    let faint = b.menu.as_ref().map(|m| m.of).or(b.drag.as_ref().filter(|d| d.moved).map(|d| d.what));
    let was_on = b.on.filter(|_| live);
    let work = |t: Thing| v.work.filter(|w| w.0 == t).map(|w| w.1);

    // ---- the sheet on the left: the body, and what it carries
    let gap = 14.0;
    let lw = (vp.w * 0.30).clamp(224.0, 286.0);
    let rw = (vp.w * 0.36).clamp(262.0, 372.0).min(vp.w - lw - gap * 3.0);
    let slide = (1.0 - a) * 26.0;
    let full = vp.h - gap * 2.0 - 26.0;
    let tall_body = (full - 34.0 - 50.0 - 66.0 - 42.0 - 38.0).clamp(96.0, 250.0);
    let left = Rect::new(vp.x + gap - slide, vp.y + gap, lw, 34.0 + 50.0 + tall_body + 66.0 + 42.0 + 38.0);
    let mut nodes: Vec<Node> = Vec::new();
    ui.glass_panel(left, 3.0, 14.0 * a);
    {
        let (x, w) = (left.x + 14.0, left.w - 28.0);
        ui.text(x, left.y + 12.0, 12.0, true, "ON YOU", soft(INK, a));
        ends_at(ui, x + w, left.y + 12.5, 11.0, if v.strong == 0 { "left-handed" } else { "right-handed" }, soft(DIM, a));
        let mut y = left.y + 34.0;
        let mut put = |ui: &mut UiCtx, r: Rect, label: &str, what: Option<&Row>, spot: Spot, to: To, empty: &str| {
            slot(ui, r, label, what, empty, was_on == Some(spot), what.is_some_and(|t| faint == Some(t.what)), what.and_then(|t| work(t.what)), acc, a);
            nodes.push(Node { spot, to, r, col: 0, top: spot == Spot::Back });
        };
        put(ui, Rect::new(x, y, w, 42.0), "BACK", v.back.as_ref(), Spot::Back, To::Back, "nothing on the back");
        y += 50.0;
        let (cx, h) = (left.x + left.w * 0.5, tall_body - 10.0);
        for (name, r, round) in LIMBS {
            let k = !name.starts_with("left") as usize;
            let full = name.ends_with("hand") && (v.hands[k].is_some() || v.both);
            let c = if full { soft(acc, 0.72 * a) } else { rgba(226, 216, 198, 0.17 * a) };
            ui.rect(Rect::new(cx + r[0] * h, y + r[1] * h, r[2] * h, r[3] * h), round * h, c);
        }
        if v.back.is_some() {
            ui.rect(Rect::new(cx - 0.070 * h, y + 0.155 * h, 0.140 * h, 0.215 * h), 0.030 * h, soft(acc, 0.55 * a));
        }
        // from each hand down to what it holds
        for (k, s) in [(0, -1.0f32), (1, 1.0)] {
            let c = soft(if v.hands[k].is_some() || v.both { acc } else { INK }, 0.30 * a);
            ui.rect(Rect::new(cx + s * 0.142 * h - 0.5, y + 0.545 * h, 1.0, tall_body - 0.545 * h - 2.0), 0.0, c);
        }
        y += tall_body;
        if v.both {
            put(ui, Rect::new(x, y, w, 56.0), "BOTH HANDS", v.hands[0].as_ref().or(v.hands[1].as_ref()), Spot::Hand(0), To::Hand(v.strong), "");
        } else {
            let half = (w - 8.0) * 0.5;
            for k in 0..2 {
                let label = [["LEFT  ·  strong", "LEFT HAND"], ["RIGHT  ·  strong", "RIGHT HAND"]][k][(v.strong != k) as usize];
                put(ui, Rect::new(x + (half + 8.0) * k as f32, y, half, 56.0), label, v.hands[k].as_ref(), Spot::Hand(k), To::Hand(k), "empty");
            }
        }
        y += 66.0;
        // how much of it there is to carry
        let l = &v.load;
        let r = l.felt / l.easy.max(0.1);
        let (word, c) = if l.gait == 0 { ("walking only", BAD) } else if l.gait == 1 { ("no running", WARN) } else if r > 1.0 { ("slower", WARN) } else { ("easy", GOOD) };
        ui.text(x, y, 11.5, false, &format!("{} carried", kilos(l.kg)), soft(INK, a));
        ends_at(ui, x + w, y, 11.5, word, soft(c, a));
        y += 19.0;
        ui.rect(Rect::new(x, y, w, 4.0), 2.0, soft(RULE, a));
        ui.rect(Rect::new(x, y, w * (r / 2.4).clamp(0.0, 1.0), 4.0), 2.0, soft(c, 0.85 * a));
        // from the first mark on no running, from the second on only walking
        for at in [1.4, 2.2] {
            ui.rect(Rect::new(x + w * at / 2.4, y - 2.0, 1.0, 8.0), 0.0, soft(MUTED, 0.6 * a));
        }
        // how much is in their stomach
        y += 19.0;
        let c = hungry(v.hunger.level());
        ui.text(x, y, 11.5, false, &format!("{:.0} % full", v.hunger.share() * 100.0), soft(INK, a));
        ends_at(ui, x + w, y, 11.5, &says(&v.hunger), soft(c, a));
        y += 19.0;
        ui.rect(Rect::new(x, y, w, 4.0), 2.0, soft(RULE, a));
        ui.rect(Rect::new(x, y, w * v.hunger.share().clamp(0.0, 1.0), 4.0), 2.0, soft(c, 0.85 * a));
    }

    // ---- the sheet on the right: the bags, then the ground
    let part = |z: &Zone| HEAD + ROW * z.rows.len().max(1) as f32 + 12.0;
    let tall: f32 = v.zones.iter().map(part).sum::<f32>() + 8.0;
    let right = Rect::new(vp.x + vp.w - gap - rw + slide, vp.y + gap, rw, (tall + INFO).min(full));
    ui.glass_panel(right, 3.0, 14.0 * a);
    let list = Rect::new(right.x, right.y, right.w, right.h - INFO);
    let most = (tall - list.h).max(0.0);
    if mouse && list.contains(m.0, m.1) {
        b.to -= ui.input.wheel_y * 54.0;
    }
    b.to = b.to.clamp(0.0, most);
    b.scroll += (b.to - b.scroll) * (1.0 - (-ui.input.dt * 18.0).exp());
    ui.push_clip(list);
    {
        let (x, w) = (right.x + 10.0, right.w - 20.0);
        let mut y = list.y + 8.0 - b.scroll;
        for z in &v.zones {
            let on = was_on == Some(Spot::Zone(z.to));
            ui.text(x + 4.0, y + 4.0, 13.0, true, &z.name, soft(if on { acc } else { INK }, a));
            let nw = ui.measure(13.0, true, &z.name).0;
            ui.text(x + 12.0 + nw, y + 6.0, 11.0, false, z.sub, soft(DIM, a));
            if let Some((in_it, room)) = z.room {
                ends_at(ui, x + w - 4.0, y + 6.0, 11.0, &format!("{in_it:.0} of {room:.0} L"), soft(MUTED, a));
                let f = (in_it / room.max(0.1)).clamp(0.0, 1.0);
                ui.rect(Rect::new(x + 4.0, y + 27.0, w - 8.0, 2.0), 1.0, soft(RULE, a));
                ui.rect(Rect::new(x + 4.0, y + 27.0, (w - 8.0) * f, 2.0), 1.0, soft(if f > 0.95 { BAD } else { acc }, 0.8 * a));
            } else {
                ui.rect(Rect::new(x + 4.0, y + 27.0, w - 8.0, 1.0), 0.0, soft(RULE, a));
            }
            // (the whole part takes what is dropped on it)
            nodes.push(Node { spot: Spot::Zone(z.to), to: z.to, r: Rect::new(x, y, w, part(z) - 8.0), col: 1, top: z.rows.is_empty() });
            let mut ry = y + HEAD - 8.0;
            if z.rows.is_empty() {
                ui.text(x + 8.0, ry + 6.0, 12.0, false, "empty", soft(if on { acc } else { DIM }, 0.8 * a));
            }
            for (n, t) in z.rows.iter().enumerate() {
                let r = Rect::new(x, ry, w, ROW - 2.0);
                if was_on == Some(Spot::Row(t.what)) {
                    ui.rect_grad(r, 3.0, soft(acc, 0.16 * a), soft(acc, 0.16 * a), 1.0, soft(acc, 0.70 * a), 0.0);
                }
                let k = if faint == Some(t.what) { 0.45 } else { 1.0 } * a;
                icon(ui, t.look, r.x + 6.0, r.y + 3.5, k);
                let next = v.next.contains(&t.what);
                let s = if next { "next".to_string() } else { kilos(t.kg) };
                let sw = ends_at(ui, r.x + r.w - 8.0, r.y + 6.0, 11.0, &s, soft(if next { acc } else { MUTED }, k));
                let name = fit(ui, 13.0, false, &t.name, r.w - 50.0 - sw);
                ui.text(r.x + 30.0, r.y + 4.5, 13.0, false, &name, soft(INK, k));
                if let Some(f) = work(t.what) {
                    ui.rect(Rect::new(r.x, r.y + r.h - 2.0, r.w * f, 2.0), 0.0, soft(acc, a));
                }
                nodes.push(Node { spot: Spot::Row(t.what), to: z.to, r, col: 1, top: n == 0 });
                ry += ROW;
            }
            y += part(z);
        }
    }
    ui.pop_clip();
    if most > 1.0 {
        let h = list.h * list.h / tall;
        ui.rect(Rect::new(right.x + right.w - 4.0, list.y + 6.0 + (list.h - 12.0 - h) * b.scroll / most, 2.0, h), 1.0, soft(INK, 0.30 * a));
    }

    // ---- what is pointed at
    let under = |q: (f32, f32)| {
        let ok = |n: &&Node| n.r.contains(q.0, q.1) && (n.col == 0 || list.contains(q.0, q.1));
        nodes.iter().filter(ok).min_by(|a, b| (a.r.w * a.r.h).total_cmp(&(b.r.w * b.r.h)))
    };
    if mouse {
        out.over = left.contains(m.0, m.1) || right.contains(m.0, m.1);
        if b.menu.is_none() {
            b.on = under(m).map(|n| n.spot);
        }
    } else if by_pad && live {
        let stops: Vec<&Node> = nodes.iter().filter(|n| !matches!(n.spot, Spot::Zone(_)) || n.top).collect();
        let mid = |n: &Node| if matches!(n.spot, Spot::Zone(_)) { (n.r.x + n.r.w * 0.5, n.r.y + HEAD + 4.0) } else { n.r.center() };
        let was = b.on.and_then(|s| stops.iter().position(|n| n.spot == s));
        // the first time the first thing in the bags; if what they were on is gone, what is there now
        let gone = |b: &BagUi| {
            let d = |i: &usize| { let q = mid(stops[*i]); (q.0 - b.on_at.0).abs() + (q.1 - b.on_at.1).abs() * 2.0 };
            if b.on.is_none() { stops.iter().position(|n| n.col == 1) } else { (0..stops.len()).min_by(|i, j| d(i).total_cmp(&d(j))) }
        };
        if let (Some(c), true) = (was.or_else(|| gone(b)), b.menu.is_none()) {
            let me = mid(stops[c]);
            let mut to = c;
            for (k, (dx, dy)) in [(0.0f32, -1.0f32), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)].into_iter().enumerate() {
                if !nav[k] {
                    continue;
                }
                // whatever is next in that direction; up and down stays in its sheet
                let cost = |i: &usize| {
                    let (n, q) = (stops[*i], mid(stops[*i]));
                    let (along, off) = ((q.0 - me.0) * dx + (q.1 - me.1) * dy, (q.0 - me.0) * dy + (q.1 - me.1) * dx);
                    let ok = along > 3.0 && (dy == 0.0 || n.col == stops[c].col);
                    ok.then_some(along + off.abs() * if dy != 0.0 { 0.3 } else { 1.0 })
                };
                to = (0..stops.len()).filter_map(|i| cost(&i).map(|x| (x, i))).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(to, |x| x.1);
            }
            let tops: Vec<usize> = (0..stops.len()).filter(|i| stops[*i].top).collect();
            if hit(BTN_RB) {
                to = tops.iter().find(|i| **i > c).or(tops.first()).copied().unwrap_or(to);
            } else if hit(BTN_LB) {
                to = tops.iter().rev().find(|i| **i < c).or(tops.last()).copied().unwrap_or(to);
            }
            let n = stops[to];
            if n.col == 1 && Some(to) != was {
                // what it is on stays in sight
                let (hi, lo) = (n.r.y - if n.top { HEAD } else { 6.0 } - list.y, n.r.y + ROW + 8.0 - list.y - list.h);
                b.to = if hi < 0.0 { (b.to + hi).max(0.0) } else if lo > 0.0 { (b.to + lo).min(most) } else { b.to };
            }
            (b.on, b.on_at) = (Some(n.spot), mid(n));
        }
    }

    // ---- what is asked
    let on = b.on.and_then(|s| v.held(s));
    let best = |t: Thing| v.best(t, may);
    let mut moves: Vec<(Thing, To)> = Vec::new();
    let mut drop_here: Option<(Rect, bool, String)> = None;
    if let Some(menu) = &mut b.menu {
        let all = v.choices(menu.of, may);
        let n = all.len().max(1);
        let (mw, mh) = (236.0f32.min(vp.w - 20.0), 36.0 + all.len() as f32 * 26.0);
        let r = Rect::new(menu.at.0.min(vp.x + vp.w - mw - 8.0).max(vp.x + 8.0), menu.at.1.min(vp.y + vp.h - mh - 34.0).max(vp.y + 8.0), mw, mh);
        ui.rect_grad(r, 4.0, rgba(20, 21, 20, 0.985), rgba(15, 16, 15, 0.985), 1.0, soft(acc, 0.45), 18.0);
        let name = v.at(menu.of).map_or(String::new(), |a| a.0.name.clone());
        let name = fit(ui, 12.0, true, &name, mw - 24.0);
        ui.text(r.x + 12.0, r.y + 9.0, 12.0, true, &name, INK);
        menu.on = (menu.on + nav[0] as usize * (n - 1) + nav[1] as usize) % n;
        for (i, (to, label, ok)) in all.iter().enumerate() {
            let q = Rect::new(r.x + 5.0, r.y + 30.0 + i as f32 * 26.0, r.w - 10.0, 25.0);
            let hover = mouse && q.contains(m.0, m.1);
            if hover {
                menu.on = i;
            }
            if menu.on == i {
                ui.rect(q, 3.0, soft(if ok.is_ok() { acc } else { MUTED }, 0.18));
                if (hover && ui.input.mouse_pressed) || hit(BTN_A) {
                    moves.push((menu.of, *to));
                }
            }
            ui.text(q.x + 9.0, q.y + 4.5, 12.5, false, label, if ok.is_ok() { INK } else { DIM });
            if let Err(why) = ok {
                let lw = ui.measure(12.5, false, label).0;
                let why = fit(ui, 10.5, false, why, q.w - lw - 30.0);
                ends_at(ui, q.x + q.w - 8.0, q.y + 6.5, 10.5, &why, soft(BAD, 0.85));
            }
        }
        let away = mouse && (ui.input.mouse_pressed || ui.input.right_pressed) && !r.contains(m.0, m.1);
        if !moves.is_empty() || away || hit(BTN_B) || all.is_empty() || !live {
            b.menu = None;
        }
    } else if live {
        if let (Some(t), true) = (on, by_pad) {
            if hit(BTN_A) {
                b.menu = Some(Menu { of: t, at: (b.on_at.0 - 60.0, b.on_at.1 + 12.0), on: 0 });
            } else if hit(BTN_X) {
                moves.push((t, To::Ground));
            } else if let (true, Some((_, at))) = (hit(BTN_Y), v.at(t)) {
                moves.push((t, v.other(at)));
            }
        }
        out.close = hit(BTN_B);
        // mouse: pull it somewhere, click twice for the best place, the right button for all places
        if mouse && ui.input.mouse_pressed {
            b.drag = on.map(|what| Drag { what, from: m, moved: false });
            if let Some(t) = on {
                if b.click.1 == Some(t) && ui.input.now - b.click.0 < 0.35 {
                    if let Some((to, _, _)) = best(t) {
                        moves.push((t, to));
                    }
                    (b.drag, b.click) = (None, (0.0, None));
                } else {
                    b.click = (ui.input.now, Some(t));
                }
            }
        }
        if let (true, Some(t), true) = (mouse, on, ui.input.right_pressed) {
            (b.menu, b.drag) = (Some(Menu { of: t, at: (m.0 + 4.0, m.1 + 4.0), on: 0 }), None);
        }
        if let (true, Some(d)) = (mouse, &mut b.drag) {
            d.moved |= (m.0 - d.from.0).hypot(m.1 - d.from.1) > 6.0;
            // beside the sheets is the world: there it is put down
            let over = under(m);
            let to = over.map(|n| n.to).or_else(|| (!out.over).then_some(To::Ground)).filter(|t| v.at(d.what).is_some_and(|a| a.1 != *t));
            if let (true, Some(to)) = (d.moved, to) {
                let ok = may(d.what, to);
                let r = over.map_or(Rect::default(), |n| if n.col == 1 { nodes.iter().find(|z| z.spot == Spot::Zone(n.to)).map_or(n.r, |z| z.r) } else { n.r });
                drop_here = Some((r, ok.is_ok(), ok.err().unwrap_or_else(|| v.called(to))));
                if ui.input.mouse_released || !ui.input.mouse_down {
                    moves.push((d.what, to));
                }
            }
            if d.moved {
                let name = v.at(d.what).map_or(String::new(), |a| a.0.name.clone());
                let (good, say) = drop_here.as_ref().map_or((true, ""), |d| (d.1, d.2.as_str()));
                if let Some((r, ok, _)) = drop_here.as_ref().filter(|d| d.0.w > 0.0) {
                    ui.rect_grad(*r, 3.0, [0.0; 4], [0.0; 4], 1.5, soft(if *ok { GOOD } else { BAD }, 0.9), 0.0);
                }
                let gw = ui.measure(13.0, false, &name).0.max(ui.measure(11.0, false, say).0) + 22.0;
                let g = Rect::new((m.0 + 12.0).min(vp.x + vp.w - gw - 4.0), m.1 + 8.0, gw, if say.is_empty() { 27.0 } else { 43.0 });
                ui.rect_grad(g, 3.0, rgba(20, 21, 20, 0.96), rgba(16, 17, 16, 0.96), 1.0, soft(acc, 0.5), 10.0);
                ui.text(g.x + 11.0, g.y + 5.0, 13.0, false, &name, INK);
                ui.text(g.x + 11.0, g.y + 23.0, 11.0, false, say, if good { GOOD } else { BAD });
            }
            if ui.input.mouse_released || !ui.input.mouse_down {
                b.drag = None;
            }
        }
    }
    out.moves = moves;

    // ---- about what is pointed at, and the buttons
    let (ix, iy, iw) = (right.x + 14.0, right.y + right.h - INFO + 8.0, right.w - 28.0);
    ui.rect(Rect::new(right.x + 10.0, iy - 8.0, right.w - 20.0, 1.0), 0.0, soft(RULE, a));
    if let Some((r, _)) = faint.or(on).and_then(|t| v.at(t)) {
        let food = if r.kcal > 0.0 { format!("  ·  {:.0} kcal", r.kcal) } else { String::new() };
        let line = fit(ui, 11.5, false, &format!("{}  ·  {}  ·  {}  ·  {:.1} L{food}", r.name, r.note, kilos(r.kg), r.litres), iw);
        ui.text(ix, iy, 11.5, false, &line, soft(INK, a));
        if let Some((_, label, ok)) = best(r.what) {
            let s = match ok { Ok(()) => format!("{}:  {label}", if by_pad { "A twice" } else { "E or double click" }), Err(why) => why };
            let s = fit(ui, 11.0, false, &s, iw);
            ui.text(ix, iy + 17.0, 11.0, false, &s, soft(MUTED, a));
        }
    } else {
        ui.text(ix, iy + 6.0, 11.5, false, if v.zones.iter().all(|z| z.rows.is_empty()) { "nothing within reach" } else { "point at something" }, soft(DIM, a));
    }
    let hints: &[(&str, &str)] = if by_pad { &[("LB RB", "next part"), ("X", "put down"), ("Y", "other hand"), ("A", "move to"), ("B", "close")] } else { &[("F", "other hand"), ("G", "put down"), ("Drag", "move"), ("Right click", "move to"), ("Tab", "close")] };
    let wide = |ui: &mut UiCtx, n: usize| hints.iter().skip(n).map(|(k, d)| ui.measure(11.5, true, k).0 + ui.measure(11.5, false, d).0 + 24.0).sum::<f32>() - 18.0;
    let skip = (0..hints.len()).find(|n| wide(ui, *n) < vp.w - 24.0).unwrap_or(hints.len() - 1);
    let mut hx = vp.x + (vp.w - wide(ui, skip)) * 0.5;
    for (k, d) in hints.iter().skip(skip) {
        ui.text_shadow(hx, vp.y + vp.h - 24.0, 11.5, true, k, soft(acc, a));
        hx += ui.measure(11.5, true, k).0 + 6.0;
        ui.text_shadow(hx, vp.y + vp.h - 24.0, 11.5, false, d, soft(INK, 0.85 * a));
        hx += ui.measure(11.5, false, d).0 + 18.0;
    }
}

// ---------------------------------------------------------------- while playing
pub struct Seen<'a> {
    pub hint: Option<(&'static str, String, bool)>, // hands.rs
    pub mark: Option<(f32, f32)>,                   // where that thing is on the screen
    pub view: &'a View,
}
pub fn hud(ui: &mut UiCtx, p: usize, vp: Rect, s: &Seen) {
    let a = 1.0 - ui.state.players[p].bag.anim;
    if a < 0.02 {
        return;
    }
    let acc = PLAYER_COLORS[p];
    let by_pad = ui.state.players[p].input_mode == InputMode::Gamepad;
    ui.scope_viewport(p, vp, |ui| {
        let cx = vp.x + vp.w * 0.5;
        let mut y = vp.y + vp.h - 30.0;
        let v = s.view;
        let l = v.hunger.level();
        if l != Level::Fed {
            let c = soft(hungry(l), a);
            let t = says(&v.hunger);
            let t = format!("{}{}", t[..1].to_uppercase(), &t[1..]);
            ui.rect(Rect::new(vp.x + 20.0, y + 5.0, 7.0, 7.0), 3.5, c);
            ui.text_shadow(vp.x + 34.0, y, 12.5, true, &t, c);
        }
        if v.both {
            let name = v.hands[0].as_ref().or(v.hands[1].as_ref()).map_or("", |r| r.name.as_str());
            let t = format!("{name}  ·  both hands");
            let w = ui.measure(12.5, false, &t).0;
            ui.text_shadow(cx - w * 0.5, y, 12.5, false, &t, soft(INK, 0.85 * a));
            y -= 26.0;
        } else if v.hands.iter().any(|h| h.is_some()) {
            // each hand on its side
            let n = |k: usize| v.hands[k].as_ref().map_or(("-", soft(DIM, 0.85 * a)), |r| (r.name.as_str(), soft(INK, 0.85 * a)));
            let w = ui.measure(12.5, false, n(0).0).0;
            ui.text_shadow(cx - 16.0 - w, y, 12.5, false, n(0).0, n(0).1);
            ui.rect(Rect::new(cx - 0.5, y + 3.0, 1.0, 11.0), 0.0, soft(INK, 0.35 * a));
            ui.text_shadow(cx + 16.0, y, 12.5, false, n(1).0, n(1).1);
            y -= 26.0;
        }
        if let Some((_, f)) = v.work {
            ui.rect(Rect::new(cx - 60.0, y + 14.0, 120.0, 3.0), 1.5, soft(RULE, a));
            ui.rect(Rect::new(cx - 60.0, y + 14.0, 120.0 * f, 3.0), 1.5, soft(acc, a));
            y -= 22.0;
        }
        let Some((verb, what, can)) = &s.hint else { return };
        if let Some(m) = s.mark {
            let c = soft(if *can { acc } else { BAD }, 0.85 * a);
            ui.rect_grad(Rect::new(m.0 - 3.5, m.1 - 3.5, 7.0, 7.0), 3.5, c, c, 1.0, rgba(10, 10, 10, 0.6 * a), 4.0);
        }
        let text = if !*can || verb.is_empty() { what.clone() } else if what.is_empty() { verb.to_string() } else { format!("{verb}  {what}") };
        let text = fit(ui, 13.5, false, &text, vp.w - 80.0);
        let kw = if *can { 30.0 } else { 0.0 };
        let x = cx - (ui.measure(13.5, false, &text).0 + kw) * 0.5;
        if *can {
            let key = if by_pad { "X" } else { "E" };
            let c = rgba(16, 17, 16, 0.78 * a);
            ui.rect_grad(Rect::new(x, y - 3.0, 21.0, 21.0), 4.0, c, c, 1.0, soft(acc, 0.8 * a), 0.0);
            let w = ui.measure(12.5, true, key).0;
            ui.text(x + 10.5 - w * 0.5, y, 12.5, true, key, soft(INK, a));
        }
        ui.text_shadow(x + kw, y, 13.5, false, &text, if *can { soft(INK, a) } else { [0.86, 0.66, 0.58, 0.95 * a] });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creator::stage::{Item, Shape};
    use crate::gamepad::Gamepads;
    use crate::keys_test::Try;
    use crate::ui_gpu::UiRenderer;
    use crate::ui_kit::{SplitLayout, UiInput, UiState};
    use glam::{Quat, Vec3};

    // the screen over a plain background, as a picture
    fn shot(gpu: &crate::Gpu, (w, h): (u32, u32), name: &str, st: &mut UiState, pads: &Gamepads, inp: UiInput, frames: usize, mut f: impl FnMut(&mut UiCtx)) {
        let d = &gpu.device;
        let bg: Vec<u8> = (0..w * h).flat_map(|i| { let y = (i / w) as f32 / h as f32; [(96.0 - 50.0 * y) as u8, (116.0 - 46.0 * y) as u8, (104.0 - 62.0 * y) as u8, 255] }).collect();
        let tex = |format, usage| d.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[] });
        let fill = |t: &wgpu::Texture| gpu.queue.write_texture(t.as_image_copy(), &bg, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        let world = tex(wgpu::TextureFormat::Rgba8UnormSrgb, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        let target = tex(wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC);
        fill(&world);
        fill(&target);
        let mut ug = UiRenderer::new(gpu, wgpu::TextureFormat::Rgba8Unorm, &world.create_view(&Default::default()), (w, h));
        let mut last = None;
        for _ in 0..frames {
            let mut ctx = UiCtx::begin(st, &mut ug, pads, inp, w as f32, h as f32);
            f(&mut ctx);
            last = Some(ctx.finish());
        }
        let (quads, blur) = last.unwrap();
        let bpr = (w * 4).next_multiple_of(256);
        let rb = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: (bpr * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut e = d.create_command_encoder(&Default::default());
        ug.render(gpu, &mut e, &target.create_view(&Default::default()), w, h, [1.0, 1.0, 1.0 / w as f32, 1.0 / h as f32], &quads, blur);
        e.copy_texture_to_buffer(target.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &rb, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(h) } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        gpu.queue.submit(Some(e.finish()));
        rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        crate::wait(gpu);
        let m = rb.slice(..).get_mapped_range().unwrap();
        let px: Vec<u8> = (0..h as usize).flat_map(|y| m[y * bpr as usize..y * bpr as usize + w as usize * 4].to_vec()).collect();
        std::fs::create_dir_all("out/ui").unwrap();
        crate::studio::write_png(&format!("out/ui/{name}.png"), &px, w, h);
        println!("wrote out/ui/{name}.png, {} pieces", quads.len());
    }
    // food can be eaten wherever it is, and nothing else can; E and a double click never eat
    #[test]
    fn bag_eating() {
        let row = |i: usize, name: &str, kcal: f32| Row { what: Thing::Item(i), name: name.into(), kg: 0.4, litres: 0.5, note: "light", look: Look::Plain, wear: false, bag: false, far: 0.0, kcal };
        let v = View {
            hands: [Some(row(1, "Cheese", 800.0)), None],
            both: false,
            back: None,
            strong: 1,
            load: goods::Load { kg: 0.4, felt: 0.4, easy: 15.0, gait: 2, pace: 1.0 },
            hunger: Hunger::default(),
            zones: vec![
                Zone { to: To::Bag(0), name: "Backpack".into(), sub: "on the back", room: Some((1.0, 35.0)), kg: 1.0, mine: true, rows: vec![row(2, "Tin of beans", 400.0), row(3, "Torch", 0.0)] },
                Zone { to: To::Ground, name: "Ground".into(), sub: "within reach", room: None, kg: 0.0, mine: false, rows: vec![row(4, "Bread", 900.0)] },
            ],
            work: None,
            next: vec![],
        };
        let eats = |i: usize, may: May| v.choices(Thing::Item(i), may).into_iter().find(|c| c.0 == To::Eat);
        let all = |_: Thing, _: To| Ok(());
        assert!([1, 2, 4].iter().all(|i| eats(*i, &all).is_some_and(|c| c.1 == "Eat" && c.2.is_ok())) && eats(3, &all).is_none());
        // everything is full: eating is all that goes, and still it has to be chosen
        let full = |_: Thing, to: To| if to == To::Eat { Ok(()) } else { Err("full".to_string()) };
        assert_eq!(v.choices(Thing::Item(4), &full)[0].0, To::Eat);
        assert!(v.best(Thing::Item(4), &full).is_some_and(|c| c.0 != To::Eat && c.2.is_err()));
        let mut b = BagUi::default();
        b.point(Thing::Item(4), None);
        assert_eq!(b.key(&v, 'E', &full), None);
        assert!(b.key(&v, 'E', &all).is_some_and(|k| k.1 == To::Bag(0)));
    }
    #[test]
    fn bag_screen() {
        needs!(Assets);
        let mut t = Try::new();
        let s = &mut t.sc;
        s.stage.items.clear();
        let mut add = |n: &str, place: Place, x: f32, z: f32| {
            let (k, shape, tint) = goods::ware(n).unwrap();
            let p = s.place + glam::Vec2::new(x, z);
            let mut i = Item::new(k, shape, Vec3::new(p.x, crate::world::terrain_h(p.x, p.y) + 0.1, p.y), tint);
            (i.place, i.rot) = (place, Quat::IDENTITY);
            s.stage.items.push(i);
            s.stage.items.len() - 1
        };
        let pack = add("Backpack", Place::Back, 0.0, 0.0);
        add("Tin of beans", Place::In(pack), 0.0, 0.0);
        let tin = add("Tin of beans", Place::In(pack), 0.0, 0.0);
        add("Water bottle", Place::In(pack), 0.0, 0.0);
        add("Torch", Place::In(pack), 0.0, 0.0);
        let bag = add("Duffle", Place::Loose, 0.5, 0.8);
        add("Crowbar", Place::In(bag), 0.0, 0.0);
        add("Tin of beans", Place::In(bag), 0.0, 0.0);
        let axe = add("Hand axe", Place::Loose, 0.9, 0.2);
        add("Crate", Place::Loose, -0.9, 1.2);
        let gen = add("Generator", Place::Loose, -1.2, -0.9);
        let k = goods::Kind { look: Look::Forest(0), ..goods::Kind::plain("Branch", 1.2, 6.0) };
        s.stage.items.push(Item::new(k, Shape::Stick(Vec3::new(0.6, 0.03, 0.03)), Vec3::new(s.place.x + 1.0, crate::world::terrain_h(s.place.x + 1.0, s.place.y), s.place.y), [0.3; 3]));
        // the duffle and the axe are taken for real
        s.act.hands.mine = true;
        for (i, k) in [(bag, 1), (axe, 0)] {
            println!("{:?}", hands::order(&mut t.sc, Thing::Item(i), To::Hand(k)));
            let t0 = t.t;
            while t.t < t0 + 6.0 && (t.sc.act.busy() || !t.sc.act.hands.idle() || t.t < t0 + 0.1) { t.go(glam::Vec2::ZERO, None, 1, 0.05); }
            println!("{:?} {:?}", t.sc.act.said, t.sc.act.hands.item(k));
        }
        let s = &t.sc;
        let v = view(s);
        println!("{v:#?}");
        assert!(v.hands[1].as_ref().is_some_and(|r| r.name == "Duffle") && v.hands[0].as_ref().is_some_and(|r| r.name == "Hand axe"));
        assert!(v.back.is_some() && v.zones.iter().map(|z| (z.name.as_str(), z.rows.len())).eq([("Backpack", 4), ("Duffle", 2), ("Ground", 3)]));
        let may = |t: Thing, to: To| hands::may(s, t, to);
        for i in [tin, axe, gen, bag, pack] {
            println!("{}: {:?}", s.stage.items[i].kind.name, v.choices(Thing::Item(i), &may));
        }
        // the best places
        assert_eq!(v.choices(Thing::Item(axe), &may)[0].0, To::Bag(pack));
        assert!(v.choices(Thing::Item(tin), &may).iter().all(|c| c.2.is_err()), "both hands are full: nothing comes out of a bag");
    }
    #[test]
    fn bag_pictures() {
        needs!(Card);
        let gpu = crate::init_gpu();
        let row = |i: usize, name: &str, kg: f32, l: f32, note: &'static str, look: Look| Row { what: Thing::Item(i), name: name.into(), kg, litres: l, note, look, wear: matches!(look, Look::Pack | Look::Sling), bag: matches!(look, Look::Pack | Look::Sling | Look::Duffle), far: 0.0, kcal: if name == "Tin of beans" { 400.0 } else { 0.0 } };
        let v = View {
            hands: [Some(row(5, "Duffle", 10.5, 8.0, "medium", Look::Duffle)), Some(row(8, "Hand axe", 1.3, 1.6, "light", Look::Axe))],
            both: false,
            back: Some(row(0, "Backpack", 3.4, 9.0, "light", Look::Pack)),
            strong: 1,
            load: goods::Load { kg: 15.2, felt: 14.2, easy: 15.0, gait: 2, pace: 1.0 },
            hunger: Hunger { kcal: 400.0, starved: 0.0 },
            zones: vec![
                Zone { to: To::Bag(0), name: "Backpack".into(), sub: "on the back", room: Some((2.2, 35.0)), kg: 3.4, mine: true, rows: vec![row(1, "Tin of beans", 0.45, 0.5, "light", Look::Plain), row(2, "Tin of beans", 0.45, 0.5, "light", Look::Plain), row(3, "Water bottle", 0.8, 0.9, "light", Look::Plain), row(4, "Torch", 0.35, 0.3, "light", Look::Torch)] },
                Zone { to: To::Bag(5), name: "Duffle".into(), sub: "in the left hand", room: Some((19.2, 50.0)), kg: 10.5, mine: true, rows: vec![row(6, "Crowbar", 2.4, 1.2, "light", Look::Bar), row(7, "Toolbox", 7.0, 18.0, "medium", Look::Toolbox)] },
                Zone { to: To::Ground, name: "Ground".into(), sub: "within reach", room: None, kg: 0.0, mine: false, rows: vec![row(9, "Crate", 14.0, 60.0, "large", Look::Plain), row(10, "Generator", 42.0, 90.0, "very large", Look::Motor), row(11, "Branch", 1.2, 6.0, "light", Look::Forest(0)), row(12, "Stone", 0.9, 0.5, "light", Look::Forest(1)), row(13, "Sling", 0.5, 2.0, "light", Look::Sling)] },
            ],
            work: Some((Thing::Item(3), 0.6)),
            next: vec![Thing::Item(11)],
        };
        let may = |t: Thing, to: To| match (t, to) { (Thing::Item(6), To::Bag(0)) => Err("too long for the Backpack".into()), (_, To::Hand(k)) => Err(format!("the {} is full", ["left hand", "right hand"][k])), _ => Ok(()) };
        let mut pads = Gamepads::new();
        pads.pads[0].connected = true;
        pads.pads[1].connected = true;
        let inp = |m: (f32, f32)| UiInput { mouse: m, dt: 1.0 / 60.0, now: 3.0, ..Default::default() };
        let hint = || Some(("Take", "Crowbar, 2.4 kg, right hand".to_string(), true));
        // 1: mouse, the whole screen. 2: the list of places. 3 and 4: two players, side by side and one above the other, controllers. 5: while playing
        for (name, split, size, by_pad, open) in [("bag_mouse", SplitLayout::Single, (1600, 900), false, true), ("bag_list", SplitLayout::Single, (1600, 900), false, true), ("bag_split_v", SplitLayout::SplitV2, (1600, 900), true, true), ("bag_split_h", SplitLayout::SplitH2, (1600, 900), true, true), ("hud", SplitLayout::Single, (1600, 900), false, false)] {
            let mut st = UiState::new();
            st.split = split;
            for p in &mut st.players {
                p.input_mode = if by_pad { InputMode::Gamepad } else { InputMode::Kbm };
                p.bag.open = open;
            }
            st.players[0].bag.mouse = (1330.0, 262.0);
            if by_pad {
                st.players[0].bag.point(Thing::Item(6), Some((560.0, 300.0)));
            }
            let mut n = 0;
            shot(&gpu, size, name, &mut st, &pads, inp((1330.0, 262.0)), 90, |ui| {
                n += 1;
                if name == "bag_list" && n == 60 {
                    ui.state.players[0].bag.point(Thing::Item(6), Some((1250.0, 280.0)));
                }
                let (vps, vpn) = split.viewports(size.0 as f32, size.1 as f32);
                for &(p, vp) in &vps[..vpn] {
                    hud(ui, p, vp, &Seen { hint: hint(), mark: Some((820.0, 560.0)), view: &v });
                    draw(ui, p, vp, &v, &may);
                }
                ui.draw_split_dividers(split);
            });
        }
    }
}
