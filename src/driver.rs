// Those who play, and what they drive: getting on and off, what their hands do with the keys, where they sit, the camera that goes along and what the
// controller does. The rules of it are in steer.rs; the vehicle itself is in the fleet, where everybody else finds it too.
use crate::cars::{Hit, Pull, Shown, Struck};
use crate::creator::stage::body::{PART_CHEST, PART_PELVIS};
use crate::creator::{settle::Settle, Scene};
use crate::downtown::Town;
use crate::drive::{Around, Block, Road, Under};
use crate::fleet::{self, boxes, Fleet};
use crate::folk::Folk;
use crate::npc::NpcManager;
use crate::ride::Ride;
use crate::seat::{Came, Press, Seat};
use crate::steer::{self, AtWheel, Hands, Rider};
use crate::joint::{Moves, Roads};
use crate::streets as ways;
use crate::traffic::day::DAY;
use crate::{towns, world};
use glam::{DVec2, Vec2, Vec3};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex, MutexGuard};
use worldsim::city::{Area, Ground};

enum On {
    Wheel(AtWheel, Vec<(u32, f32)>), // and whom it ran into just now: so many seconds more they are not in its way
    Beside(Rider),
}
impl On {
    fn by(&self) -> &Rider {
        match self { On::Wheel(w, _) => &w.by, On::Beside(r) => r }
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
    use ways::Under as U;
    let q = p.as_vec2();
    let what = match t.under(q) {
        Some(U::Asphalt) => Road::Asphalt,
        Some(U::Setts | U::Cobbles) => Road::Setts,
        Some(U::Earth) => Road::Earth,
        Some(U::Flags | U::Concrete) => Road::Slabs,
        Some(U::Gravel | U::Rails) => Road::Gravel,
        Some(_) if ponds.iter().any(|a| ways::inside(&a.edge, q)) => Road::Water,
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
        Some(Block { at: (p + n * (R - by.length() + 0.5)).as_dvec2(), way: Vec2::new(n.y, -n.x), half: Vec2::new(0.6, 0.5), low: y, high: y + 1.4, what: Struck::Wall, holds: f32::MAX, kg: f32::MAX, vel: Vec2::ZERO })
    }).collect()
}

// ---- the streets of the town there is, with everybody else who drives (joint.rs). They are worked out on a thread: it takes up to a second
struct Streets {
    of: Arc<Town>,
    now: Option<Roads>,
    comes: Option<Receiver<Roads>>,
}
static STREETS: Mutex<Option<Streets>> = Mutex::new(None);
fn streets() -> MutexGuard<'static, Option<Streets>> {
    STREETS.lock().unwrap_or_else(|e| e.into_inner())
}
fn roads<R>(f: impl FnOnce(&mut Roads, &mut Fleet) -> R) -> Option<R> {
    streets().as_mut()?.now.as_mut().map(|r| fleet::with(|l| f(r, l)))
}
fn soon(f: impl FnOnce() -> Roads + Send + 'static) -> Option<Receiver<Roads>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || tx.send(f()));
    Some(rx)
}
// A picture of all others, once the vehicles of the two have moved. eyes: their cameras, people: who is on their feet (`people`), clock: hours since the midnight
// before the first day (Folk::clock). Gives the people that were run into by what neither of the two drives
pub fn go_on(t: Option<&Arc<Town>>, eyes: &[Vec3], people: &[(u32, Vec2, f32)], clock: f64, dt: f32) -> Vec<Hit> {
    let mut l = streets();
    let Some(t) = t else {
        if l.take().is_some() { fleet::with(|f| f.empty()) }
        return vec![];
    };
    let mine = |p: Vec2| t.mine(world::to_abs2(p));
    let eyes: Vec<Vec2> = eyes.iter().map(|e| mine(Vec2::new(e.x, e.z))).collect();
    let here = people.iter().find(|p| p.0 == ME).map_or(eyes[0], |p| mine(p.1));
    if l.as_ref().is_some_and(|s| !Arc::ptr_eq(&s.of, t)) {
        // another city, or the same some years later
        fleet::with(|f| f.empty());
        *l = None;
    }
    let s = l.get_or_insert_with(|| Streets { of: t.clone(), now: None, comes: None });
    let anew = |t: &Arc<Town>| { let t = t.clone(); soon(move || Roads::new(t.city.clone(), 1, clock, here)) };
    if let Some(r) = s.comes.as_ref().and_then(|c| c.try_recv().ok()) {
        (s.now, s.comes) = (Some(r), None);
        s.now.iter_mut().for_each(|r| fleet::with(|f| r.has(f)));
    }
    let Some(r) = &mut s.now else {
        if s.comes.is_none() { s.comes = anew(t) }
        return vec![];
    };
    // the clock was put on or back: somebody slept or worked, or another day was loaded
    let behind = r.behind(clock);
    if !(-2.0..20.0).contains(&behind) {
        let mut r = s.now.take().unwrap();
        s.comes = if (0.0..DAY).contains(&behind) { soon(move || { r.skip(behind); r }) } else { anew(t) };
        return vec![];
    }
    let held: Vec<(u32, Vec2)> = on().iter().flatten().map(|o| (o.by().car, match o { On::Wheel(w, _) => { let v = w.vel(); Vec2::new(v.x, v.z) } _ => Vec2::ZERO })).collect();
    let mut held = held;
    held.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.length().total_cmp(&a.1.length())));
    held.dedup_by_key(|h| h.0);
    let people: Vec<(u32, Vec2, f32)> = people.iter().map(|p| (p.0, mine(p.1), p.2)).collect();
    let ponds: Vec<&Area> = t.city.areas.iter().filter(|a| a.ground == Ground::Water).collect();
    let ground = |p: DVec2| under(t, &ponds, p);
    let moves = Moves {
        eyes: &eyes,
        held: &held,
        people: &people,
        floor: &|p| high(t, p),
        round: &Around { ground: &ground, wet: 0.0, frost: false },
        stands: &|s, r| {
            let p = Vec2::new(s.at.x, s.at.z);
            t.stand(p, r).map(thing).chain(walls(t, s)).collect()
        },
    };
    // (whoever asks for walls asks the fleet too: it is out of the way for that long)
    let mut f = fleet::with(std::mem::take);
    let hits = r.step(&mut f, &moves, clock, dt);
    fleet::with(|l| *l = f);
    hits
}
fn thing((k, b): (u32, (Vec2, Vec2, Vec2, f32, f32))) -> Block {
    Block { at: b.0.as_dvec2(), way: b.1, half: b.2, low: b.3, high: b.4, what: Struck::Thing(k), holds: f32::MAX, kg: f32::MAX, vel: Vec2::ZERO }
}

// ---- getting on
// which seat of what, from which side, and whether it is open
fn found(t: &Town, sc: &Scene, on: &[Option<On>; 2]) -> Option<(Shown, u8, bool, bool)> {
    if !sc.on_their_feet() || !sc.act.hands.idle() || sc.act.hands.open() != [true; 2] {
        return None;
    }
    let p = t.mine(world::to_abs2(sc.place));
    let free = |car: u32, seat: u8| !on.iter().flatten().any(|o| { let r = o.by(); r.car == car && r.seat == seat });
    let l = streets();
    let roads = l.as_ref().and_then(|s| s.now.as_ref());
    fleet::with(|f| {
        // what one of the two has, or stands there with nobody in it
        let open = |id: u32| if f.get(id).is_some() { Some(true) } else { roads.and_then(|r| r.open(id)) };
        let (id, seat, left) = steer::reach(p, f.near(p, 9.0).filter(|s| matches!(s.make.sort().pull, Pull::Engine | Pull::Horses(_)) && (s.at.y - sc.act.ground()).abs() < 1.2 && open(s.id).is_some()), &free)?;
        Some((*f.find(id)?, seat, left, open(id)?))
    })
}
// what the screen says to somebody who stands beside one
pub fn hint(t: Option<&Town>, sc: &Scene) -> Option<(&'static str, String, bool)> {
    let (s, seat, _, open) = found(t?, sc, &on())?;
    let name = s.make.sort().name;
    if !open {
        return Some(("", format!("The {name} is locked"), false));
    }
    Some((if seat > 0 { "Ride along on the" } else if s.make.sort().size.y > 1.7 || s.make.drawn_by_horses() { "Get on the" } else { "Get into the" }, name.to_string(), true))
}
pub fn gets_on(t: Option<&Town>, me: &mut Seat, sc: &mut Scene) -> bool {
    let Some(t) = t else { return false };
    let mut on = on();
    if on[me.who].is_some() {
        return false;
    }
    let Some((s, seat, left, true)) = found(t, sc, &on) else { return false };
    let s = if fleet::with(|f| f.get(s.id).is_some()) { s } else { match roads(|r, f| r.takes(f, s.id)).flatten() { Some(s) => s, None => return false } };
    let o = if seat == 0 { AtWheel::new(&s, left, t.city.year as i16).map(|w| On::Wheel(w, vec![])) } else { Some(On::Beside(Rider::new(s.id, seat, left))) };
    let Some(o) = o else { return false };
    let mut ride = Ride::new(s.id as usize, near(t, s.at), s.turn, s.make.sort().size * 0.5);
    // the eyes of somebody who sits there, a little before their face
    ride.eye = Some(Vec3::from(steer::seats(s.make)[seat as usize]) + Vec3::new(0.0, 0.68, 0.17));
    (me.ride, on[me.who]) = (Some(ride), Some(o));
    true
}

// one of the two is off it: what nobody sits on any more stays where it is
fn stands(o: &On, on: &[Option<On>; 2]) {
    let car = o.by().car;
    if let On::Wheel(..) = o {
        fleet::with(|f| if let Some(s) = f.get(car).copied() { f.put(Shown { speed: 0.0, ..s }) });
    }
    if on.iter().flatten().all(|o| o.by().car != car) {
        roads(|r, f| r.leaves(f, car));
    }
}
// that player has gone home
pub fn left(who: usize) {
    let mut on = on();
    if let Some(o) = on[who].take() {
        stands(&o, &on);
    }
}

// ---- a picture. First the vehicles of both go on (step), then both are put on their seats (sit)
// people: who is about (`people`). Gives what it ran into
pub fn step(t: Option<&Town>, me: &mut Seat, sc: &mut Scene, people: &[(u32, Vec2, f32)], came: &mut Came, dt: f32) -> Vec<Hit> {
    let mut hit = vec![];
    let Some(t) = t else { return hit };
    let Some(mut o) = on()[me.who].take() else { return hit };
    let car = o.by().car;
    let Some(r) = &mut me.ride else {
        // they are somewhere else now (put there, or dead)
        stands(&o, &on());
        sc.off_the_seat();
        return hit;
    };
    let (mut off, a) = (false, r.asks);
    for p in std::mem::take(&mut r.pressed) {
        match (p, &mut o) {
            (Press::Use, _) => off = true,
            (Press::Search | Press::Emote, On::Wheel(w, _)) => w.light(),
            (Press::Swap, On::Wheel(w, _)) => w.horn = 0.5,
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
        On::Wheel(w, lately) => {
            lately.iter_mut().for_each(|l| l.1 -= dt);
            lately.retain(|l| l.1 > 0.0);
            let people: Vec<(u32, Vec2, f32)> = people.iter().filter(|p| lately.iter().all(|l| l.0 != p.0)).map(|p| (p.0, t.mine(world::to_abs2(p.1)), p.2)).collect();
            let was = fleet::with(|f| f.take(car));
            let walls = was.map_or(vec![], |s| walls(t, &s));
            let hands = if a.menu { Hands::default() } else { Hands { wheel: a.wheel, gas: a.gas, hand: a.hand } };
            let pace = w.vel().length().max(0.5);
            let at = w.shown().at;
            let ponds: Vec<&Area> = t.city.areas.iter().filter(|a| a.ground == Ground::Water && a.edge.iter().any(|e| Vec2::from(*e).distance(Vec2::new(at.x, at.z)) < 150.0)).collect();
            let ground = |p: DVec2| under(t, &ponds, p);
            let round = Around { ground: &ground, wet: 0.0, frost: false };
            // (motor cars that are free to move are not in this list: see below)
            let loose = roads(|r, _| (r.loose(), r.rolling().map(|l| l.0).collect::<Vec<_>>())).unwrap_or_default();
            let engine = w.rig().is_some();
            let mut other = on()[1 - me.who].take();
            let with = match &mut other { Some(On::Wheel(o, _)) if engine => o.rig().is_some().then_some(o.by.car), _ => None };
            let mut hits = fleet::with(|f| {
                w.step(&hands, &round, &|p, r| {
                    let things = t.stand(p, r).map(thing);
                    let others = f.near(p, r + 6.0).filter(|s| !engine || Some(s.id) != with && !loose.1.contains(&s.id)).flat_map(|s| {
                        let go = loose.0.iter().find(|l| l.0 == s.id).map(|l| l.1);
                        boxes(s).map(move |b| { let b = steer::block(&b, s); Block { vel: go.unwrap_or(b.vel), ..b } })
                    });
                    let people = people.iter().filter(|q| q.1.distance(p) < r).map(|q| Block { at: q.1.as_dvec2(), way: Vec2::X, half: Vec2::splat(0.21), low: q.2, high: q.2 + 1.7, what: Struck::Person(q.0), holds: 75.0 * pace, kg: f32::MAX, vel: Vec2::ZERO });
                    things.chain(others).chain(people).chain(walls.iter().copied()).collect()
                }, dt)
            });
            // what it ran into feels it as well, and horses see what goes by
            let kg = w.make().sort().kg;
            if let Some(On::Wheel(o, _)) = &mut other {
                let id = o.by.car;
                hits.iter().filter(|h| h.what == Struck::Vehicle(id)).for_each(|h| o.struck(h, kg));
                hits.extend(o.rig().and_then(|o| w.crash(id, o, dt)));
            }
            let theirs = other.as_ref().map(|o| o.by().car);
            on()[1 - me.who] = other;
            roads(|r, f| {
                hits.iter().filter(|h| h.what != Struck::Vehicle(theirs.unwrap_or(car))).for_each(|h| r.struck(f, h, kg));
                r.rolling().filter(|l| loose.1.contains(&l.0)).for_each(|(id, o)| hits.extend(w.crash(id, o, dt)));
                w.hears(f.near(Vec2::new(at.x, at.z), 9.0).filter(|s| s.id != car), &r.horns, dt);
            });
            fleet::with(|f| {
                f.put(w.shown());
                if me.who == 0 { f.hits.clear() }
                f.hits.extend(&hits);
            });
            if w.bolts() { came.rumble.push((me.who, 0.12, 0.30, 0.10)) }
            if off {
                let y = w.shown().at.y;
                w.off(&|p| free(p, y));
            }
            hit = hits;
            for h in hit.iter().filter(|h| h.speed > 0.8) {
                if let Struck::Person(who) = h.what { lately.push((who, 1.5)) }
                came.rumble.push((me.who, (h.speed / 9.0).min(1.0), (h.speed / 5.0).min(1.0), (0.10 + h.speed * 0.015).min(0.4)));
            }
        }
    }
    on()[me.who] = Some(o);
    hit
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
        if let Some(o) = on[me.who].take() { stands(&o, &on) }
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
    ride.vel = match &on[me.who] { Some(On::Wheel(w, _)) => w.vel(), _ => d * s.speed };
}

// ---- those on foot
pub const OTHER: u32 = u32::MAX; // the other one who plays, among the numbers of the people
pub const ME: u32 = u32::MAX - 1; // and the one whose turn it is
// who is about on their feet: their number, their place, and the ground under them. Nobody who sits, be it in a chair or beside the one who drives
pub fn people(npcs: &NpcManager, me: Option<&Scene>) -> Vec<(u32, Vec2, f32)> {
    let one = |id: u32, s: &Scene| (s.on_their_feet() && s.settle.is_none()).then(|| (id, s.place, s.act.ground()));
    npcs.npcs.iter().filter(|n| !n.hidden).filter_map(|n| one(n.id, &n.scene)).chain(npcs.guest.iter().filter_map(|g| one(OTHER, &g.scene))).chain(me.and_then(|s| one(ME, s))).collect()
}
// its nose comes at the thighs and the hips, the rest follows
pub fn thrown(s: &mut Scene, push: Vec3) {
    s.world_shove(PART_PELVIS, push * 0.6, 0.12);
    s.world_shove(PART_CHEST, push * 0.4, 0.12);
}
// By what neither of the two drives: they are knocked down. (Who is to blame, and what it does to them, waits for a driver who is somebody: docs/CARS_AND_TRAFFIC.md, J4)
pub fn knocked(hits: &[Hit], npcs: &mut NpcManager, sc: &mut Scene, came: &mut Came) {
    for h in hits.iter().filter(|h| h.speed > 1.2) {
        let Struck::Person(id) = h.what else { continue };
        let push = Vec3::new(h.way.x, 0.08, h.way.y).normalize() * (620.0 * h.speed);
        if id == ME { thrown(sc, push) } else { npcs.ran_into(id, push) }
        if id >= ME {
            came.rumble.push(((id == OTHER) as usize, 0.9, 1.0, 0.35));
        }
    }
}
// What it does to them. A walking horse pushes somebody aside, at 30 km/h a third of what anybody can take is gone, at 50 all of it; more for the old
pub fn ran_into(hits: &[Hit], npcs: &mut NpcManager, folk: &mut Folk, sc: &Scene, who: usize, came: &mut Came) {
    for h in hits.iter().filter(|h| h.speed > 1.2) {
        let Struck::Person(id) = h.what else { continue };
        npcs.ran_into(id, Vec3::new(h.way.x, 0.08, h.way.y).normalize() * (620.0 * h.speed));
        let luck = worldsim::grid::hash(id ^ (h.speed * 1000.0) as u32) % 1000;
        let old = folk.book().zip(npcs.npcs.iter().find(|n| n.id == id).and_then(|n| n.folk.as_ref())).is_some_and(|(b, f)| b.age(f.who, b.today) > 70);
        let harm = (h.speed / 14.0).powi(2) * (0.7 + 0.7 * luck as f32 / 1000.0) * if old { 1.5 } else { 1.0 };
        if let Some(dead) = folk.beaten(npcs, sc, id, harm) {
            came.dead.push((who, dead));
        }
    }
}
