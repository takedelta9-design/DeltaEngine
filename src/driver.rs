// Those who play, and what they drive: getting on and off, what their hands do with the keys, where they sit, the camera that goes along and what the
// controller does. The rules of it are in steer.rs; the vehicle itself is in the fleet, where everybody else finds it too.
use crate::cars::{Make, Pull, Shown, Struck};
use crate::creator::{settle::Settle, Scene};
use crate::downtown::Town;
use crate::drive::{Around, Block, Road, Under};
use crate::fleet::{self, boxes};
use crate::ride::Ride;
use crate::seat::{Came, Press, Seat};
use crate::steer::{self, AtWheel, Hands, Rider};
use crate::streets::{self, along, right, strip};
use crate::{cars, towns, world};
use glam::{DVec2, Vec2, Vec3};
use std::sync::Mutex;
use worldsim::city::{Area, Ground};

enum On {
    Wheel(AtWheel),
    Beside(Rider),
}
impl On {
    fn by(&self) -> &Rider {
        match self { On::Wheel(w) => &w.by, On::Beside(r) => r }
    }
}
// what the two of them are on
static ON: Mutex<[Option<On>; 2]> = Mutex::new([None, None]);
fn on() -> std::sync::MutexGuard<'static, [Option<On>; 2]> {
    ON.lock().unwrap_or_else(|e| e.into_inner())
}

// ---- the city as those who drive in it feel it
fn abroad(t: &Town, p: Vec2) -> DVec2 {
    t.org + p.as_dvec2()
}
fn near(t: &Town, p: Vec3) -> Vec3 {
    let q = world::to_local2(abroad(t, Vec2::new(p.x, p.z)));
    Vec3::new(q.x, p.y, q.y)
}
fn under(t: &Town, ponds: &[&Area], p: DVec2) -> Under {
    use crate::streets::Under as U;
    let q = p.as_vec2();
    let what = match t.under(q) {
        Some(U::Asphalt) => Road::Asphalt,
        Some(U::Setts | U::Cobbles) => Road::Setts,
        Some(U::Earth) => Road::Earth,
        Some(U::Flags | U::Concrete) => Road::Slabs,
        Some(U::Gravel | U::Rails) => Road::Gravel,
        Some(_) if ponds.iter().any(|a| streets::inside(&a.edge, q)) => Road::Water,
        Some(_) => Road::Grass,
        None => {
            let (y, water) = world::land_abs(t.org.x + p.x, t.org.y + p.y);
            return Under { y, what: if water != 0.0 && water > y + 0.1 { Road::Water } else { Road::Grass } };
        }
    };
    Under { y: high(t, q), what }
}
// how high the ground lies, also where the city has none of its own
fn high(t: &Town, p: Vec2) -> f32 {
    t.floor(p).unwrap_or_else(|| { let q = abroad(t, p); world::land_abs(q.x, q.y).0 })
}
// Houses, walls and fences outside of the city are felt with eight fingers round the vehicle, as feet feel them. Its own box must be out of the fleet
fn walls(t: &Town, s: &Shown) -> Vec<Block> {
    let (ahead, half) = (s.way(), s.make.sort().size * 0.5);
    let left = Vec2::new(ahead.y, -ahead.x);
    let at = Vec2::new(s.at.x, s.at.z);
    let fingers = [(1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (1.0, 0.0), (-1.0, 0.0), (1.0, -1.0), (0.0, -1.0), (-1.0, -1.0)];
    fingers.into_iter().filter_map(|(x, z)| {
        const R: f32 = 0.30;
        let p = at + left * (x * (half.x - R)) + ahead * (z * (half.z - R));
        let y = s.at.y;
        let by = towns::out(world::to_local2(abroad(t, p)), y, R, 1.4, 0.45);
        // (what stands in the city itself is known to the centimetre)
        if by.length() < 0.004 || t.out(p, y, R, 1.4, 0.45) != Vec2::ZERO {
            return None;
        }
        let n = -by.normalize();
        Some(Block { at: (p + n * (R - by.length() + 0.5)).as_dvec2(), way: Vec2::new(n.y, -n.x), half: Vec2::new(0.6, 0.5), low: y, high: y + 1.4, what: Struck::Wall, holds: f32::MAX, vel: Vec2::ZERO })
    }).collect()
}

// ---- the first vehicle of a family. Until its books say what it has (docs/CARS_AND_TRAFFIC.md, J8), one of the time stands at the kerb next to where the
// player begins
pub const FAMILY: u32 = u32::MAX; // its number
static ASKED: Mutex<Vec2> = Mutex::new(Vec2::INFINITY); // where a place for it was last looked for in vain
fn first(t: &Town, me: Vec2) -> Option<Shown> {
    let make = match t.city.year { ..1908 => Make::Cart, ..1926 => Make::Tourer, ..1950 => Make::Early, ..1968 => Make::Round, ..1993 => Make::Square, _ => Make::Hatch };
    let size = make.sort().size;
    let mut best: Option<(f32, Shown)> = None;
    for (s, l) in t.city.streets.iter().zip(&t.plan.laid).filter(|(s, _)| strip(s) > 0.0) {
        for v in l.bays() {
            let (p, way, _) = along(s, v);
            for side in [1.0f32, -1.0] {
                let q = p + right(way) * (side * (s.half - 0.18 - size.x * 0.5));
                let far = q.distance(me);
                if far > 3.0 && far < best.as_ref().map_or(400.0, |b| b.0) {
                    if let Some(y) = t.floor(q) {
                        best = Some((far, Shown::new(FAMILY, make, cars::paint(make, t.city.year as i16, 3), Vec3::new(q.x, y, q.y), cars::towards(way * side))));
                    }
                }
            }
        }
    }
    let mut s = best?.1;
    fleet::lie(&mut s, &|p| high(t, p));
    Some(s)
}

// ---- getting on
fn found(t: &Town, sc: &Scene, on: &[Option<On>; 2]) -> Option<(Shown, u8, bool)> {
    if !sc.on_their_feet() || !sc.act.hands.idle() || sc.act.hands.open() != [true; 2] {
        return None;
    }
    let p = t.mine(world::to_abs2(sc.place));
    let free = |car: u32, seat: u8| !on.iter().flatten().any(|o| { let r = o.by(); r.car == car && r.seat == seat });
    // (what the traffic has is not ours to take yet)
    fleet::with(|f| {
        let (id, seat, left) = steer::reach(p, f.near(p, 9.0).filter(|s| f.get(s.id).is_some() && matches!(s.make.sort().pull, Pull::Engine | Pull::Horses(_)) && (s.at.y - sc.act.ground()).abs() < 1.2), &free)?;
        Some((*f.get(id)?, seat, left))
    })
}
// what the screen says to somebody who stands beside one
pub fn hint(t: Option<&Town>, sc: &Scene) -> Option<(&'static str, String, bool)> {
    let (s, seat, _) = found(t?, sc, &on())?;
    Some((if seat > 0 { "Ride along on the" } else if s.make.sort().size.y > 1.7 || s.make.drawn_by_horses() { "Get on the" } else { "Get into the" }, s.make.sort().name.to_string(), true))
}
pub fn gets_on(t: Option<&Town>, me: &mut Seat, sc: &mut Scene) -> bool {
    let Some(t) = t else { return false };
    let mut on = on();
    if on[me.who].is_some() {
        return false;
    }
    let Some((s, seat, left)) = found(t, sc, &on) else { return false };
    let o = if seat == 0 { AtWheel::new(&s, left, t.city.year as i16).map(On::Wheel) } else { Some(On::Beside(Rider::new(s.id, seat, left))) };
    let Some(o) = o else { return false };
    let mut ride = Ride::new(s.id as usize, near(t, s.at), s.turn, s.make.sort().size * 0.5);
    // the eyes of somebody who sits there, a little before their face
    ride.eye = Some(Vec3::from(steer::seats(s.make)[seat as usize]) + Vec3::new(0.0, 0.68, 0.17));
    (me.ride, on[me.who]) = (Some(ride), Some(o));
    true
}

// what nobody drives any more stays where it is
fn stands(o: &On) {
    if let On::Wheel(w) = o {
        fleet::with(|f| if let Some(s) = f.get(w.by.car).copied() { f.put(Shown { speed: 0.0, ..s }) });
    }
}
// that player has gone home
pub fn left(who: usize) {
    if let Some(o) = on()[who].take() {
        stands(&o);
    }
}

// ---- a picture. First the vehicles of both go on (step), then both are put on their seats (sit)
pub fn step(t: Option<&Town>, me: &mut Seat, sc: &mut Scene, came: &mut Came, dt: f32) {
    let Some(t) = t else { return };
    let here = t.mine(world::to_abs2(sc.place));
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    if asked.distance(here) > 60.0 && on()[me.who].is_none() && fleet::with(|f| f.get(FAMILY).is_none()) {
        match first(t, here) {
            Some(s) => { *asked = Vec2::INFINITY; fleet::with(|f| f.put(s)) }
            None => *asked = here,
        }
    }
    drop(asked);
    let Some(mut o) = on()[me.who].take() else { return };
    let car = o.by().car;
    let Some(r) = &mut me.ride else {
        // they are somewhere else now (put there, or dead)
        stands(&o);
        return sc.off_the_seat();
    };
    let (mut off, a) = (false, r.asks);
    for p in std::mem::take(&mut r.pressed) {
        match (p, &mut o) {
            (Press::Use, _) => off = true,
            (Press::Search | Press::Emote, On::Wheel(w)) => w.light(),
            (Press::Swap, On::Wheel(w)) => w.horn = 0.5,
            _ => {}
        }
    }
    // somebody can stand there, on about the same height
    let free = |p: Vec2, y: f32| {
        let floor = high(t, p);
        (floor - y).abs() < 0.5 && towns::out(world::to_local2(abroad(t, p)), floor, 0.22, 1.7, 0.35).length() < 0.10
    };
    match &mut o {
        On::Beside(r) => {
            r.step(dt);
            if let Some(s) = fleet::with(|f| f.get(car).copied()).filter(|_| off) {
                r.off(&s, &|p| free(p, s.at.y));
            }
        }
        On::Wheel(w) => {
            let was = fleet::with(|f| f.take(car));
            let walls = was.map_or(vec![], |s| walls(t, &s));
            let hands = if a.menu { Hands::default() } else { Hands { wheel: a.wheel, gas: a.gas, hand: a.hand } };
            let at = w.shown().at;
            let ponds: Vec<&Area> = t.city.areas.iter().filter(|a| a.ground == Ground::Water && a.edge.iter().any(|e| Vec2::from(*e).distance(Vec2::new(at.x, at.z)) < 150.0)).collect();
            let ground = |p: DVec2| under(t, &ponds, p);
            let round = Around { ground: &ground, wet: 0.0, frost: false };
            let hits = fleet::with(|f| {
                let hits = w.step(&hands, &round, &|p, r| {
                    let things = t.stand(p, r).map(|(k, b)| Block { at: b.0.as_dvec2(), way: b.1, half: b.2, low: b.3, high: b.4, what: Struck::Thing(k), holds: f32::MAX, vel: Vec2::ZERO });
                    let others = f.near(p, r + 6.0).flat_map(|s| boxes(s).map(|b| steer::block(&b, s)));
                    things.chain(others).chain(walls.iter().copied()).collect()
                }, dt);
                f.put(w.shown());
                f.hits.extend(&hits);
                hits
            });
            if off {
                let y = w.shown().at.y;
                w.off(&|p| free(p, y));
            }
            for h in hits.iter().filter(|h| h.speed > 0.8) {
                came.rumble.push((me.who, (h.speed / 9.0).min(1.0), (h.speed / 5.0).min(1.0), (0.10 + h.speed * 0.015).min(0.4)));
            }
        }
    }
    on()[me.who] = Some(o);
}
pub fn sit(t: Option<&Town>, me: &mut Seat, sc: &mut Scene) {
    let Some(t) = t else { return };
    let mut on = on();
    let Some(r) = on[me.who].as_ref().map(|o| *o.by()) else { return };
    let s = fleet::with(|f| f.get(r.car).copied());
    let (Some(s), Some(ride)) = (s, &mut me.ride) else { return };
    let (seat, beside) = r.sits(&s);
    let ground = high(t, Vec2::new(beside.x, beside.z));
    let d = s.turn * Vec3::Z;
    let way = d.x.atan2(d.z);
    if r.gone() {
        on[me.who] = None;
        drop(on);
        sc.off_the_seat();
        let p = near(t, beside);
        sc.place_world_high(Vec2::new(p.x, p.z), way, ground);
        return me.behind(sc);
    }
    // They go from beside it to the seat. Their feet rest on the board before it: low in a car, high on a cart
    let own = steer::seats(s.make)[r.seat as usize][1];
    let foot = s.at.y + if own < 0.8 { 0.20 } else { own - 0.45 };
    let e = r.on * r.on * (3.0 - 2.0 * r.on);
    let floor = ground + (foot - ground) * e;
    let at = abroad(t, Vec2::new(seat.x, seat.z));
    sc.carried(Settle { at, high: seat.y - floor, way, lie: false, edge: (at, way), k: r.on }, floor, world::to_local2(abroad(t, Vec2::new(beside.x, beside.z))));
    (ride.at, ride.turn) = (near(t, s.at), s.turn);
    ride.vel = match &on[me.who] { Some(On::Wheel(w)) => w.vel(), _ => d * s.speed };
}
