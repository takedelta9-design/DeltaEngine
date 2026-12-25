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
// There is one clock: it goes faster only if both like it, and whoever moves ends it for both. A page takes the keys of the one it belongs to alone
#[test]
fn two_share_the_clock() {
    needs!(Assets);
    use pace::Pace;
    let mut t = Two::new(Try::new(), Vec2::new(0.0, 3.0));
    t.folk.pace.known(1.0e9);
    let hours = |t: &mut Two, w: [Wish; 2]| { let was = t.folk.clock; t.go(w, 1.0); (t.folk.clock - was) * folk::HOUR as f64 };
    let still = [Wish::default(); 2];
    let food = |t: &Two| [0, 1].map(|k| t.of(k).hunger.kcal);
    t.folk.pace.ask(0, Pace::Quick(10));
    let one = hours(&mut t, still);
    t.folk.pace.ask(1, Pace::Quick(10));
    let was = food(&t);
    let both = hours(&mut t, still);
    let ate = food(&t);
    println!("RESULT ten times as fast: {one:.2} s in a second when one asks, {both:.2} s when both do; in the stomach {was:.1?}, then {ate:.1?} kcal");
    assert!((one - 1.0).abs() < 0.01 && (both - 10.0).abs() < 0.1);
    assert!((0..2).all(|k| ate[k] < was[k] || was[k] == 0.0), "{was:?} {ate:?}");
    (0..2).for_each(|k| t.folk.pace.ask(k, Pace::Years));
    let days = hours(&mut t, still) / folk::HOUR as f64 / 24.0;
    println!("RESULT years: {days:.0} days in a second; in the stomach {:.1?} kcal", food(&t));
    assert!((days - 365.0 / 3.5).abs() < 2.0 && (0..2).all(|k| (food(&t)[k] - ate[k]).abs() < 1.0));
    let after = hours(&mut t, [Wish::default(), ahead()]);
    println!("RESULT the second one sets out: {after:.2} s in a second, {:?}", t.folk.pace.now());
    assert!((after - 1.0).abs() < 0.01 && t.folk.pace.now() == Pace::Living);
    // a page
    struct Book(std::rc::Rc<std::cell::RefCell<Vec<seat::Turn>>>);
    impl seat::Page for Book {
        fn key(&mut self, k: seat::Turn) { self.0.borrow_mut().push(k) }
        fn draw(&mut self, _: &mut ui_kit::UiCtx, _: usize, _: ui_kit::Rect) -> bool { true }
    }
    let read = std::rc::Rc::default();
    t.other.as_mut().unwrap().page = Some(Box::new(Book(std::rc::Rc::clone(&read))));
    let mut pad = gamepad::Pad::default();
    (pad.connected, pad.buttons, pad.ly) = (true, gamepad::BTN_DPAD_DOWN | gamepad::BTN_A, 1.0);
    let (first, second) = (t.me.buttons(&pad, DT).len(), t.other.as_mut().unwrap().buttons(&pad, DT).len());
    println!("RESULT the same buttons: the first player does {first} things, the second {second} and turns {:?}", read.borrow());
    assert!(first == 2 && second == 0 && *read.borrow() == [seat::Turn::Down, seat::Turn::Choose]);
    assert!(t.me.wish(&pad, false).ahead == 1.0 && t.other.as_ref().unwrap().wish(&pad, false).ahead == 0.0);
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
    let sits = |k: u32| folk::spots(k).and_then(|l| l.iter().find(|s| s.storey == 0 && s.sort == folk::Sort::Seat && s.seat.is_some()).map(|s| (s.stand, s.face)));
    // (what is in a house has to be worked out first: the likeliest are asked first)
    let first = |far: &dyn Fn(&towns::Solid) -> f32| {
        let mut l: Vec<_> = w.solids.iter().filter(|s| s.inner.is_some()).map(|s| (far(s), s)).collect();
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
    let (inn, out) = paths::door(inside::make(one.k).unwrap(), one.inner.unwrap().half).unwrap();
    let f = one.turn(inn - out);
    let way = f.x.atan2(f.y);
    t.t.sc.place_world(world::to_local2(one.at + one.turn(out).as_dvec2()), way);
    let (stand, face) = sits(two.k).unwrap();
    let f = two.turn(face);
    let at = world::to_local2(two.at + two.turn(stand).as_dvec2());
    t.of_mut(1).place_world_high(at, f.x.atan2(f.y), two.floor());
    t.me.yaw = way.cos().atan2(way.sin());
    t.go([Wish::default(); 2], 1.0);
    let door = inside::door_at(t.of(0).place, t.of(0).act_ground()).expect("a door is there");
    let shut = inside::leaf(door).angle;
    t.press(0, Press::Use);
    t.press(1, Press::Use);
    let mut wide = 0.0f32;
    for _ in 0..240 {
        t.go([Wish::default(); 2], DT);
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
    t.folk.clock = 12.4;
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
