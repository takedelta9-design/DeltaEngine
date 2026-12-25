// The rules of the traffic on trial: a day, a rush, an hour round a player, and what a player can do to it. On the sample, and on one real plan each of the old
// days, of about 1900 and of today, where CITIES names a folder with some.
use super::day::{stand_in, Has};
use super::near::{deep, Piece};
use super::*;
use crate::cars::{Shown, Struck};
use std::collections::HashMap;
use worldsim::lanes;

fn cities() -> Vec<(String, City)> {
    let mut o = vec![("the sample".to_string(), City::sample())];
    let Ok(dir) = std::env::var("CITIES") else {
        // (what a test that passes prints is not shown, so past it)
        use std::io::Write;
        let _ = writeln!(std::io::stderr(), "SKIPPED the real plans in the tests of the traffic: CITIES names no folder");
        return o;
    };
    let mut all: Vec<(String, City)> = std::fs::read_dir(dir).unwrap().flatten().filter_map(|e| City::read(&e.path()).ok().map(|c| (e.file_name().to_string_lossy().into(), c))).collect();
    all.sort_by(|a, b| b.1.lots.len().cmp(&a.1.lots.len()).then(a.0.cmp(&b.0)));
    for years in [0..1850, 1850..1930, 1930..3000] {
        if let Some(k) = all.iter().position(|c| years.contains(&(c.1.year as i32))) { o.push(all.remove(k)) }
    }
    o
}
fn begin(c: &City, hour: f32, seed: u32) -> Traffic {
    let (c, net) = (Arc::new(c.clone()), Arc::new(lanes::of(c)));
    let folk = Arc::new(stand_in(&c, seed));
    Traffic::new(c, net, folk, seed, 1, hour)
}
fn middle(c: &City) -> Vec2 {
    c.lots.iter().map(|l| v2(l.at)).sum::<Vec2>() / c.lots.len().max(1) as f32
}
fn hold(s: &Shown) -> (Vec2, Vec2, Vec2) {
    let size = s.make.sort().size;
    (Vec2::new(s.at.x, s.at.z), s.way(), Vec2::new(size.z, size.x) * 0.5)
}
// how deep two of them are in one another at the most, where at least one of the two moves
fn touch(l: &[Shown]) -> Option<(f32, u32, u32)> {
    let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    let at = |s: &Shown| ((s.at.x / 12.0).floor() as i32, (s.at.z / 12.0).floor() as i32);
    for (k, s) in l.iter().enumerate() { cells.entry(at(s)).or_default().push(k) }
    let mut best: Option<(f32, u32, u32)> = None;
    for (k, s) in l.iter().enumerate().filter(|s| s.1.speed != 0.0) {
        let m = at(s);
        for q in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (m.0 + i, m.1 + j))) {
            for o in cells.get(&q).into_iter().flatten().filter(|o| **o != k) {
                let d = deep(hold(s), hold(&l[*o]));
                if d > best.map_or(0.0, |b| b.0) { best = Some((d, s.id, l[*o].id)) }
            }
        }
    }
    best
}
fn has_ahead(x: &Traffic, id: u32) -> bool {
    let n = x.cars[id as usize].near.as_ref().unwrap();
    let Piece::Lane(l) = n.piece().0 else { return false };
    x.next_on(id, l, n.s(), (n.side - 0.8, n.side + 0.8)).is_some_and(|a| a.0 - n.s() < 4.0)
}
fn of(t: &Traffic, car: u32) -> u32 { t.which(car).unwrap() }
fn places(t: &Traffic) -> Vec<String> { t.cars.iter().map(|c| format!("{:?}", c.at)).collect() }

#[test]
fn a_day_goes_by() {
    for (name, c) in cities() {
        let t = std::time::Instant::now();
        let mut x = begin(&c, 0.0, 7);
        let made = t.elapsed().as_secs_f32();
        let t = std::time::Instant::now();
        x.skip(DAY);
        let took = t.elapsed().as_secs_f32();
        eprintln!("{name}: made in {made:.2} s, a day in {took:.2} s, {} vehicles, {:?}", x.cars.len(), x.count);
        assert!(took < 2.0, "{name}: {took} s for a day");
        // the same again
        let mut y = begin(&c, 0.0, 7);
        y.skip(DAY);
        assert!(places(&x) == places(&y), "{name}: the same day ends in another way");
        // the next day a look every minute
        let mut worst = (0.0f32, 0);
        for _ in 0..(DAY / 60.0) as usize {
            x.skip(60.0);
            for (k, g) in x.cars.iter().enumerate().filter_map(|c| c.1.go.as_ref().map(|g| (c.0, g))) {
                if g.waited > worst.0 { worst = (g.waited, k) }
                assert!(x.clock < g.due + 1500.0, "{name}: {k} should have been there {:.0} s ago, {:?}", x.clock - g.due, x.cars[k].at);
            }
        }
        assert!(worst.0 < 300.0, "{name}: {} has waited for {:.0} s at one crossing", worst.1, worst.0);
        let not = x.count.no_place + x.count.no_way;
        assert!(not * 50 <= x.count.begun, "{name}: {not} trips could not be made, {} were", x.count.begun);
    }
}

#[test]
fn a_rush_goes_by() {
    for (name, c) in cities().into_iter().filter(|c| c.1.lots.len() > 1500 && c.1.year > 1930) {
        let mut x = begin(&c, 0.0, 3);
        // 300 cars, vans and lorries begin in every hour from 8 to 13, from anywhere to anywhere
        let motors: Vec<u32> = (0..x.cars.len() as u32).filter(|k| x.cars[*k as usize].make.engine()).collect();
        x.events.clear();
        x.trips.clear();
        let mut n = 0u32;
        let mut one = |most: usize| { n += 1; (hash(n ^ 0x51) as usize) % most };
        for h in 8..13 {
            for k in 0..300 {
                let (by, to) = (motors[one(motors.len())], one(c.lots.len()) as u32);
                x.trips.push(Trip { leaves: (h as f64 + k as f64 / 300.0) * HOUR, who: 0, from: x.folk.owned[by as usize].lot, to, by, why: Why::Load });
                x.tell(x.today as f64 * DAY + x.trips.last().unwrap().leaves, Ev::Go(x.trips.len() as u32 - 1));
            }
        }
        let mut most = 0;
        for _ in 0..22 * 10 { x.skip(HOUR * 0.1); most = most.max(x.count.begun - x.count.ended) }
        let left = x.count.begun - x.count.ended;
        eprintln!("{name}: {most} on the road at the most, {left} at 22 h, {:?}", x.count);
        assert!(x.count.begun > 1300 && most <= 700 && left < 200, "{name}: {most} at once, {left} left of {}", x.count.begun);
    }
}

// An hour with a player who stands in the middle of the city, then ten minutes with one who goes round at 14 m/s: nobody runs into anybody, over a red light, or
// out of nothing
#[test]
fn an_hour_near_a_player() {
    for (name, c) in cities() {
        let mut x = begin(&c, 16.3, 7);
        let eye = middle(&x.city);
        let minutes = if x.cars.len() < 200 { 10 } else { std::env::var("MINUTES").map_or(60, |m| m.parse().unwrap()) };
        let (mut time, mut many, mut most, mut stood, mut still) = (0.0, 0usize, 0, 0.0f32, HashMap::<u32, f32>::new());
        let mut last: HashMap<u32, Shown> = HashMap::new();
        for k in 0..minutes * 600 + 6000 {
            let goes = k >= minutes * 600;
            let q = (k as f32 - minutes as f32 * 600.0) * TICK as f32 * 14.0 / 600.0;
            let eye = if goes { eye + Vec2::new(q.sin(), 1.0 - q.cos()) * 600.0 } else { eye };
            let t = std::time::Instant::now();
            x.step(TICK, &[eye]);
            time += t.elapsed().as_secs_f64();
            many += x.live.len();
            most = most.max(x.live.len());
            let mut all = vec![];
            x.shown(eye, 600.0, &mut all);
            if let Some((d, a, b)) = touch(&all.iter().filter(|s| hold(s).0.distance(eye) < 450.0).cloned().collect::<Vec<_>>()) {
                assert!(d < 0.05, "{name}: after {:.1} s {a} is {d:.2} m deep in {b}: {} | {}", k as f64 * TICK, x.tells(of(&x, a)), x.tells(of(&x, b)));
            }
            let now: HashMap<u32, Shown> = all.iter().map(|s| (s.id, *s)).collect();
            assert!(now.len() == all.len(), "{name}: somebody is there twice");
            for s in &all {
                let p = hold(s).0;
                if p.distance(eye) > 440.0 { continue }
                match last.get(&s.id) {
                    Some(o) => { let far = p.distance(hold(o).0); assert!(far < 0.5 + s.speed.abs().max(o.speed.abs()) * 0.12, "{name}: after {:.1} s {} jumps {far:.1} m: {}", k as f64 * TICK, s.id, x.tells(of(&x, s.id))) }
                    None if last.is_empty() => {}
                    // out of a yard, or in from out of the city
                    None => assert!(x.cars[of(&x, s.id) as usize].near.as_ref().is_some_and(|n| n.slide.is_some() || n.s() < 3.0), "{name}: {} comes out of nothing: {}", s.id, x.tells(of(&x, s.id))),
                }
            }
            for (id, s) in last.iter().filter(|l| hold(l.1).0.distance(eye) < 440.0 && !now.contains_key(l.0)) {
                assert!(matches!(x.cars[of(&x, *id) as usize].at, At::Stands(Stand::Yard(_) | Stand::Out(_))), "{name}: {id} is gone, it was at {}: {}", s.at, x.tells(of(&x, *id)));
            }
            last = now;
            if !goes {
                for id in &x.live {
                    let w = still.entry(*id).or_default();
                    *w = if x.cars[*id as usize].near.as_ref().unwrap().v < 0.1 { *w + TICK as f32 } else { 0.0 };
                    stood = stood.max(*w);
                }
            }
        }
        let steps = (minutes * 600 + 6000) as f64;
        eprintln!("{name}: {:.0} near on the average, {most} at the most, {:.0} us a step, {:.2} us a vehicle; nobody stood longer than {stood:.0} s; {:?}", many as f64 / steps, time / steps * 1e6, time * 1e6 / many.max(1) as f64, x.count);
        assert!(x.count.red == 0, "{name}: {} over a red light", x.count.red);
        assert!(stood < 420.0, "{name}: somebody stood for {stood} s");
    }
}

// A cart lies across a lane: they wait, they hoot, they go round it when nobody comes, and nobody touches it. A second one that moves is followed
#[test]
fn round_what_is_in_the_way() {
    for (name, c) in cities().into_iter().filter(|c| c.1.lots.len() > 600) {
        let mut x = begin(&c, 16.0, 7);
        let eye = middle(&x.city);
        for _ in 0..600 { x.step(TICK, &[eye]) }
        // where many drive
        let mut used = HashMap::<u32, u32>::new();
        for _ in 0..3000 { x.step(TICK, &[eye]); for id in &x.live { if let (Piece::Lane(l), _) = x.cars[*id as usize].near.as_ref().unwrap().piece() { if x.net.lanes[l as usize].long > 60.0 { *used.entry(l).or_default() += 1 } } } }
        let l = *used.iter().filter(|u| v2(x.net.lane_at(*u.0, 30.0).0).distance(eye) < 300.0).max_by_key(|u| (u.1, u.0)).unwrap().0;
        let (p, d) = x.net.lane_at(l, x.net.lanes[l as usize].long * 0.5);
        let thing = Thing { id: 900_000, at: v2(p), way: v2(d), half: Vec2::new(2.0, 0.9), go: Vec2::ZERO };
        while x.live.iter().any(|id| x.cars[*id as usize].near.as_ref().unwrap().is.at.distance(thing.at) < 16.0) { x.step(TICK, &[eye]) }
        x.news.clear();
        let (mut horns, mut past, mut behind) = (0, 0, HashMap::<u32, bool>::new());
        for _ in 0..9000 {
            x.things = vec![thing];
            x.step(TICK, &[eye]);
            for id in &x.live {
                let n = x.cars[*id as usize].near.as_ref().unwrap();
                let v = deep((n.is.at, n.is.way, Vec2::new(x.cars[*id as usize].long, x.cars[*id as usize].wide) * 0.5), (thing.at, thing.way, thing.half));
                assert!(v < 0.02, "{name}: {id} is {v:.2} m deep in it: {}", x.tells(*id));
                if n.on_lane(l).is_some() {
                    let far = (n.is.at - thing.at).dot(thing.way);
                    let was = behind.entry(*id).or_insert(far < 0.0);
                    if *was && far > 4.0 { *was = false; past += 1 }
                }
            }
            horns += x.news.iter().filter(|n| matches!(n, News::Horn { .. })).count();
            assert!(!x.news.iter().any(|n| matches!(n, News::Hit { .. })), "{name}: {:?}", x.news);
            x.news.clear();
        }
        eprintln!("{name}: {past} went round it in a quarter of an hour, {horns} horns");
        assert!(past > 0, "{name}: nobody got past it on lane {l}");
    }
}

// The player gets into a vehicle in the traffic, and hands it back; takes one from the kerb, and its owner finds out when they need it
#[test]
fn a_player_takes_one_and_gives_it_back() {
    for (name, c) in cities().into_iter().filter(|c| c.1.lots.len() > 600) {
        let mut x = begin(&c, 9.0, 7);
        let eye = middle(&x.city);
        for _ in 0..600 { x.step(TICK, &[eye]) }
        let ok = |x: &Traffic, id: &u32| { let n = x.cars[*id as usize].near.as_ref().unwrap(); n.slide.is_none() && n.v > 1.0 && n.ghost.is_none() && n.pass.is_none() && n.side.abs() < 0.3 && matches!(n.piece().0, Piece::Lane(l) if x.net.lanes[l as usize].long > 40.0 && n.s() > 15.0 && n.s() < 25.0) };
        let id = loop { x.step(TICK, &[eye]); if let Some(id) = x.live.iter().find(|id| ok(&x, id)) { break *id } };
        let car = x.folk.owned[id as usize].id;
        let mut s = x.takes(car).unwrap();
        assert!(x.one(car).is_none() && x.takes(car).is_none() && !x.live.contains(&id));
        // he stands for ten seconds where he has got in
        let size = s.make.sort().size;
        for _ in 0..100 {
            x.things = vec![Thing { id: car, at: Vec2::new(s.at.x, s.at.z), way: s.way(), half: Vec2::new(size.z, size.x) * 0.5, go: Vec2::ZERO }];
            x.step(TICK, &[eye]);
        }
        x.things.clear();
        s.speed = 0.0;
        assert!(x.gives(car, &s), "{name}: {id} was not taken back");
        let now = x.one(car).unwrap();
        assert!(now.at.distance(s.at) < 0.01 && now.way().dot(s.way()) > 0.999, "{name}: it is somewhere else now");
        assert!(!x.gives(car, &s));
        for _ in 0..6000 { x.step(TICK, &[eye]); if x.cars[id as usize].go.is_none() { break } }
        assert!(x.cars[id as usize].near.as_ref().is_none_or(|n| n.is.at.distance(Vec2::new(s.at.x, s.at.z)) > 30.0), "{name}: it does not drive on: {}", x.tells(id));
        // across the street it is in the way, and nobody's to drive
        let id = loop { x.step(TICK, &[eye]); if let Some(id) = x.live.iter().find(|id| ok(&x, id)) { break *id } };
        let car = x.folk.owned[id as usize].id;
        let mut s = x.takes(car).unwrap();
        s.turn = crate::cars::towards(s.way().perp());
        assert!(!x.gives(car, &s) && x.one(car).is_none());
        // one that stands at the kerb and that somebody will want today
        x.news.clear();
        let now = x.clock - x.today as f64 * DAY;
        let t = x.trips.iter().filter(|t| t.by != NONE && t.leaves > now + 60.0).find(|t| matches!(x.cars[t.by as usize].at, At::Stands(Stand::Bay(_))) && x.cars[t.by as usize].go.is_none()).copied().unwrap();
        let o = x.folk.owned[t.by as usize];
        let mut s = x.takes(o.id).unwrap();
        // back in its place, a little crooked: so it stands
        s.at.x += 0.3;
        assert!(x.gives(o.id, &s), "{name}: not in its place again");
        assert!(x.one(o.id).unwrap().at.distance(s.at) < 0.01);
        x.takes(o.id).unwrap();
        let At::Gone = x.cars[t.by as usize].at else { panic!() };
        x.skip(t.leaves - now + 5.0);
        let missing: Vec<_> = x.news.iter().filter(|n| matches!(n, News::Missing { car, .. } if *car == o.id)).collect();
        assert_eq!(missing, [&News::Missing { car: o.id, who: o.who }], "{name}");
        assert!(o.who != Has::Nobody);
    }
}

// Somebody steps onto the road: whoever can still stop does. Somebody who jumps right before a car is hit, once, and it is said who
#[test]
fn people_on_the_road() {
    for (name, c) in cities().into_iter().filter(|c| c.1.lots.len() > 600) {
        let mut x = begin(&c, 16.0, 7);
        let eye = middle(&x.city);
        for _ in 0..600 { x.step(TICK, &[eye]) }
        let fast = |x: &Traffic, id: &u32| { let n = x.cars[*id as usize].near.as_ref().unwrap(); n.slide.is_none() && n.v > 1.3 && matches!(n.piece().0, Piece::Lane(l) if x.net.lanes[l as usize].long - n.s() > 40.0) && !has_ahead(x, *id) };
        let id = loop { x.step(TICK, &[eye]); if let Some(id) = x.live.iter().find(|id| fast(&x, id)) { break *id } };
        let n = x.cars[id as usize].near.as_ref().unwrap();
        let c = &x.cars[id as usize];
        let at = n.is.at + n.is.way * (c.long * 0.5 + 4.0 + n.v + n.v * n.v / (2.0 * c.brake));
        x.news.clear();
        for _ in 0..150 { x.bodies = vec![Body { id: 5, at, go: Vec2::ZERO }]; x.step(TICK, &[eye]) }
        assert!(!x.news.iter().any(|n| matches!(n, News::Hit { .. })), "{name}: {:?}", x.news);
        let v = x.cars[id as usize].near.as_ref().map(|n| n.v);
        assert!(v.is_none_or(|v| v < 0.1) || x.cars[id as usize].near.as_ref().unwrap().is.at.distance(at) > 8.0, "{name}: {}", x.tells(id));
        x.bodies.clear();
        let id = loop { x.step(TICK, &[eye]); if let Some(id) = x.live.iter().find(|id| fast(&x, id)) { break *id } };
        let n = x.cars[id as usize].near.as_ref().unwrap();
        let at = n.is.at + n.is.way * (x.cars[id as usize].long * 0.5 + 0.05);
        x.news.clear();
        for _ in 0..15 { x.bodies = vec![Body { id: 6, at, go: Vec2::ZERO }]; x.step(TICK, &[eye]) }
        let hits: Vec<_> = x.news.iter().filter_map(|n| match n { News::Hit { hit, by } => Some((hit.vehicle, hit.what, *by)), _ => None }).collect();
        assert_eq!(hits, [(x.folk.owned[id as usize].id, Struck::Person(6), x.folk.owned[id as usize].who)], "{name}");
    }
}

// Two players far from each other: each sees the traffic drive, and so does one who comes back to the other's place
#[test]
fn two_players() {
    for (name, c) in cities().into_iter().filter(|c| c.1.lots.len() > 600) {
        let mut x = begin(&c, 16.5, 7);
        let m = middle(&x.city);
        let far = x.city.lots.iter().map(|l| v2(l.at)).max_by(|a, b| a.distance(m).total_cmp(&b.distance(m))).unwrap();
        let far = m + (far - m).clamp_length_max(1100.0);
        for k in 0..3000 {
            x.step(TICK, &[m, far]);
            if k % 50 == 0 {
                let mut all = vec![];
                x.shown(m, 400.0, &mut all);
                x.shown(far, 400.0, &mut all);
                all.sort_by_key(|s| s.id);
                all.dedup_by_key(|s| s.id);
                if let Some((d, a, b)) = touch(&all) { assert!(d < 0.05, "{name}: {a} is {d:.2} m deep in {b}") }
            }
        }
        let by = |p: Vec2| x.live.iter().filter(|id| x.cars[**id as usize].near.as_ref().unwrap().is.at.distance(p) < 450.0).count();
        eprintln!("{name}: {} near the one, {} near the other", by(m), by(far));
        assert!(by(m) > 0);
    }
}

// Every vehicle has a number of its own that follows from whose it is, so with some owners fewer nobody else's changes, and a year later it is mostly the same vehicle
#[test]
fn numbers_stay() {
    for (name, c) in cities() {
        let (a, b) = (stand_in(&c, 7), { let mut d = c.clone(); d.units.truncate(d.units.len() * 9 / 10); stand_in(&d, 7) });
        let all: HashMap<u32, Make> = a.owned.iter().map(|o| (o.id, o.make)).collect();
        assert!(all.len() == a.owned.len(), "{name}: two with one number");
        assert!(b.owned.iter().all(|o| all.get(&o.id) == Some(&o.make)), "{name}: somebody else's vehicle has changed");
        let mut d = c.clone();
        d.year += 1;
        let l = stand_in(&d, 7).owned;
        let same = l.iter().filter(|o| all.get(&o.id) == Some(&o.make)).count();
        eprintln!("{name}: {same} of {} are the same a year later", l.len());
        assert!(same * 10 >= l.len() * 7);
    }
}

// Into the yards it goes beside the houses, and not through one
#[test]
fn yards_are_beside_the_houses() {
    for (name, c) in cities() {
        let all = super::day::drives(&c);
        let houses: Vec<_> = c.lots.iter().map(|l| (v2(l.at), Vec2::new(l.way.cos(), l.way.sin()), v2(l.half))).collect();
        for (k, l) in c.lots.iter().enumerate() {
            let Some(d) = all[k] else { continue };
            let (a, n) = (houses[k].1, right(houses[k].1));
            let (lo, hi) = (-l.half.1 - d.deep, l.yard.1);
            let way = (v2(l.at) + a * d.x + n * ((lo + hi) * 0.5), a, Vec2::new(d.free - 0.05, (hi - lo) * 0.5 - 0.05));
            for (o, h) in houses.iter().enumerate().filter(|h| h.1.0.distance(way.0) < h.1.2.length() + way.2.length()) { assert!(deep(way, *h) <= 0.0, "{name}: the way beside building {k} goes {:.1} m deep into {o}", deep(way, *h)) }
        }
        eprintln!("{name}: {} of {} have a way in", all.iter().flatten().count(), all.len());
    }
}
