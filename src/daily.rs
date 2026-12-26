// Living hour by hour, for whoever is played: what they need, and what the things round them are good for. E before a bed, a stove or a bath tub in
// their own home, in a shop, an inn or where they work opens a list (ui_talk.rs draws it and hears the keys); what is chosen from it takes its time, and
// that goes by in seconds. How long things take and what they give is said by the cards of worldsim/life (docs/DAILY_LIFE.md), as for everybody else.
//   needs: 1 good, 0 as bad as can be. Food is what is in the stomach (hunger.rs)
//   money: the books pay everybody their day as usual (worldsim: ledger.rs). What this day brought more or less than that is told to them at midnight
use super::folk::{self, Folk};
use super::seat::Seat;
use crate::creator::settle::Settle;
use crate::creator::Scene;
use crate::hunger::FULL;
use crate::ui_kit::{rgba, Rect, UiCtx, PLAYER_COLORS};
use crate::facades::Wares;
use crate::houses::Use;
use crate::{houses, inside, things, today, towns, world};
use glam::{Vec2, Vec3};
use worldsim::household::cards::{cards, FOOD, GROCERIES};
use worldsim::people::book::CROWNS;
use worldsim::grid::hash;
use worldsim::people::lineage::{Side, What, FACE};
use worldsim::people::doings::cards::{key, ways, PIECES};

pub const MANY: usize = 7;
pub const NAMES: [&str; MANY] = ["Food", "Sleep", "Toilet", "Wash", "Company", "Fun", "Comfort"];
const SLEEP: usize = 1;
const TOILET: usize = 2;
const WASH: usize = 3;
pub const COMPANY: usize = 4;
const COMFORT: usize = 6;
// what goes in an hour, awake (worldsim: household/choose.rs has the same)
const FALLS: [f32; MANY] = [0.0, 0.0535, 0.105, 0.032, 0.035, 0.05, 0.045];
const RESTS: f32 = 0.125; // and what an hour of sleep gives
const LOW: f32 = 0.18; // from here on they feel it
const PANTRY: f32 = 20.0; // portions, no more fit into a kitchen
const NONE: u32 = u32::MAX;
const FED: f32 = 5.0; // crowns for food in a day that the books have counted already
const HOURS: f32 = 8.0; // of a day's work
const WARNED: u8 = 5; // so many days of work missed in a row, and it is gone

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Daily {
    pub need: [f32; MANY],
    pub pantry: f32, // portions of food at home
    pub money: f32,  // crowns made or spent since the last midnight: the books do not know of it yet
    pub worked: f32, // hours, today
    food: f32,       // crowns of it that went for food
    pub missed: u8,
    pub day: i32,    // the last day they lived. -1: none yet
    told: u8,        // which needs they have heard of, a bit each
    owed: Option<f32>, // told to the books, but not yet to be seen in them
}
impl Default for Daily {
    fn default() -> Daily {
        Daily { need: [0.75, 0.9, 0.7, 0.7, 0.6, 0.55, 0.7], pantry: 5.0, money: 0.0, worked: 0.0, food: 0.0, missed: 0, day: -1, told: 0, owed: None }
    }
}
impl Daily {
    pub fn text(&self) -> String {
        let n: Vec<String> = self.need.iter().map(|n| format!("{n:.3}")).collect();
        format!("{} {:.2} {:.2} {:.2} {} {}", n.join(" "), self.pantry, self.money, self.worked, self.missed, self.day)
    }
    pub fn read(t: &str) -> Option<Daily> {
        let v: Vec<f32> = t.split_whitespace().map(|x| x.parse().ok().filter(|x: &f32| x.is_finite())).collect::<Option<_>>()?;
        (v.len() == MANY + 5).then(|| Daily { need: std::array::from_fn(|k| v[k].clamp(0.0, 1.0)), pantry: v[7].clamp(0.0, PANTRY), money: v[8], worked: v[9], food: 0.0, missed: v[10] as u8, day: v[11] as i32, told: 0, owed: None })
    }
    pub fn gets(&mut self, k: usize, much: f32) {
        self.need[k] = (self.need[k] + much).clamp(0.0, 1.0);
    }
    // how they feel, 0 to 1: what is worst counts most
    pub fn mood(&self) -> f32 {
        let worst = self.need.iter().fold(1.0f32, |a, n| a.min(*n));
        0.5 * worst + 0.5 * self.need.iter().sum::<f32>() / MANY as f32
    }
    // what is in the purse now, in crowns
    pub fn purse(&self, player: usize) -> f32 {
        (today::mine(player).map_or(0.0, |m| m.purse) * CROWNS + self.money + self.owed.unwrap_or(0.0)).max(0.0)
    }
    // Midnight, or time has passed: what the day was worth goes into the books. They have paid for a day of work already; `lived`: whether it was one
    fn closes(&mut self, player: usize, lived: bool) {
        let paid = today::mine(player).filter(|m| lived && m.job != NONE).map_or(0.0, |m| m.pay * CROWNS);
        // (so much for food is in what the books take for a day anyway)
        let much = self.money - paid + self.food.min(FED);
        if much.abs() > 0.01 && today::does(player, What::Day(much / CROWNS), 0.0) {
            self.owed = Some(much);
        }
        (self.money, self.worked, self.food) = (0.0, 0.0, 0.0);
    }
    // time has gone by without them (family.rs), and they get up at home, rested
    pub fn wakes(&mut self, player: usize, day: i32) {
        self.closes(player, false);
        *self = Daily { day, owed: self.owed, pantry: self.pantry.max(3.0), ..Default::default() };
    }
}
fn workday(day: i32) -> bool {
    day.rem_euclid(7) < 5
}
// a day's work, in crowns: the books pay every day of the year alike
fn wage(pay: f32) -> f32 {
    pay * CROWNS * 7.0 / 5.0
}

// ---------------------------------------------------------------- what can be done
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum As { Plain, Sleep, Sit, Look, Work, Ask(u32), Steal(u32, bool), Talk(u32), Leave } // (Steal: from which business, and whether it is the till)
#[derive(Clone, Debug)]
pub struct Offer {
    pub line: String,  // in the list
    pub doing: String, // while they are at it
    pub mins: f32,
    pub gives: [f32; MANY],
    pub pantry: f32,
    pub crowns: f32, // it costs
    pub does: As,
}
impl Offer {
    fn new(line: &str, doing: &str, mins: f32, gives: &[(usize, f32)]) -> Offer {
        let mut o = Offer { line: line.into(), doing: doing.into(), mins, gives: [0.0; MANY], pantry: 0.0, crowns: 0.0, does: As::Plain };
        gives.iter().for_each(|g| o.gives[g.0] = g.1);
        o
    }
    // to whoever stands there as well
    pub fn talk(who: &str, id: u32) -> Offer {
        Offer::new(&format!("Talk to {who}"), "", 0.0, &[]).of(As::Talk(id))
    }
    fn of(self, does: As) -> Offer {
        Offer { does, ..self }
    }
    fn costs(self, crowns: f32) -> Offer {
        Offer { crowns, line: format!("{}, {}", self.line, sum(crowns)), ..self }
    }
    // as a card has it
    fn card(id: &str, line: &str, doing: &str) -> Option<Offer> {
        let c = cards();
        let o = &c.offers[*c.by.get(id)?];
        let mut gives = [0.0; MANY];
        gives.copy_from_slice(&o.gives[..MANY]);
        // (fun is what somebody likes about it, too)
        gives[5] += 0.3 * o.joy.max(0.0);
        let mins = (o.takes.0 + o.takes.1) * 0.5;
        let pantry = o.home[GROCERIES];
        Some(Offer { line: format!("{line}, {}", long(mins)), doing: doing.into(), mins, gives, pantry, crowns: o.costs, does: As::Plain })
    }
}
pub fn sum(crowns: f32) -> String {
    let n = crowns.round().max(0.0) as i32;
    if crowns > 0.0 && crowns < 0.95 { "less than a crown".into() } else { format!("{n} crown{}", if n == 1 { "" } else { "s" }) }
}
fn long(mins: f32) -> String {
    let m = (mins / 5.0).round().max(1.0) as i32 * 5;
    match (m / 60, m % 60) { (0, m) => format!("{m} min"), (h, 0) => format!("{h} h"), (h, m) => format!("{h} h {m}") }
}
// what they stand before
#[derive(Clone, Debug)]
pub struct Spot {
    pub name: String,
    pub under: String,
    pub at: Vec3, // where the mark is shown
    pub offers: Vec<Offer>,
    lies: Option<Settle>, // the bed
    place: Vec2,
    seat: Option<folk::Seat>,
}
// (what of the list, the words for it, and from which year on to which)
type Can = (&'static str, &'static str, &'static str, u16, u16);
const CAN: &[(&str, &[Can])] = &[
    ("fridge", &[("cold supper", "Eat bread and cheese", "Eating", 0, 9999), ("snack", "Eat a little something", "Eating", 0, 9999)]),
    ("kitchen_counter", &[("breakfast", "Eat some bread and jam", "Eating", 0, 9999), ("cup of tea", "Make a cup of tea", "Drinking tea", 0, 9999)]),
    ("cupboard", &[("breakfast", "Eat some bread and jam", "Eating", 0, 9999)]),
    ("sink", &[("wash", "Wash", "Washing", 0, 9999)]),
    ("washstand", &[("wash", "Wash", "Washing", 0, 9999), ("brush teeth", "Brush your teeth", "Brushing your teeth", 0, 9999)]),
    ("bath_tub", &[("shower", "Take a shower", "Showering", 1930, 9999), ("bath", "Take a hot bath", "In the bath", 0, 9999)]),
    ("toilet", &[("toilet", "Use the toilet", "Busy", 0, 9999)]),
    ("sofa", &[("nap", "Take a nap", "Napping", 0, 9999), ("lie on the sofa", "Put your feet up", "Resting", 0, 9999), ("phone", "Look at your phone", "On the phone", 2008, 9999)]),
    ("armchair", &[("read the paper", "Read the paper", "Reading the paper", 0, 9999), ("phone", "Look at your phone", "On the phone", 2008, 9999)]),
    ("bookcase", &[("read a book", "Read a book", "Reading", 0, 9999)]),
    ("desk", &[("computer game", "Play a game at the computer", "Playing", 1990, 9999), ("look things up", "Read on the net", "Reading", 1998, 9999), ("read a book", "Read a book", "Reading", 0, 1989)]),
    ("table", &[("board game", "Lay a jigsaw puzzle", "Puzzling", 0, 9999)]),
];
// the building somebody works in or lives in
fn house_of(who: u32) -> Option<u32> {
    folk::numbers().0.get(&towns::people()?.home(who)).copied()
}
fn year() -> u16 {
    worldsim::people::book::ad(today::date(today::day())).clamp(0, 9999) as u16
}
// The nearest piece of furniture before them that is good for something
pub fn spot(player: usize, sc: &Scene, folk: &Folk) -> Option<Spot> {
    let me = today::me(player)?;
    let (k, storey, room) = inside::at(sc.place, sc.act_ground())?;
    let h = &towns::get()?.solids[k as usize];
    let plan = &inside::plan_of(k)?.plan;
    let trade = h.inner?.trade;
    let here = plan.rooms.get(room?)?.what;
    let home = house_of(me) == Some(k);
    // (some shops are nobody's in the books: their number is a made-up one)
    let firm = (trade != houses::HOME).then(|| h.inner.unwrap().seed ^ towns::FIRM).filter(|f| folk::numbers().1.get(f) == Some(&k) && towns::people().is_some_and(|b| (*f as usize) < b.firms));
    let sells = plan.wares.or((trade != houses::HOME).then(|| crate::facades::wares_of(trade as usize)));
    if !home && trade == houses::HOME {
        return None;
    }
    let (p, f) = (h.mine(world::to_abs2(sc.place)), sc.world_facing());
    let look = { let w = Vec2::new(f.sin(), f.cos()); Vec2::new(w.dot(h.along), w.dot(h.back())) };
    // how far away the edge of it is, if it is before them
    // (whoever has just got up has the bed behind them)
    let far = |at: Vec2, half: Vec2, bed: bool| {
        let d = p.clamp(at - half, at + half) - p;
        let before = d.length() < 0.12 || bed && d.length() < 0.6 || d.normalize().dot(look) > 0.45;
        (before && d.length() < 0.95).then_some(d.length() - 0.25 * (at - p).normalize_or_zero().dot(look))
    };
    let models = things::all();
    let rooms = |r: u8| plan.rooms.get(r as usize).map(|r| r.what);
    let puts = plan.puts.iter().filter(|q| q.storey as usize == storey && plan.rooms.get(room.unwrap()).map(|r| r.what) == rooms(q.room)).filter_map(|q| {
        let m = &models[q.what as usize];
        let d = far(Vec2::new(q.at.x, q.at.z), houses::half_of(m.size, q.turn), m.id.starts_with("bed"))?;
        Some((d, m.id.as_str(), m.name, Vec2::new(q.at.x, q.at.z), q.at.y + m.size.y))
    });
    let floor = storey as f32 * h.inner.unwrap().high;
    let fires = plan.hearths.iter().filter(|q| q.0 as usize == storey).filter_map(|q| Some((far(q.2, Vec2::splat(0.35), false)?, "stove", "Fireplace", q.2, floor + 0.8)));
    let mut l: Vec<_> = puts.chain(fires).collect();
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    // what this home lacks has to be done some other way
    let has = |l: &[&str]| plan.puts.iter().any(|q| l.contains(&models[q.what as usize].id.as_str()));
    let lacks = [!has(&["toilet"]), !has(&["sink", "washstand", "bath_tub"]), !has(&["bed_single", "bed_double"])];
    for (_, id, name, at, top) in l {
        let mut offers = if home && !matches!(here, Use::Shop | Use::Bar | Use::Office | Use::Work) { at_home(id, folk, sc, lacks) } else { vec![] };
        if trade != houses::HOME {
            offers.extend(in_town(player, firm, sells.filter(|_| matches!(here, Use::Shop | Use::Bar)), id, folk, sc.daily.worked));
        }
        if offers.is_empty() {
            continue;
        }
        let q = h.place(at);
        // what can be opened, and what one can sit on, can be that as well
        if let Some(crate::creator::act::Thing::Item(i)) = sc.act.near {
            if sc.stage.items.get(i).is_some_and(|i| i.place == crate::creator::goods::Place::Stands) {
                offers.push(Offer::new("Look what is in it", "", 0.0, &[]).of(As::Look));
            }
        }
        let seat = if matches!(id, "sofa" | "armchair" | "chair" | "bench" | "table" | "desk") { folk.seat(sc) } else { None };
        if seat.is_some() && matches!(id, "sofa" | "armchair") {
            offers.push(Offer::new("Just sit down", "", 0.0, &[]).of(As::Sit));
        }
        let lies = id.starts_with("bed").then(|| bed(k, storey, at)).flatten();
        offers.push(Offer::new("Never mind.", "", 0.0, &[]).of(As::Leave));
        let d = &sc.daily;
        let under = match id {
            "stove" | "fridge" | "cupboard" | "kitchen_counter" if home => format!("food for {:.0} meals at home", d.pantry.floor()),
            _ if home => String::new(),
            _ => format!("you have {}", sum(d.purse(player))),
        };
        let name = match firm { Some(f) if !home => towns::people().map_or(name.to_string(), |b| b.firm(f)), _ => name.to_string() };
        return Some(Spot { name, under, at: Vec3::new(q.x, h.floor() + top.min(floor + 1.2), q.y), offers, lies, place: sc.place, seat });
    }
    None
}
// how one lies down on the bed that stands there
fn bed(k: u32, storey: usize, at: Vec2) -> Option<Settle> {
    let h = &towns::get()?.solids[k as usize];
    let l = folk::spots(k)?;
    let s = l.iter().filter(|s| s.sort == folk::Sort::Bed && s.storey as usize == storey).filter_map(|s| s.seat).min_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at))).filter(|s| s.0.distance(at) < 0.8)?;
    let abs = |q: Vec2| h.at + h.turn(q).as_dvec2();
    let yaw = |d: Vec2| { let d = h.turn(d); d.x.atan2(d.y) };
    Some(Settle { at: abs(s.0), high: s.1, way: yaw(s.2), lie: s.3, edge: (abs(s.4 .0), yaw(s.4 .1)), k: 0.0 })
}
fn sleeps(o: &mut Vec<Offer>, d: &Daily, folk: &Folk) {
    let tired = 1.0 - d.need[SLEEP];
    let hours = (tired / RESTS).clamp(1.0, 10.0);
    if tired > 0.12 {
        o.push(Offer::new(&format!("Sleep until you are rested, {}", long(hours * 60.0)), "Sleeping", hours * 60.0, &[(SLEEP, tired), (COMFORT, 0.5)]).of(As::Sleep));
    }
    let till = (7.0 - folk.hour()).rem_euclid(24.0);
    if (3.0..11.5).contains(&till) {
        o.push(Offer::new(&format!("Sleep until 7 in the morning, {}", long(till * 60.0)), "Sleeping", till * 60.0, &[(SLEEP, till * RESTS), (COMFORT, 0.5)]).of(As::Sleep));
    }
    o.push(Offer::new("Lie down for an hour", "Resting", 60.0, &[(SLEEP, 0.1), (COMFORT, 0.35)]).of(As::Sleep));
}
fn at_home(id: &str, folk: &Folk, sc: &Scene, [no_toilet, no_water, no_bed]: [bool; 3]) -> Vec<Offer> {
    let (d, y) = (&sc.daily, year());
    let mut o = vec![];
    match id {
        "stove" => {
            // (cooked and eaten: the washing-up is in it as well)
            let mins = 60.0;
            if d.pantry >= 1.0 {
                o.push(Offer { pantry: -1.0, ..Offer::new(&format!("Cook a meal and eat it, {}", long(mins)), "Cooking and eating", mins, &[(FOOD, 0.75), (5, 0.12), (COMFORT, 0.12)]) });
                o.push(Offer { pantry: -1.2, ..Offer::new("Bake a cake, 1 h 10", "Baking", 70.0, &[(FOOD, 0.35), (5, 0.4), (COMFORT, 0.05)]) });
            }
        }
        "bed_single" | "bed_double" => sleeps(&mut o, d, folk),
        _ => {}
    }
    if no_bed && matches!(id, "sofa" | "armchair" | "table" | "stove") {
        sleeps(&mut o, d, folk);
    }
    if no_toilet && matches!(id, "bed_single" | "bed_double" | "washstand" | "stove") {
        o.push(Offer::new("Use the chamber pot, 5 min", "Busy", 5.0, &[(TOILET, 1.0), (COMFORT, -0.05)]));
    }
    if no_water && id == "stove" {
        o.push(Offer::new("Wash with warm water from a bowl, 10 min", "Washing", 10.0, &[(WASH, 0.4)]));
    }
    for (of, line, doing, from, to) in CAN.iter().find(|c| c.0 == id).map_or(&[][..], |c| c.1) {
        if (*from..=*to).contains(&y) {
            o.extend(Offer::card(of, line, doing).filter(|o| o.pantry >= 0.0 || d.pantry >= -o.pantry));
        }
    }
    if o.is_empty() && matches!(id, "stove" | "fridge" | "cupboard" | "kitchen_counter") && d.pantry < 1.0 {
        o.push(Offer::new("There is nothing left to eat. A shop has food.", "", 0.0, &[]).of(As::Leave));
    }
    o
}
fn in_town(player: usize, firm: Option<u32>, sells: Option<Wares>, id: &str, folk: &Folk, worked: f32) -> Vec<Offer> {
    let (hour, week) = (folk.hour(), folk.day().rem_euclid(7));
    use Wares::*;
    let mut o = vec![];
    let counter = matches!(id, "counter" | "shop_shelf" | "shelf" | "barrel" | "crate_box" | "table" | "cupboard" | "kitchen_counter" | "stove");
    if counter {
        match sells {
            Some(Bread | Food | Dairy | Meat | Mixed) if week < 6 && (7.0..if week == 5 { 14.0 } else { 19.0 }).contains(&hour) => {
                o.push(Offer { pantry: 4.0, ..Offer::new("Buy food for four meals, 10 min", "Shopping", 10.0, &[(COMPANY, 0.03)]).costs(5.0) });
                o.push(Offer { pantry: 10.0, ..Offer::new("Buy food for ten meals, 20 min", "Shopping", 20.0, &[(COMPANY, 0.04)]).costs(12.0) });
                o.push(Offer::new("Buy a roll and eat it, 5 min", "Eating", 5.0, &[(FOOD, 0.3)]).costs(1.0));
            }
            Some(Bread | Food | Dairy | Meat | Mixed) => o.push(Offer::new("Nobody serves you at this hour.", "", 0.0, &[]).of(As::Leave)),
            Some(Table) if hour >= 7.0 || hour < 1.0 => {
                o.push(Offer::new("Eat a hot meal, 45 min", "Eating", 45.0, &[(FOOD, 0.75), (5, 0.2), (COMPANY, 0.15), (COMFORT, 0.1)]).costs(5.0));
                o.push(Offer::new("Drink something with the others, 1 h 30", "Drinking", 90.0, &[(5, 0.45), (COMPANY, 0.4), (TOILET, -0.25), (SLEEP, -0.03)]).costs(4.0));
            }
            _ => {}
        }
    }
    let (Some(m), Some(firm)) = (today::mine(player), firm) else { return o };
    // what is not theirs. Whether anybody sees it, and what stays behind of it, is said when it is done
    if counter && sells.is_some() {
        if (7.0..19.0).contains(&hour) {
            o.push(Offer::new("Slip something into your pocket", "Looking round", 3.0, &[]).of(As::Steal(firm, false)));
        } else if !(6.0..21.0).contains(&hour) {
            o.push(Offer::new("Break open the till, 20 min", "At the till", 20.0, &[]).of(As::Steal(firm, true)));
        }
    }
    if m.job == firm {
        let left = (HOURS - worked).min(20.0 - hour);
        if (5.0..19.0).contains(&hour) && left > 0.4 {
            o.push(Offer::new(&format!("Work for {}, {}", long(left * 60.0), sum(wage(m.pay) * left / HOURS)), "Working", left * 60.0, &[(COMPANY, 0.12), (COMFORT, -0.1), (5, -0.05)]).of(As::Work));
            if left > 4.5 {
                o.push(Offer::new(&format!("Work for 4 h, {}", sum(wage(m.pay) * 4.0 / HOURS)), "Working", 240.0, &[(COMPANY, 0.06), (COMFORT, -0.05)]).of(As::Work));
            }
            o.push(Offer::new("Eat something with the others, 25 min", "Eating", 25.0, &[(FOOD, 0.5), (COMPANY, 0.1), (5, 0.05)]).costs(2.0));
            o.push(Offer::new("Use the toilet, 5 min", "Busy", 5.0, &[(TOILET, 1.0)]));
        }
    } else if (6.0..19.0).contains(&hour) {
        o.push(Offer::new("Ask for work here", "Asking", 0.0, &[]).of(As::Ask(firm)));
    }
    o
}
// ---------------------------------------------------------------- doing it
#[derive(Clone, Debug)]
pub struct Doing {
    pub offer: Offer,
    pub t: f32,    // seconds of it that are over
    pub secs: f32, // and how many there are
    from: Vec2,
    settled: bool,
}
impl Doing {
    pub fn part(&self) -> f32 {
        (self.t / self.secs).clamp(0.0, 1.0)
    }
}
// Once a step, for whoever plays: time passes for them, and what they have chosen is done. What the screen is to say
pub fn step(me: &mut Seat, sc: &mut Scene, folk: &mut Folk, dt: f32) -> Option<String> {
    let who = me.who;
    if today::me(who).is_none() || sc.hunger.dead() {
        (me.talk.thing, me.talk.doing) = (None, None);
        return None;
    }
    let mut says = None;
    // ---- the day
    let day = folk.day();
    if sc.daily.day < 0 {
        sc.daily.day = day;
    }
    if day != sc.daily.day {
        let was = sc.daily.day;
        let job = today::mine(who).is_some_and(|m| m.job != NONE);
        if job && day == was + 1 && workday(was) {
            sc.daily.missed = if sc.daily.worked < 1.0 { sc.daily.missed + 1 } else { 0 };
            if sc.daily.missed >= WARNED {
                sc.daily.missed = 0;
                if today::does(who, What::Quits, 0.0) {
                    says = Some("You have not been at work for days: somebody else has it now".to_string());
                }
            } else if sc.daily.missed >= 2 {
                says = Some(format!("You were not at work, {} days in a row", sc.daily.missed));
            }
        }
        sc.daily.closes(who, true);
        sc.daily.day = day;
    }
    if sc.daily.owed.is_some() && today::known(day) {
        sc.daily.owed = None;
    }
    // ---- what goes by itself
    let asleep = me.talk.doing.as_ref().is_some_and(|d| d.offer.does == As::Sleep);
    let hours = dt / folk::HOUR + me.talk.doing.as_ref().map_or(0.0, |d| d.offer.mins / 60.0 * (dt / d.secs).min(1.0));
    let slow = match me.talk.doing.as_ref().map(|d| d.offer.does) { Some(As::Sleep) => 0.35, Some(_) => 0.6, None => 1.0 };
    for k in 1..MANY {
        let rate = match k {
            SLEEP if asleep => 0.0,
            COMFORT if sc.settle.is_some() => -0.5, // (they sit)
            _ => FALLS[k] * slow,
        };
        sc.daily.gets(k, -rate * hours);
    }
    sc.daily.need[FOOD] = sc.hunger.share();
    for k in 1..MANY {
        let n = sc.daily.need[k];
        if n > LOW + 0.12 {
            sc.daily.told &= !(1 << k);
        } else if n < LOW && sc.daily.told & 1 << k == 0 {
            sc.daily.told |= 1 << k;
            says = Some(["", "You can hardly keep your eyes open", "You need a toilet, soon", "You should wash", "You feel alone. Talk to somebody", "You are bored", "Everything aches. Sit down for a while"][k].to_string());
        }
    }
    if sc.daily.need[TOILET] <= 0.0 {
        sc.daily.need[TOILET] = 0.9;
        sc.daily.need[WASH] = 0.0;
        sc.daily.gets(COMFORT, -0.4);
        says = Some("Too late. You need to wash".into());
    }
    if sc.daily.need[SLEEP] <= 0.0 && me.talk.doing.is_none() && me.ride.is_none() && sc.on_their_feet() {
        me.talk.thing = None;
        let _ = sc.world_death(1);
        me.talk.doing = Some(Doing { offer: Offer::new("", "Asleep where you stood", 240.0, &[(SLEEP, 0.4), (COMFORT, -0.3)]).of(As::Sleep), t: 0.0, secs: 9.0, from: sc.place, settled: false });
        return Some("You fall asleep where you stand".into());
    }
    // ---- the list
    if let Some(s) = &me.talk.thing {
        if s.place.distance(sc.place) > 1.0 {
            me.talk.closes();
        } else if let Some(c) = me.talk.chosen() {
            let s = me.talk.thing.take().unwrap();
            me.talk.closes();
            if let Some(o) = s.offers.get(c).cloned() {
                says = begins(me, sc, folk, &s, o).or(says);
            }
        }
    }
    // ---- and what they are at
    let Some(mut d) = me.talk.doing.take() else { return says };
    if let As::Ask(firm) = d.offer.does {
        // (whether they take somebody on is worked out in the books)
        let Some(r) = today::would(who, What::Works(firm), folk.hour()) else {
            me.talk.doing = Some(d);
            return says;
        };
        return Some(match r {
            Ok(()) => {
                today::does(who, What::Works(firm), folk.hour());
                sc.daily.missed = 0;
                "They take you. Come to work here on weekdays".into()
            }
            Err(why) => format!("No work here: {why}"),
        });
    }
    if let (As::Steal(firm, till), true) = (d.offer.does, d.t + dt >= d.secs) {
        return Some(steals(who, firm, till, me.watched, folk));
    }
    let stops = std::mem::take(&mut me.talk.stops) || d.from.distance(sc.place) > 2.2 || d.settled && sc.settle.is_none();
    let step = (dt / d.secs).min(1.0 - d.part());
    d.t += dt;
    me.talk.passed += d.offer.mins / 60.0 * step;
    for k in 0..MANY {
        let much = d.offer.gives[k] * step;
        if k == FOOD { sc.hunger.eat(much * FULL) } else { sc.daily.gets(k, much) }
    }
    if d.offer.does == As::Work {
        let h = d.offer.mins / 60.0 * step;
        sc.daily.worked += h;
        sc.daily.money += today::mine(who).map_or(0.0, |m| wage(m.pay)) * h / HOURS;
    }
    if stops || d.t >= d.secs {
        if d.settled {
            sc.get_up();
        } else if sc.world_ragdoll_state() == "fall" {
            let _ = sc.world_death(1);
        }
        return match d.offer.does {
            As::Work => Some(format!("{} of work: {} earned today", long(sc.daily.worked * 60.0), sum(sc.daily.money))),
            _ => says,
        };
    }
    if !d.settled && sc.settle.is_none() && sc.on_their_feet() && (d.t / 2.6).fract() < dt / 2.6 {
        let _ = sc.world_emote(if d.offer.does == As::Work { [8, 12, 9] } else { [8, 12, 8] }[(d.t / 2.6) as usize % 3]);
    }
    me.talk.doing = Some(d);
    says
}
// What of it stays behind goes by the cards of worldsim/ways, but for the face: that is seen by whoever stands there
fn steals(who: usize, firm: u32, till: bool, watched: bool, folk: &Folk) -> String {
    let Some(w) = ways().by(key(if till { "burglary" } else { "pilfering" })) else { return "Nothing there".into() };
    let mut seed = (folk.clock * 3600.0) as u32 ^ firm.wrapping_mul(0x9e37_79b9) ^ (who as u32) << 30;
    let mut f = || { seed = hash(seed); (seed >> 8) as f32 / (1u32 << 24) as f32 };
    let mut left = w.leaves.iter().filter(|l| PIECES[l.piece].word != "face" && f() < l.p).fold(0u16, |o, l| o | 1 << l.piece);
    // (in daylight whoever is about looks where the goods are, but not all the time)
    let seen = watched && f() < 0.6;
    if seen {
        left |= FACE;
    }
    let much = if till { 0.03 + 0.09 * f() } else { 0.0008 + 0.0022 * f() };
    if !today::does(who, What::Takes { way: w.key, of: Side::Firm(firm), much, left }, folk.hour()) {
        return "Nothing there".into();
    }
    let got = if till { "You have what was in the till".to_string() } else { format!("You have something worth {} at most", sum(much * CROWNS)) };
    if seen { format!("{got}. Somebody saw you") } else { got }
}
fn begins(me: &mut Seat, sc: &mut Scene, folk: &mut Folk, s: &Spot, o: Offer) -> Option<String> {
    let mut settled = false;
    let mut sit = |me: &mut Seat, sc: &mut Scene| if let Some(q) = s.seat {
        folk.sit(me.who, q.0);
        sc.sit_down(q.1);
        me.seat = Some(q);
        settled = true;
    };
    match o.does {
        As::Leave => return None,
        As::Talk(id) => {
            me.talks_to = Some(id);
            return None;
        }
        As::Sit => {
            sit(me, sc);
            return None;
        }
        As::Look => {
            crate::creator::act::use_it(sc, None);
            return None;
        }
        _ => {}
    }
    if o.crowns > sc.daily.purse(me.who) {
        return Some(format!("You have only {}", sum(sc.daily.purse(me.who))));
    }
    sc.daily.money -= o.crowns;
    if o.gives[FOOD] > 0.0 || o.pantry > 0.0 {
        sc.daily.food += o.crowns;
    }
    sc.daily.pantry = (sc.daily.pantry + o.pantry).clamp(0.0, PANTRY);
    match (&s.lies, o.does) {
        (Some(b), As::Sleep) => {
            sc.sit_down(*b);
            settled = true;
        }
        _ => sit(me, sc),
    }
    // an hour goes by in about two seconds, and nothing takes long
    let secs = (2.5 + o.mins / 45.0).min(12.0) + if settled { 1.5 } else { 0.0 };
    me.talk.doing = Some(Doing { offer: o, t: 0.0, secs, from: sc.place, settled });
    None
}

// ---------------------------------------------------------------- on the screen
const INK: [f32; 4] = [0.93, 0.90, 0.85, 1.0];
const DIM: [f32; 4] = [0.66, 0.64, 0.59, 1.0];
fn soft(c: [f32; 4], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], c[3] * a]
}
fn colour(n: f32) -> [f32; 4] {
    let mix = |a: [f32; 4], b: [f32; 4], k: f32| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k);
    let (bad, mid, good) = (rgba(196, 84, 66, 1.0), rgba(214, 170, 92, 1.0), rgba(128, 176, 128, 1.0));
    if n < 0.4 { mix(bad, mid, n / 0.4) } else { mix(mid, good, ((n - 0.4) / 0.35).min(1.0)) }
}
pub fn draw(ui: &mut UiCtx, me: &Seat, sc: &Scene, folk: &Folk, vp: Rect) {
    let p = me.who;
    let a = 1.0 - ui.state.players[p].bag.anim;
    if a < 0.02 || today::me(p).is_none() || sc.daily.day < 0 {
        return;
    }
    let d = sc.daily;
    ui.scope_viewport(p, vp, |ui| {
        let (w, row) = (196.0, 16.0);
        let r = Rect::new(vp.x + 16.0, vp.y + vp.h * 0.54 - (MANY as f32 * row + 44.0) * 0.5, w, MANY as f32 * row + 44.0);
        ui.rect_grad(r, 8.0, rgba(16, 18, 17, 0.72 * a), rgba(11, 12, 12, 0.78 * a), 1.0, soft([0.92, 0.89, 0.84, 0.12], a), 10.0);
        let (x, mut y) = (r.x + 12.0, r.y + 9.0);
        ui.text(x, y, 12.5, true, &folk.time(), soft(INK, a));
        ui.text(x, y + 15.0, 11.5, false, &sum(d.purse(p)), soft(PLAYER_COLORS[p], a));
        y += 34.0;
        for k in 0..MANY {
            let n = if k == FOOD { sc.hunger.share() } else { d.need[k] }.clamp(0.0, 1.0);
            ui.text(x, y, 11.0, false, NAMES[k], soft(if n < LOW { colour(0.0) } else { DIM }, a));
            let b = Rect::new(x + 64.0, y + 5.0, w - 88.0, 5.0);
            ui.rect(b, 2.5, rgba(255, 255, 255, 0.10 * a));
            ui.rect(Rect::new(b.x, b.y, (b.w * n).max(3.0), b.h), 2.5, soft(colour(n), a));
            y += row;
        }
        // what they are at
        if let Some(o) = &me.talk.doing {
            let (cw, ch) = (300.0, 58.0);
            let c = Rect::new(vp.x + (vp.w - cw) * 0.5, vp.y + vp.h - ch - 60.0, cw, ch);
            // at night the eyes are shut
            if o.offer.does == As::Sleep {
                let k = (o.t / 1.5).min((o.secs - o.t) / 1.0).clamp(0.0, 1.0);
                ui.rect(vp, 0.0, [0.0, 0.0, 0.0, 0.72 * k]);
            }
            ui.rect_grad(c, 9.0, rgba(18, 20, 19, 0.92), rgba(12, 13, 13, 0.94), 1.0, [0.92, 0.89, 0.84, 0.14], 14.0);
            ui.text(c.x + 16.0, c.y + 11.0, 14.0, true, &o.offer.doing, INK);
            let by_pad = ui.state.players[p].input_mode == crate::ui_kit::InputMode::Gamepad;
            let t = if by_pad { "B stops" } else { "E stops" };
            let tw = ui.measure(11.0, false, t).0;
            ui.text(c.x + cw - 16.0 - tw, c.y + 14.0, 11.0, false, t, DIM);
            ui.rect(Rect::new(c.x + 16.0, c.y + 40.0, cw - 32.0, 5.0), 2.5, rgba(255, 255, 255, 0.10));
            ui.rect(Rect::new(c.x + 16.0, c.y + 40.0, ((cw - 32.0) * o.part()).max(4.0), 5.0), 2.5, PLAYER_COLORS[p]);
        }
    });
}
