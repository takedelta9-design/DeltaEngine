// Two people in one world, without a picture: each walks, takes things, opens doors, sits and talks for themselves
use super::*;
use crate::creator::act::hands;
use crate::creator::goods::{self, Place};
use crate::creator::stage::Item;
use crate::creator::Scene;
use crate::keys_test::Try;
use glam::Vec2;
use npc::NpcManager;
use seat::{Press, Seat, Table, Wish};

const DT: f32 = 1.0 / 60.0;

struct Two {
    t: Try,
    me: Seat,
    other: Option<Box<Seat>>,
    npcs: NpcManager,
    folk: folk::Folk,
}
impl Two {
    // the second stands `off` from the first
    fn new(mut t: Try, off: Vec2) -> Two {
        t.sc.act.hands.mine = true;
        let mut s = Scene::second(&t.sc.stock(), 11, None);
        let cg = t._st.make_char_gpu(&s.d);
        s.seated(&t._st, &cg);
        let at = t.sc.place + off;
        s.place_world(at, 0.0);
        let mut me = Seat::new(0, above::Above::new(false));
        let mut two = Seat::new(1, above::Above::new(false));
        me.behind(&t.sc);
        two.behind(&s);
        let (mut npcs, folk) = (NpcManager::default(), folk::Folk::default());
        npcs.join(&mut t.sc, s, cg);
        Two { t, me, other: Some(Box::new(two)), npcs, folk }
    }
    fn table(&mut self) -> Table<'_> {
        Table { me: &mut self.me, other: &mut self.other, sc: &mut self.t.sc, st: &self.t._st, npcs: &mut self.npcs, folk: &mut self.folk }
    }
    fn go(&mut self, w: [Wish; 2], secs: f32) {
        for _ in 0..(secs / DT).round() as usize {
            self.table().step(w, false, DT);
        }
    }
    fn at(&self) -> [Vec3; 2] {
        [self.t.sc.world_hips(), self.npcs.guest.as_ref().unwrap().scene.world_hips()]
    }
    // the first or the second presses something
    fn press(&mut self, who: usize, p: Press) {
        let mut t = self.table();
        if who == 0 {
            t.press("", p, 0.0);
        } else {
            t.second(|t| t.press("", p, 0.0));
        }
    }
    fn of(&self, who: usize) -> &Scene {
        if who == 0 { &self.t.sc } else { &self.npcs.guest.as_ref().unwrap().scene }
    }
    fn of_mut(&mut self, who: usize) -> &mut Scene {
        if who == 0 { &mut self.t.sc } else { &mut self.npcs.guest.as_mut().unwrap().scene }
    }
}
fn ahead() -> Wish {
    Wish { ahead: 1.0, ..Default::default() }
}
fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

// beside one another and three kilometres apart: one walks and the other stands, then the other way round, and both have ground under their feet
#[test]
fn two_walk_for_themselves() {
    needs!(Assets);
    for off in [Vec2::new(2.0, 0.0), Vec2::new(2200.0, 2100.0)] {
        let mut t = Two::new(Try::new(), off);
        t.t.sc.place_world(t.t.spot, 0.0);
        let to = t.t.spot + off;
        t.of_mut(1).place_world(to, 0.0);
        t.go([Wish::default(); 2], 0.5);
        let mut was = t.at();
        for who in [0, 1] {
            let mut w = [Wish::default(); 2];
            w[who] = ahead();
            t.go(w, 3.0);
            let now = t.at();
            let gone = [0, 1].map(|k| flat(now[k]).distance(flat(was[k])));
            let over = [0, 1].map(|k| { let p = t.of(k); now[k].y - p.act_ground() });
            println!("RESULT {off:.0?}: player {who} walks, they went {gone:.2?} m, hips {over:.2?} m over their ground");
            assert!(gone[who] > 4.0 && gone[1 - who] < 0.25, "{gone:?}");
            assert!(over.iter().all(|h| (0.7..1.3).contains(h)), "{over:?}");
            assert!((0..2).all(|k| t.of(k).on_their_feet()));
            t.go([Wish::default(); 2], 1.0);
            was = t.at();
        }
        // one jumps, the other does not feel it
        t.press(1, Press::Jump);
        let mut high = [0.0f32; 2];
        for _ in 0..60 {
            t.go([Wish::default(); 2], DT);
            (0..2).for_each(|k| high[k] = high[k].max(t.at()[k].y - was[k].y));
        }
        println!("RESULT the second jumps: {high:.2?} m up");
        assert!(high[1] > 0.12 && high[0] < 0.05, "{high:?}");
        // their cameras are behind each of them
        let cams = [t.me.pos, t.other.as_ref().unwrap().pos];
        let now = t.at();
        let mut table = t.table();
        let a = table.me.see(Some(&*table.sc), DT);
        let b = table.second(|t| t.me.see(Some(&*t.sc), DT)).unwrap();
        println!("RESULT cameras {:.1} and {:.1} m from them (before: {:.1?})", a.pos.distance(now[0]), b.pos.distance(now[1]), cams);
        assert!(a.pos.distance(now[0]) < 5.0 && b.pos.distance(now[1]) < 5.0);
    }
}
// Neither runs through the other
#[test]
fn two_do_not_walk_through_one_another() {
    needs!(Assets);
    let mut t = Two::new(Try::new(), Vec2::new(0.0, 3.0));
    t.t.sc.place_world(t.t.spot, 0.0);
    let to = t.t.spot + Vec2::new(0.0, 3.0);
    t.of_mut(1).place_world(to, 0.0);
    t.go([Wish::default(); 2], 0.5);
    let mut least = f32::MAX;
    for _ in 0..240 {
        t.go([ahead(), Wish::default()], DT);
        least = least.min(flat(t.at()[0]).distance(flat(t.at()[1])));
    }
    println!("RESULT the nearest they came: {least:.2} m");
    assert!(least > 0.25, "{least}");
}
// The things of the world are there once. What one holds the other sees and cannot take; put down, it is there for both
#[test]
fn two_and_one_torch() {
    needs!(Assets);
    let mut t = Two::new(Try::new(), Vec2::new(1.2, 0.0));
    t.t.sc.place_world(t.t.spot, 0.0);
    let to = t.t.spot + Vec2::new(1.2, 0.0);
    t.of_mut(1).place_world(to, 0.0);
    t.t.sc.stage.afresh();
    let (kind, shape, tint) = goods::ware("Torch").unwrap();
    let p = t.t.spot + Vec2::new(0.6, 0.5);
    t.t.sc.stage.items.push(Item::new(kind, shape, Vec3::new(p.x, world::terrain_h(p.x, p.y) + shape.half() + 0.02, p.y), tint));
    t.go([Wish::default(); 2], 1.0);
    let torch = |t: &Two| (t.t.sc.stage.items[0].place, t.npcs.guest.as_ref().unwrap().scene.act.hands.item(0).or(t.npcs.guest.as_ref().unwrap().scene.act.hands.item(1)), t.t.sc.act.hands.item(0).or(t.t.sc.act.hands.item(1)));
    t.press(1, Press::Use);
    t.go([Wish::default(); 2], 3.0);
    println!("RESULT the second takes it: {:?}", torch(&t));
    assert_eq!(torch(&t), (Place::Theirs, Some(0), None));
    t.press(0, Press::Use);
    t.go([Wish::default(); 2], 2.0);
    assert_eq!(torch(&t), (Place::Theirs, Some(0), None), "the first cannot have it");
    // saved, they keep it apart from the world
    let mut table = t.table();
    let theirs = table.second(|t| saves::Save::theirs([0.0; 3], 25.0, t.sc)).unwrap();
    println!("RESULT kept: {:?}", theirs.things);
    assert!(theirs.things.len() == 1 && theirs.things[0].name == "Torch" && theirs.person.lines().count() > 3);
    // put down, it is anybody's
    t.press(1, Press::Down);
    t.go([Wish::default(); 2], 3.0);
    println!("RESULT put down: {:?}", torch(&t));
    assert_eq!(torch(&t), (Place::Loose, None, None));
    // they leave: nothing is gone but what they had with them
    t.press(1, Press::Use);
    t.go([Wish::default(); 2], 3.0);
    let had = torch(&t).1.is_some();
    t.table().second(|t| t.sc.stage.gone_with_them());
    t.npcs.part(&mut t.t.sc);
    t.other = None;
    println!("RESULT they leave with it: {had}, {:?}", t.t.sc.stage.items[0].place);
    assert!(!had || t.t.sc.stage.items[0].place == Place::Gone);
    t.go([ahead(), Wish::default()], 1.0);
    assert!(t.t.sc.on_their_feet());
    let _ = hands::hint(&t.t.sc);
}
// In a town: one opens a house door, the other sits down in another house, gets up again, and talks to somebody
#[test]
fn two_live_in_a_town() {
    needs!(Assets);
    if !keys_test::alone("two_test::two_live_in_a_town") {
        return;
    }
    // (without library/things the houses are empty: then of boards what one sits on and at)
    if !std::path::Path::new("library/things/things.txt").exists() {
        let of = |name: &str, size: &str, slots: &str| format!("{name}|{name}|furniture|{size}|5|0|0|1|0||0|||{slots}|0 0 0 0|0 0 0 0\n");
        let table = [("chair", "0.45 0.9 0.48", "0 0.46 0"), ("armchair", "0.85 0.95 0.8", "0 0.44 0"), ("table", "1.3 0.76 0.8", "")].map(|t| of(t.0, t.1, t.2)).concat();
        things::stand_in(things::StandIn { table, files: ["mesh.bin", "alb.bc7", "nrm.bc5", "sur.bc5"].map(|f| (f, vec![])) });
    }
    let t = Try::new();
    towns::load(&|_| ());
    let (Some(b), Some(w)) = (towns::people(), towns::get()) else { return println!("SKIPPED: no people") };
    let big = |k: usize| { let mut l: Vec<usize> = (0..b.places.len()).filter(|p| b.places[*p].to > b.today).collect(); l.sort_by_key(|p| std::cmp::Reverse(b.places[*p].pop)); l[k] };
    // a house with a free seat near the middle of the largest place, and one about three kilometres from it (or as near to that as there is)
    let mid = { let p = b.places[big(0)].at; glam::DVec2::new(p.0 as f64, p.1 as f64) };
    let sits = |k: u32| folk::spots(k).and_then(|l| l.iter().find(|s| s.storey == 0 && s.sort == folk::Sort::Seat && s.seat.is_some()).map(|s| (s.stand, s.seat.unwrap().0)));
    // (what is in a house has to be worked out first: the likeliest are asked first)
    let first = |far: &dyn Fn(&towns::Solid) -> f32| {
        // (with a door of its own to the street: no flat and no shop of the city)
        let mut l: Vec<_> = w.solids.iter().filter(|s| s.inner.is_some() && s.shop == towns::NO_SHOP && w.flat(s.k).is_none()).map(|s| (far(s), s)).collect();
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        l.into_iter().map(|s| s.1).find(|s| sits(s.k).is_some()).expect("a house with a seat")
    };
    let one = first(&|s| towns::off(s.at, mid).length());
    let two = first(&|s| (towns::off(s.at, one.at).length() - 3000.0).abs());
    println!("RESULT the two houses are {:.0} m apart", towns::off(one.at, two.at).length());
    world::set_org(world::org_near(one.at + (towns::off(one.at, two.at) * 0.5).as_dvec2()));
    let mut t = Two::new(t, Vec2::new(2.0, 0.0));
    t.folk.on = false; // (nobody in the way at first)
    // the first before the door of the one house, outside; the second before a seat in the other
    let (inn, out) = paths::door(inside::make(one.k).unwrap()).unwrap();
    let f = one.turn(inn - out);
    let way = f.x.atan2(f.y);
    t.t.sc.place_world(world::to_local2(one.at + one.turn(out).as_dvec2()), way);
    let (stand, on) = sits(two.k).unwrap();
    let f = two.turn(on - stand);
    let at = world::to_local2(two.at + two.turn(stand).as_dvec2());
    t.of_mut(1).place_world_high(at, f.x.atan2(f.y), two.floor());
    t.me.yaw = way.cos().atan2(way.sin());
    t.go([Wish::default(); 2], 1.0);
    let door = inside::door_at(t.of(0).place, t.of(0).act_ground()).expect("a door is there");
    let shut = inside::leaf(door).angle;
    // (nobody presses anything for a door: walking up to it is enough)
    t.press(1, Press::Use);
    let mut wide = 0.0f32;
    for _ in 0..240 {
        // (through the door, not on into what stands behind it)
        t.go([if wide < 1.0 { ahead() } else { Wish::default() }, Wish::default()], DT);
        wide = wide.max((inside::leaf(door).angle - shut).abs());
    }
    let hips = |t: &Two, k: usize| t.at()[k].y - t.of(k).act_ground();
    println!("RESULT the door went {wide:.2} rad; the second sits: {}, hips {:.2} m; the first: {}, {:.2} m", t.of(1).settle.is_some(), hips(&t, 1), t.of(0).settle.is_some(), hips(&t, 0));
    assert!(wide > 0.6 && t.of(1).settle.is_some_and(|s| s.k >= 1.0) && t.of(0).settle.is_none());
    assert!(hips(&t, 1) < 0.75 && hips(&t, 0) > 0.75);
    // nobody else gets that seat, and it is free again when they are up
    let seat = t.other.as_ref().unwrap().seat.unwrap().0;
    assert!(t.folk.is_taken(seat));
    t.go([ahead(), Wish::default()], 1.5);
    assert!(t.of(1).settle.is_some(), "the first one's steps get nobody up");
    t.go([Wish::default(), ahead()], 0.2);
    t.go([Wish::default(); 2], 2.5);
    println!("RESULT up again: {}, hips {:.2} m, the seat is free: {}", t.of(1).settle.is_none(), hips(&t, 1), !t.folk.is_taken(seat));
    assert!(t.of(1).settle.is_none() && hips(&t, 1) > 0.75 && !t.folk.is_taken(seat));
    // people come. The second one steps before somebody and talks, the first has nothing to do with it
    (t.folk.on, t.folk.clock) = (true, 12.4);
    for k in 0..60 * 30 {
        t.go([Wish::default(); 2], DT);
        if k % 2 == 0 {
            std::thread::sleep(std::time::Duration::from_millis(3)); // (they are worked out on a thread)
        }
        if k > 600 && t.npcs.npcs.iter().any(|n| free(n)) {
            break;
        }
    }
    let Some(n) = t.npcs.npcs.iter().find(|n| free(n)) else { panic!("nobody about, {} people", t.npcs.npcs.len()) };
    let (way, high) = (n.scene.world_facing(), n.scene.floor);
    let to = n.scene.place + Vec2::new(way.sin(), way.cos()) * 1.5;
    t.of_mut(1).place_crowd_on(to, way + std::f32::consts::PI, high);
    t.go([Wish::default(); 2], 2.0 * DT);
    t.press(1, Press::Use);
    t.go([Wish::default(); 2], 2.0);
    let talks = [t.me.talk.open(), t.other.as_ref().unwrap().talk.open()];
    println!("RESULT {} people about, who talks: {talks:?}, known {:?}", t.npcs.npcs.len(), t.folk.known);
    assert_eq!(talks, [false, true]);
}
fn free(n: &npc::Npc) -> bool {
    n.folk.as_ref().is_some_and(|f| f.state != folk::State::Ask && f.house.is_none()) && n.scene.settle.is_none() && !n.hidden && !n.is_ragdoll_busy()
}
// A day at home: somebody of the books gets up, and there is something there for everything they need. They sleep, eat and go to work, and the money is
// right. (Takes all of today.rs, so it runs alone: FAMILY=1)
#[test]
fn daily_at_home() {
    needs!(Assets);
    if !std::path::Path::new(&landmap::dir()).join("living.bin").is_file() || std::env::var("FAMILY").is_err() || !keys_test::alone("two_test::daily_at_home") {
        return println!("SKIPPED: needs FAMILY=1 and living.bin");
    }
    let t = Try::new();
    today::begin(8.2, &[], &[]);
    today::starts(1);
    towns::load(&|_| ());
    let (b, w, me) = (towns::people().unwrap(), towns::get().unwrap(), today::me(0).unwrap());
    // what homes have
    let ids = |k: u32| -> Vec<&str> { inside::make(k).map_or(vec![], |m| m.plan.puts.iter().map(|p| things::all()[p.what as usize].id.as_str()).chain(m.plan.hearths.iter().map(|_| "stove")).collect()) };
    let l: Vec<Vec<&str>> = folk::numbers().0.values().take(400).map(|k| ids(*k)).collect();
    for what in [&["bed_single", "bed_double"][..], &["stove"], &["fridge", "cupboard", "kitchen_counter"], &["toilet"], &["washstand", "bath_tub", "sink"], &["sofa", "armchair", "bookcase", "table", "desk"], &["sofa", "armchair", "chair", "stool", "bench"]] {
        println!("RESULT {what:?}: {:.1} % of homes", 100.0 * l.iter().filter(|h| h.iter().any(|i| what.contains(i))).count() as f32 / l.len() as f32);
    }
    let home = folk::numbers().0[&b.home(me)];
    let (at, way, high) = family::wakes(me).unwrap();
    println!("RESULT {} at home, {high:.1} high: {:?}", b.called(me), ids(home));
    world::set_org(world::org_near(at));
    let mut t = Two::new(t, Vec2::new(2.0, 0.0));
    t.folk.on = false;
    let h = &w.solids[home as usize];
    let place = |t: &mut Two, s: &folk::Spot, h: &towns::Solid| {
        let (q, f) = (h.at + h.turn(s.stand).as_dvec2(), h.turn(s.face));
        t.t.sc.place_world_high(world::to_local2(q), f.x.atan2(f.y), h.floor() + s.storey as f32 * h.inner.unwrap().high);
        t.go([Wish::default(); 2], 0.6);
    };
    t.t.sc.place_world_high(world::to_local2(at), way, high);
    t.go([Wish::default(); 2], 0.6);
    let mut can = std::collections::BTreeMap::new();
    for s in folk::spots(home).unwrap().iter() {
        place(&mut t, s, h);
        if let Some(x) = daily::spot(0, &t.t.sc, &t.folk) {
            can.entry(x.name.clone()).or_insert((*s, x));
        }
    }
    for (n, (_, x)) in &can {
        println!("RESULT {n} ({}): {}", x.under, x.offers.iter().map(|o| o.line.as_str()).collect::<Vec<_>>().join(" | "));
    }
    let mut does = |t: &mut Two, s: &folk::Spot, h: &towns::Solid, what: &str| {
        place(t, s, h);
        t.press(0, Press::Use);
        let k = t.me.talk.thing.as_ref().unwrap_or_else(|| panic!("no list for {what}")).offers.iter().position(|o| o.line.starts_with(what)).unwrap_or_else(|| panic!("no {what}"));
        (0..k).for_each(|_| t.me.talk.step(1));
        t.me.talk.choose();
        let (was, clock) = (t.t.sc.daily, t.folk.clock);
        t.go([Wish::default(); 2], 0.1);
        let mut n = 0;
        while t.me.talk.doing.is_some() && n < 200 {
            t.go([Wish::default(); 2], 0.1);
            n += 1;
            if what.starts_with("Ask") {
                std::thread::sleep(std::time::Duration::from_millis(200)); // (the books think about it)
            }
        }
        let now = t.t.sc.daily;
        println!("RESULT {what}: {:.1} s, {:.2} h, needs {:.2?} -> {:.2?}, food {:.1} -> {:.1}, {:.1} -> {:.1} crowns, purse {:.1}", n as f32 * 0.1, t.folk.clock - clock, was.need, now.need, was.pantry, now.pantry, was.money, now.money, now.purse(0));
        now
    };
    t.t.sc.daily.need = [0.3; daily::MANY];
    t.t.sc.hunger.kcal = 600.0;
    let bed = can.values().find(|x| x.1.offers.iter().any(|o| o.does == daily::As::Sleep)).expect("a bed").0;
    let d = does(&mut t, &bed, h, "Sleep until you are rested");
    assert!(d.need[1] > 0.9, "rested");
    t.go([Wish::default(); 2], 4.5);
    assert!(t.t.sc.on_their_feet() && t.t.sc.settle.is_none(), "they are up again");
    if let Some(x) = can.values().find(|x| x.1.offers.iter().any(|o| o.line.starts_with("Cook a meal"))) {
        let kcal = t.t.sc.hunger.kcal;
        let d = does(&mut t, &x.0, h, "Cook a meal");
        assert!(d.pantry < 4.5 && t.t.sc.hunger.kcal > kcal + 1000.0);
    }
    // a shop, and work: somewhere in the city
    let near = |trade: usize| b.businesses(b.house(b.home(me)).place).iter().copied().filter(|f| b.trade(*f) == trade).filter_map(|f| folk::numbers().1.get(&f).map(|k| (f, *k))).collect::<Vec<_>>();
    use worldsim::people::trades::{INN, SHOP};
    t.folk.clock = 24.0 + 10.0; // Tuesday
    for (trade, what) in [(SHOP, "Buy food for four"), (INN, "Eat a hot meal"), (SHOP, "Ask for work")] {
        let l = if trade == INN {
            let mut l: Vec<_> = w.solids.iter().filter(|s| s.shop != u32::MAX && towns::off(s.at, at).length() < 900.0 && inside::make(s.k).is_some_and(|m| m.plan.wares == Some(facades::Wares::Table))).map(|s| (0, s.k)).collect();
            println!("RESULT {} places to eat within 900 m", l.len());
            l.truncate(12);
            l
        } else { near(trade) };
        let all = l.len().min(12);
        let mut found = 0;
        let mut one = None;
        for (_, k) in l.iter().take(12) {
            let h = &w.solids[*k as usize];
            world::set_org(world::org_near(h.at));
            let s = folk::spots(*k).and_then(|l| l.iter().filter(|s| s.storey == 0).find(|s| { place(&mut t, s, h); daily::spot(0, &t.t.sc, &t.folk).is_some_and(|x| x.offers.iter().any(|o| o.line.starts_with(what))) }).copied());
            found += s.is_some() as usize;
            one = one.or(s.map(|s| (s, h)));
        }
        if found == 0 {
            for (f, k) in l.iter().take(5) {
                let m = inside::make(*k).unwrap();
                println!("RESULT   {}: {:?}", b.firm(*f), m.plan.puts.iter().filter(|p| p.storey == 0).map(|p| (things::all()[p.what as usize].id.as_str(), m.plan.rooms.get(p.room as usize).map(|r| r.what as u8))).collect::<Vec<_>>());
            }
        }
        println!("RESULT {what}: in {found} of {all}");
        let (s, h) = one.expect("somewhere");
        world::set_org(world::org_near(h.at));
        does(&mut t, &s, h, what);
        if trade != SHOP || !what.starts_with("Ask") {
            continue;
        }
        // the next day they work there, and at midnight the books have it
        let known = |day: i32| (0..600).any(|_| { today::tick(day); std::thread::sleep(std::time::Duration::from_millis(100)); today::known(day) });
        t.folk.clock = 48.0 + 8.0;
        t.go([Wish::default(); 2], 0.2);
        assert!(known(2));
        let m = today::mine(0).unwrap();
        println!("RESULT works at {} for {:.1} crowns a day; purse {:.1}, refused {:?}", b.firm(m.job), m.pay * 6000.0, t.t.sc.daily.purse(0), today::refused(0));
        let d = does(&mut t, &s, h, "Work for 8 h");
        assert!(d.worked > 7.9 && d.money > 5.0);
        let before = t.t.sc.daily.purse(0);
        t.folk.clock = 72.0 + 8.0;
        t.go([Wish::default(); 2], 0.2);
        assert!(known(3));
        t.go([Wish::default(); 2], 0.2);
        println!("RESULT purse {before:.1} in the evening, {:.1} on the next morning", t.t.sc.daily.purse(0));
        assert!((t.t.sc.daily.purse(0) - before).abs() < 25.0);
        // what they take is theirs once the books have it, and somebody may have seen it
        println!("RESULT somebody looks: {}", t.me.watched);
        for (hour, what) in [(12.0, "Slip something"), (23.0, "Break open")] {
            let before = t.t.sc.daily.purse(0);
            t.folk.clock = 72.0 + hour;
            t.go([Wish::default(); 2], 0.2);
            does(&mut t, &s, h, what);
            t.go([Wish::default(); 2], 0.2);
            let more = (0..300).map(|_| { today::tick(3); std::thread::sleep(std::time::Duration::from_millis(100)); t.t.sc.daily.purse(0) - before }).find(|m| *m > 1.0);
            println!("RESULT {what}: {more:?} crowns, refused {:?}", today::refused(0));
        }
        // and it is in a saved game
        let text = t.t.sc.daily.text();
        assert_eq!(daily::Daily::read(&text).unwrap().text(), text);
    }
}
