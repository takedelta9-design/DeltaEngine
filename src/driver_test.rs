// Two people and what they drive: on, off through the streets, and down again. Without a picture, in numbers
use super::*;
use crate::cars::{Make, Shown};
use crate::joint::FAMILY;
use crate::{driver, fleet, streets};
use worldsim::city::City;

// the small city round the two of them. (The town is one for the whole program: each of these runs in one of its own)
fn town(t: &mut Two, year: u16) -> std::sync::Arc<downtown::Town> {
    let mut c = City::sample();
    c.year = year;
    downtown::set(c, world::to_abs2(t.t.spot));
    // (its traffic comes from a thread)
    let t0 = std::time::Instant::now();
    while fleet::with(|f| f.find(FAMILY).is_none()) {
        t.go([Wish::default(); 2], DT);
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert!(t0.elapsed().as_secs() < 60, "nobody is on the streets");
    }
    downtown::get().unwrap()
}
fn place(t: &downtown::Town, p: Vec2) -> Vec2 {
    world::to_local2(t.org + p.as_dvec2())
}
// one of them beside a seat, looking at it
fn beside(t: &mut Two, who: usize, town: &downtown::Town, s: &Shown, seat: u8, left: bool) {
    let d = steer::door(s, seat, left).unwrap();
    let (p, to) = (place(town, d), Vec2::new(s.at.x, s.at.z) - d);
    t.of_mut(who).place_world_high(p, to.x.atan2(to.y), town.floor(d).unwrap());
}
// in the middle of a street, nothing for 80 m, and the way it goes there
fn road(t: &downtown::Town) -> (Vec2, Vec2) {
    let free = |p: Vec2, w: Vec2| (0..40).all(|k| { let q = p + w * (k * 2) as f32; t.floor(q).is_some() && t.out(q, t.floor(q).unwrap(), 1.6, 1.4, 0.4) == Vec2::ZERO });
    t.city.streets.iter().filter_map(|s| { let (p, w, _) = streets::along(s, 25.0); free(p, w).then_some((p, w)) }).next().expect("no street is free")
}
fn car(id: u32) -> Shown {
    fleet::with(|f| f.find(id).copied()).expect("it is there")
}
// where their hips are, as the vehicle sees it: against the seat
fn off_seat(t: &Two, who: usize, town: &downtown::Town, s: &Shown, seat: usize) -> Vec3 {
    let h = t.at()[who];
    let q = town.mine(world::to_abs2(Vec2::new(h.x, h.z)));
    s.turn.inverse() * (Vec3::new(q.x, h.y, q.y) - s.at) - Vec3::from(steer::seats(s.make)[seat])
}

// 1890: a cart of the family stands in the street. On, down the street at a trot, whoa, and down again
#[test]
fn the_cart_before_the_door() {
    needs!(Assets);
    if !keys_test::alone("two_test::driver_test::the_cart_before_the_door") {
        return;
    }
    let mut t = Two::new(Try::new(), Vec2::new(0.0, 400.0));
    let town = town(&mut t, 1890);
    // before a house, in the middle of the city
    let door = Vec2::new(-20.0, -36.0);
    let y = town.floor(door).unwrap();
    t.of_mut(0).place_world_high(place(&town, door), 0.0, y);
    t.go([Wish::default(); 2], 0.5);
    let s = car(FAMILY);
    println!("RESULT a {} stands {:.0} m away, at {:.1}", s.make.sort().name, door.distance(Vec2::new(s.at.x, s.at.z)), s.at);
    assert_eq!(s.make, Make::Cart);
    beside(&mut t, 0, &town, &s, 0, true);
    t.go([Wish::default(); 2], 0.3);
    let (said, _, _) = driver::hint(Some(&town), t.of(0)).expect("somebody beside it is told what they can do");
    assert_eq!(said, "Get on the");
    t.press(0, Press::Use);
    assert!(t.me.ride.is_some(), "not on it");
    t.go([Wish::default(); 2], 1.2);
    let still = off_seat(&t, 0, &town, &car(FAMILY), 0);
    println!("RESULT on the seat: hips {still:.2} from it");
    assert!(still.length() < 0.30, "{still}");
    // walk, trot; they stay where they sit, and the camera stays behind
    let gas = |g: f32| [Wish { gas: g, ..Default::default() }, Wish::default()];
    for _ in 0..2 {
        t.go(gas(1.0), 0.2);
        t.go(gas(0.0), 0.3);
    }
    let (mut far, mut most, mut jump, mut was) = (0.0f32, 0.0f32, 0.0f32, t.at()[0]);
    for _ in 0..600 {
        t.go(gas(0.0), DT);
        let s = car(FAMILY);
        far = far.max((off_seat(&t, 0, &town, &s, 0) - still).length());
        most = most.max(s.speed);
        jump = jump.max(t.at()[0].distance(was) - s.speed * DT);
        was = t.at()[0];
    }
    let now = car(FAMILY);
    let gone = now.at.distance(s.at);
    let cam = t.me.see(Some(&t.t.sc), DT).pos.distance(t.at()[0]);
    println!("RESULT ten seconds on: {gone:.0} m, {most:.1} m/s at the most, hips {far:.3} m from where they sat, {jump:.3} m more in one picture than it goes, the camera {cam:.1} m away");
    assert!(gone > 15.0 && far < 0.10 && jump < 0.05 && (2.0..14.0).contains(&cam));
    // E while it goes does nothing; whoa, then E
    t.press(0, Press::Use);
    t.go(gas(0.0), 0.1);
    assert!(t.me.ride.is_some());
    t.go([Wish { hand: true, ..Default::default() }, Wish::default()], 4.0);
    t.press(0, Press::Use);
    t.go([Wish::default(); 2], 1.4);
    let s = car(FAMILY);
    let p = t.of(0);
    let away = town.mine(world::to_abs2(p.place)).distance(Vec2::new(s.at.x, s.at.z));
    let over = t.at()[0].y - p.act_ground();
    println!("RESULT down: {away:.1} m from its middle, hips {over:.2} m over the ground, it goes {:.2} m/s", s.speed);
    assert!(t.me.ride.is_none() && p.settle.is_none() && away < 3.0 && (0.7..1.3).contains(&over) && s.speed.abs() < 0.05);
    // and they can walk away from it
    let from = t.at()[0];
    t.go([ahead(), Wish::default()], 2.0);
    assert!(t.at()[0].distance(from) > 1.5, "they are stuck");
}
// 2026: one drives, the other sits beside them, first in the city and then out of it
#[test]
fn two_in_one_car() {
    needs!(Assets);
    if !keys_test::alone("two_test::driver_test::two_in_one_car") {
        return;
    }
    let mut t = Two::new(Try::new(), Vec2::new(0.0, 4.0));
    let town = town(&mut t, 2026);
    let (at, way) = road(&town);
    let at = at + way * 15.0;
    let mut s = Shown::new(7, Make::Saloon, 3, Vec3::new(at.x, 0.0, at.y), cars::towards(way));
    fleet::lie(&mut s, &|p| town.floor(p).unwrap());
    fleet::with(|f| f.put(s));
    beside(&mut t, 0, &town, &s, 0, true);
    beside(&mut t, 1, &town, &s, 1, false);
    t.go([Wish::default(); 2], 0.3);
    t.press(0, Press::Use);
    t.press(1, Press::Use);
    assert!(t.me.ride.is_some() && t.other.as_ref().unwrap().ride.is_some(), "one was left behind");
    t.go([Wish::default(); 2], 1.2);
    let still = [0, 1].map(|k| off_seat(&t, k, &town, &car(7), k));
    println!("RESULT they sit {still:.2?} from their seats");
    assert!(still.iter().all(|d| d.length() < 0.30));
    let mut far = [0.0f32; 2];
    for k in 0..300 {
        // (the one beside pulls at a wheel that is not there)
        t.go([Wish { gas: if k < 120 { 1.0 } else { 0.0 }, ..Default::default() }, Wish { gas: -1.0, wheel: 1.0, ..Default::default() }], DT);
        let s = car(7);
        for w in 0..2 {
            far[w] = far[w].max((off_seat(&t, w, &town, &s, w) - still[w]).length());
        }
    }
    let now = car(7);
    println!("RESULT five seconds on: {:.0} m, {:.0} km/h, {far:.3?} m from where they sat", now.at.distance(s.at), now.speed * 3.6);
    assert!(now.at.distance(s.at) > 25.0 && far.iter().all(|f| *f < 0.10));
    // the one who drives is suddenly somewhere else: it stays, and the other can still get out
    let spot = t.t.spot;
    t.of_mut(0).place_world(spot + Vec2::new(5.0, 5.0), 0.0);
    t.me.behind(&t.t.sc);
    t.go([Wish::default(); 2], 0.2);
    assert!(car(7).speed == 0.0 && t.of(0).settle.is_none());
    t.press(1, Press::Use);
    t.go([Wish::default(); 2], 1.4);
    assert!(t.other.as_ref().unwrap().ride.is_none() && t.of(1).settle.is_none());
}
// Somebody stands in the road: a horse that walks pushes them aside, a car at 30 km/h knocks them down and is hardly slower for it
#[test]
fn somebody_in_the_road() {
    needs!(Assets);
    if !keys_test::alone("two_test::driver_test::somebody_in_the_road") {
        return;
    }
    let mut t = Two::new(Try::new(), Vec2::new(0.0, 4.0));
    let town = town(&mut t, 2026);
    let (from, way) = road(&town);
    let mut s = Shown::new(7, Make::Saloon, 3, Vec3::new(from.x, 0.0, from.y), cars::towards(way));
    fleet::lie(&mut s, &|p| town.floor(p).unwrap());
    fleet::with(|f| f.put(s));
    beside(&mut t, 0, &town, &s, 0, true);
    let there = from + way * 30.0;
    t.of_mut(1).place_world_high(place(&town, there), 0.0, town.floor(there).unwrap());
    t.go([Wish::default(); 2], 0.3);
    t.press(0, Press::Use);
    t.go([Wish::default(); 2], 1.2);
    let (mut hit, mut down, mut most, mut after) = (None, false, 0.0f32, 0.0);
    for k in 0..600 {
        let fast = car(7).speed;
        t.go([Wish { gas: if fast < 8.3 { 0.8 } else { 0.0 }, ..Default::default() }, Wish::default()], DT);
        if let Some(h) = fleet::with(|f| f.hits.iter().find(|h| h.what == cars::Struck::Person(driver::OTHER)).copied()) {
            hit.get_or_insert((k, h.speed));
        }
        if let Some((at, _)) = hit {
            if k == at + 5 { after = car(7).speed }
            down |= !t.of(1).on_their_feet();
            most = most.max(t.at()[1].distance(Vec3::new(place(&town, there).x, t.at()[1].y, place(&town, there).y)));
            if k > at + 90 { break }
        }
    }
    let (_, fast) = hit.expect("the car went through them");
    println!("RESULT run into at {:.1} km/h, {:.1} km/h afterwards; down: {down}, thrown {most:.1} m", fast * 3.6, after * 3.6);
    assert!(down && most > 0.5 && after > fast * 0.8);
}
// What others have left at the kerb: a cart can be taken, and it is not the traffic's any more. Somebody else's car of today is mostly locked
#[test]
fn what_stands_at_the_kerb() {
    needs!(Assets);
    if !keys_test::alone("two_test::driver_test::what_stands_at_the_kerb") {
        return;
    }
    let mut t = Two::new(Try::new(), Vec2::new(0.0, 400.0));
    t.folk.clock = 33.0;
    let town = town(&mut t, 1890);
    t.go([Wish::default(); 2], 0.5);
    let l: Vec<Shown> = fleet::with(|f| f.seen().copied().collect());
    let s = *l.iter().filter(|s| s.id != FAMILY && s.speed == 0.0 && s.make.drawn_by_horses()).min_by(|a, b| a.at.length().total_cmp(&b.at.length())).expect("nothing stands anywhere");
    // from the side of the pavement
    beside(&mut t, 0, &town, &s, 0, false);
    t.go([Wish::default(); 2], 0.3);
    println!("RESULT {} vehicles are to be seen, {} of them on their way; the player says: {:?}", l.len(), l.iter().filter(|s| s.speed > 0.3).count(), driver::hint(Some(&town), t.of(0)));
    t.press(0, Press::Use);
    assert!(t.me.ride.is_some() && fleet::with(|f| f.get(s.id).is_some()), "it is not theirs");
    t.go([Wish::default(); 2], 1.2);
    assert!(off_seat(&t, 0, &town, &car(s.id), 0).length() < 0.30);
    // the others go on meanwhile
    let was: Vec<Shown> = fleet::with(|f| f.seen().copied().collect());
    t.go([Wish::default(); 2], 4.0);
    let gone = was.iter().filter(|w| w.id != s.id && fleet::with(|f| f.find(w.id).is_none_or(|n| n.at.distance(w.at) > 2.0))).count();
    println!("RESULT {gone} of them are somewhere else after four seconds");
    assert!(car(s.id).at.distance(s.at) < 0.3);
}
