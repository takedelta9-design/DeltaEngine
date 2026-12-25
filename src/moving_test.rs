// How the player gets about: landing on the run, jumping backwards, getting up onto things (cargo test --release moving_ -- --nocapture).
use super::keys_test::Try;
use super::*;
use glam::Vec2;

const DT: f32 = 1.0 / 60.0;
fn to(deg: f32) -> Vec2 {
    let (s, c) = deg.to_radians().sin_cos();
    Vec2::new(s, c)
}
// the creator room, with one thing in it to stand on: so high, from `near` to `far` ahead of the middle
fn room(t: &mut Try, high: f32, near: f32, far: f32) {
    t.sc.stage = Default::default();
    t.sc.stage.on = true;
    t.sc.stage.items.clear();
    t.sc.stage.blocks = vec![creator::stage::Block { lo: Vec3::new(-6.0, 0.0, near), hi: Vec3::new(6.0, high, far), tint: [0.3; 3] }];
}
// they stand there, facing ahead
fn stand(t: &mut Try, what: &str, at: Vec2, high: f32) {
    println!("\n== {what}");
    t.sc.place_world_on(at, 0.0, high);
    t.fresh();
    t.go(Vec2::ZERO, None, 1, 0.5);
    t.pops.clear();
    t.slid = (0.0, 0.0, 0.0);
}
fn what(t: &Try) -> String {
    let q = t.sc.world_trace();
    let s = if q.doing == "-" { q.state } else { q.doing };
    if q.body == "anim" { s.to_string() } else { format!("{s}/{}", q.body) }
}
// They run off something and want to go another way before they are down, or right after it: they come round, they do not stop
#[test]
fn moving_lands_and_goes_on() {
    needs!(Assets);
    let mut t = Try::new();
    let mut bad = 0;
    for gait in 1..3 {
        for phase in 0..3 {
            for drop in [0.5f32, 0.9, 1.5] {
                for (by, late) in [(0.0, 0.0), (25.0, 0.0), (45.0, 0.0), (45.0, 0.1), (70.0, 0.0), (70.0, 0.1), (100.0, 0.0), (100.0, 0.1), (-70.0, 0.0), (-45.0, 0.1), (180.0, 0.0)] {
                    let far = [2.0, 3.5, 4.5][gait] + phase as f32 * 0.21;
                    room(&mut t, drop, -1.0, far);
                    stand(&mut t, "", Vec2::ZERO, drop);
                    let (mut before, mut least, mut slow, mut did, mut since) = (0.0f32, f32::MAX, 0.0, vec![], None::<f32>);
                    for _ in 0..420 {
                        let turned = t.sc.act.airborne() && late == 0.0 || since.is_some_and(|s| s >= late);
                        t.go(if turned { to(by) } else { Vec2::Y }, None, gait, DT);
                        let s = what(&t);
                        if did.last() != Some(&s) { did.push(s); }
                        let v = t.sc.world_trace().going.length();
                        if t.sc.act.airborne() { since = Some(-DT); } else if let Some(s) = &mut since {
                            *s += DT;
                            least = least.min(v);
                            if v < before * 0.5 { slow += DT; }
                            if *s > 1.6 { break; }
                        } else { before = v; }
                    }
                    let ways = t.sc.world_trace().going;
                    let off = to(by).angle_to(ways).to_degrees().abs();
                    // (a sharp turn is a recorded one, with a foot that brakes)
                    let ok = off < 25.0 && if by.abs() < 80.0 { least > before * 0.5 && ways.length() > before * 0.8 } else if by.abs() < 120.0 { least > before * 0.2 && ways.length() > before * 0.5 } else { true };
                    bad += !ok as usize;
                    let pop = t.pops.iter().map(|p| p.1).fold(0.0, f32::max);
                    println!("{} gait {gait} phase {phase} drop {drop:.1}, turns {by:4} {late:.1} s after: {before:.1} -> {least:.1} -> {:.1} m/s, {slow:.2} s below half, {off:.0} degrees off, pops {pop:.0}   {}", if ok { "  " } else { "!!" }, ways.length(), did.join(", "));
                }
            }
        }
    }
    assert!(bad == 0, "{bad} landings stop them");
}
// Backwards is backwards: that far, with the face where it was, whatever they did before
#[test]
fn moving_jumps_back() {
    needs!(Assets);
    let mut t = Try::new();
    let back = -Vec2::Y;
    let mut bad = vec![];
    // name, stance, gait, seconds of the way back before Space (below 0: of the way ahead), metres it has to go
    for (name, face, gait, before, far) in [
        ("S and Space at once", None, 1, 0.0, 0.5), ("stance, S and Space at once", Some(0.0), 1, 0.0, 0.5), ("stance, a step back, then Space", Some(0.0), 0, 0.25, 0.5),
        ("stance, walking back", Some(0.0), 0, 1.5, 0.7), ("stance, jogging back", Some(0.0), 1, 1.5, 1.2), ("stance, back with the run key", Some(0.0), 2, 1.5, 1.2),
        ("jogs ahead, then S and Space", None, 1, -1.5, -4.0), ("runs ahead, then S and Space", None, 2, -1.5, -6.0), ("stance, jogs ahead, then S and Space", Some(0.0), 1, -1.5, -4.0),
    ] {
        room(&mut t, 0.1, 50.0, 51.0);
        stand(&mut t, name, Vec2::ZERO, 0.0);
        if before < 0.0 { t.go(Vec2::Y, face, gait, -before); } else { t.go(back, face, gait, before); }
        let (from, v0, yaw0) = (t.sc.place, t.sc.world_trace().going.length(), t.sc.world_yaw());
        t.slid = (0.0, 0.0, 0.0);
        t.sc.world_jump();
        let (mut landed, mut turned, mut least) = (None, 0.0f32, f32::MAX);
        for i in 0..150 {
            t.go(back, face, gait, DT);
            let q = t.sc.world_trace();
            if q.doing.ends_with("air") || q.doing.ends_with("load") {
                turned = turned.max((q.facing - yaw0).sin().atan2((q.facing - yaw0).cos()).abs().to_degrees());
            } else if landed.is_none() { landed = Some(t.sc.place); }
            if q.doing.ends_with("air") || q.doing.ends_with("land") { least = least.min(q.going.length()); }
            if i % 10 == 0 { println!("    {:.2} {:<10} {:<34} at {:+.2} goes {:+.1} faces {:+.0}", i as f32 * DT, q.doing, q.clip.trim_start_matches("MOB1_"), t.sc.place.y - from.y, q.going.y, q.facing.to_degrees()); }
        }
        let went = from.y - landed.unwrap_or(from).y;
        println!("  went back {went:.2} m until the feet were down, {v0:.1} -> at least {least:.1} m/s, turned {turned:.0} degrees");
        t.end();
        let keeps = face.is_none() || before <= 0.5 || least > v0 * 0.7;
        if went < far || turned > 25.0 || !keeps || t.slid.0 > if face.is_some() && before < 0.0 { 0.8 } else { 0.4 } { bad.push(name); }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
// Space gets them up onto what is in front of them, from wherever they press it
#[test]
fn moving_leaps_up() {
    needs!(Assets);
    let mut t = Try::new();
    let mut bad = 0;
    for high in [0.4f32, 0.6, 0.8, 0.95, 1.05, 1.15, 1.6] {
        for (gait, gap) in [(9usize, 0.30f32), (9, 0.5), (9, 0.8), (9, 1.1), (0, 0.4), (0, 0.9), (1, 0.5), (1, 1.0), (1, 1.6), (2, 0.6), (2, 1.4), (2, 2.4)] {
            let wide = 2.6;
            let edge = [3.0, 5.0, 7.0].get(gait).copied().unwrap_or(gap);
            room(&mut t, high, edge, edge + wide);
            stand(&mut t, "", Vec2::ZERO, 0.0);
            let top = high;
            let (mut said, mut did, mut time, mut up, mut pushed) = (String::new(), vec![], 0.0, None, 0.0f32);
            for _ in 0..360 {
                if said.is_empty() && edge - t.sc.place.y < gap + 0.01 { said = t.sc.world_jump(); }
                let go = gait < 9 || !said.is_empty() && up.is_some_and(|u| time - u > 0.3);
                t.go(if go { Vec2::Y } else { Vec2::ZERO }, None, gait.min(2), DT);
                if !said.is_empty() { time += DT; }
                let s = what(&t);
                if did.last() != Some(&s) { did.push(s); }
                // the soles in the side of it
                for (p, _) in t.sc.world_soles() {
                    let y = t.sc.world_joints()[3].y.min(t.sc.world_joints()[4].y);
                    if p.y > edge + 0.05 && p.y < edge + 0.6 { pushed = pushed.max(top - y); }
                }
                if up.is_none() && !t.sc.act.airborne() && (t.sc.act.ground() - top).abs() < 0.05 && t.sc.place.y > edge { up = Some(time); }
                if up.is_some_and(|u| time - u > 0.8) { break; }
            }
            if std::env::var("SAY").is_ok() { t.sc.act.log.drain(..).for_each(|l| println!("      {l}")); println!("      at {:.2} past the edge, {:.2} up", t.sc.place.y - edge, t.sc.act.ground() - top); }
            let can = high < 1.2;
            // (at a run they clear a low one as a whole)
            let ok = (up.is_some_and(|u| u < 2.2) || t.sc.act.airborne() || t.sc.place.y > edge + wide) == can;
            bad += !ok as usize;
            let pop = t.pops.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(String::new(), |p| format!("{:.0} m/s {}", p.1, p.2));
            println!("{} {high:.2} m high, {} from {gap:.1} m: [{said}] {} up after {:.2} s, soles {:.2} m deep, {pop}", if ok { "  " } else { "!!" }, ["walk", "jog", "run"].get(gait).unwrap_or(&"stand"), did.join(", "), up.unwrap_or(f32::NAN), pushed);
        }
    }
    assert!(bad == 0, "{bad} times they did not get up, or up what is too high");
}
// Shoved, or down hard on the run: a small one is caught, a middling one makes them stumble, a big one has them on the floor, and up they get
#[test]
fn moving_stumbles() {
    needs!(Assets);
    let mut t = Try::new();
    let mut bad = vec![];
    // gait (none: they stand), newtons, which way of them, whether they fall
    for (gait, n, by, falls) in [
        (None, 400.0, 0.0, false), (None, 400.0, 90.0, false), (None, 400.0, 180.0, false), (None, 700.0, 90.0, false), (None, 700.0, 180.0, false), (None, 1100.0, 0.0, true),
        (Some(1), 400.0, 0.0, false), (Some(1), 500.0, 90.0, false), (Some(1), 1000.0, 0.0, true),
        (Some(2), 400.0, 0.0, false), (Some(2), 600.0, 90.0, false), (Some(2), 1000.0, 0.0, true),
    ] {
        room(&mut t, 0.1, 80.0, 81.0);
        stand(&mut t, "", Vec2::ZERO, 0.0);
        let go = if gait.is_some() { Vec2::Y } else { Vec2::ZERO };
        t.go(go, None, gait.unwrap_or(1), 1.7);
        let push = to(by) * n;
        t.sc.world_shove(creator::stage::body::PART_CHEST, Vec3::new(push.x, 0.0, push.y), 0.25);
        let (mut fell, mut wide, mut slow, mut up) = (false, 0.0f32, f32::MAX, None);
        for i in 0..600 {
            t.go(go, None, gait.unwrap_or(1), DT);
            let q = t.sc.world_trace();
            fell |= matches!(q.body, "fall" | "down");
            let f = t.sc.world_soles().map(|p| p.0);
            if !fell && i < 180 {
                wide = wide.max(f[0].distance(f[1]));
                slow = slow.min(q.going.length());
            }
            if up.is_none() && i > 10 && q.body == "anim" { up = Some(i as f32 * DT); }
        }
        let ok = fell == falls && up.is_some() && (gait.is_some() || fell || wide < 1.2);
        println!("{} gait {gait:?}, {n:.0} N at {by} degrees: {}, themselves again after {:.1} s, feet {wide:.2} m apart at most, {slow:.1} m/s at least", if ok { "  " } else { "!!" }, if fell { "falls" } else { "stays up" }, up.unwrap_or(f32::NAN));
        if !ok { bad.push(format!("{gait:?} {n} {by}")); }
    }
    for (gait, drop) in [(1, 1.2f32), (2, 1.2), (1, 2.0), (2, 2.0), (2, 2.6)] {
        room(&mut t, drop, -1.0, 4.0);
        stand(&mut t, "", Vec2::ZERO, drop);
        t.sc.act.log.clear();
        let (mut did, mut trips, mut slow) = (vec![], false, f32::MAX);
        for _ in 0..270 {
            t.go(Vec2::Y, None, gait, DT);
            let s = what(&t);
            if did.last() != Some(&s) { did.push(s); }
            trips |= t.sc.act.log.iter().any(|l| l.contains("stumbles out of"));
            if did.iter().any(|d| d.contains("land")) { slow = slow.min(t.sc.world_trace().going.length()); }
        }
        let fell = did.iter().any(|d| d.contains("down"));
        let ok = !fell && trips == (drop > 1.7) && slow > 1.0;
        println!("{} gait {gait}, {drop} m down: {slow:.1} m/s at least   {}", if ok { "  " } else { "!!" }, did.join(", "));
        if !ok { bad.push(format!("{gait} {drop} m")); }
    }
    assert!(bad.is_empty(), "wrong: {}", bad.join("; "));
}
// Somebody else stands in the way, out in the world: walked into they move aside, run into they go down. Whoever ran goes on on their own feet
#[test]
fn moving_into_people() {
    needs!(Assets, Card);
    set_world(&Params::default());
    let (mut me, st) = creator::Scene::new_world(init_gpu(), 64, 64, None).expect("body.bin present");
    // (somewhere flat and dry)
    let spot = (0..4000).map(|i| to(i as f32 * 137.5) * (8.0 + (i as f32).sqrt() * 2.5)).filter(|p| land(p.x, p.y).0 > land(p.x, p.y).1 + 2.0)
        .min_by(|a, b| terrain_normal(b.x, b.y).y.total_cmp(&terrain_normal(a.x, a.y).y)).unwrap();
    me.place_world(spot, 0.0);
    let mut all = npc::NpcManager::default();
    all.spawn(&mut me, &st, Vec2::Y, 1.0).expect("somebody else");
    all.wander = false;
    let mut bad = vec![];
    for (gait, aside) in [(0usize, 0.0f32), (0, 0.2), (1, 0.0), (1, 0.2), (2, 0.0), (2, 0.2)] {
        me.place_world(spot, 0.0);
        all.reposition(&mut me, 0, spot + Vec2::new(aside, [2.2, 3.5, 5.0][gait]), std::f32::consts::PI);
        let mut go = |me: &mut creator::Scene, on: bool| {
            let cam = me.world_hips() - Vec3::Z * 3.0;
            me.set_world_steer(if on { Vec2::Y } else { Vec2::ZERO }, None, gait, (cam, Vec3::Z));
            all.step_all(me, &st, cam, DT);
            let n = &all.npcs[0].scene;
            (n.world_ragdoll_state(), n.world_hips() - me.world_hips())
        };
        (0..30).for_each(|_| { go(&mut me, false); });
        me.act.log.clear();
        let (mut mine, mut theirs, mut near) = (vec![("anim", 0.0f32)], vec![("anim", 0.0f32)], f32::MAX);
        for i in 0..540 {
            let (n, d) = go(&mut me, i < [170, 110, 90][gait]);
            let m = me.world_ragdoll_state();
            if mine.last().unwrap().0 != m { mine.push((m, i as f32 * DT)); }
            if theirs.last().unwrap().0 != n { theirs.push((n, i as f32 * DT)); }
            if n != "fall" && n != "down" && n != "rise" { near = near.min(Vec2::new(d.x, d.z).length()); }
        }
        let falls = |l: &[(&str, f32)]| l.iter().any(|s| s.0 == "fall");
        let ok = !falls(&mine) && (gait == 1 || falls(&theirs) == (gait == 2)) && near > 0.25;
        println!("{} {} into somebody {aside:.1} m aside: mine {mine:.2?}, theirs {theirs:.2?}, {near:.2} m at the nearest", if ok { "  " } else { "!!" }, ["walks", "jogs", "runs"][gait]);
        for l in me.act.log.iter().filter(|l| l.contains("body")) { println!("       me: {l}"); }
        for l in all.npcs[0].scene.act.log.drain(..).filter(|l| l.contains("body")) { println!("       they: {l}"); }
        if !ok { bad.push(format!("{gait} {aside}")); }
    }
    assert!(bad.is_empty(), "wrong: {}", bad.join("; "));
}
// On top of something the same becomes of them as on the floor: whatever counts as high or low counts from the ground they stand on
#[test]
fn moving_high_up() {
    needs!(Assets);
    let mut t = Try::new();
    let mut bad = vec![];
    for (n, by) in [(450.0f32, 90.0f32), (700.0, 180.0), (1150.0, 0.0), (1400.0, 90.0), (1150.0, 180.0)] {
        let mut one = |high: f32| {
            if high > 0.0 { room(&mut t, high, -20.0, 20.0) } else { room(&mut t, 0.1, 80.0, 81.0) }
            stand(&mut t, "", Vec2::ZERO, high);
            t.sc.act.log.clear();
            let push = to(by) * n;
            t.sc.world_shove(creator::stage::body::PART_CHEST, Vec3::new(push.x, 0.0, push.y), 0.25);
            let mut did: Vec<(&str, f32)> = vec![];
            for i in 0..600 {
                t.go(Vec2::ZERO, None, 1, DT);
                let b = t.sc.world_trace().body;
                if did.last().is_none_or(|d| d.0 != b) { did.push((b, i as f32 * DT)); }
            }
            t.sc.act.log.iter().filter(|l| l.contains("body:")).take(6).for_each(|l| println!("        {l}"));
            did
        };
        let (low, high) = (one(0.0), one(3.0));
        // (one step at leisure more or less, to stand well again, is no difference)
        let ok = low.len() == high.len() && low.iter().zip(&high).all(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() < 0.9);
        println!("{} {n:.0} N at {by} degrees: on the floor {low:.2?}, 3 m up {high:.2?}", if ok { "  " } else { "!!" });
        if !ok { bad.push(format!("{n} {by}")); }
    }
    assert!(bad.is_empty(), "wrong: {}", bad.join("; "));
}
// From ledge to ledge over the gaps, with Space pressed at any time of the landing before: none of the presses is lost
#[test]
fn moving_leaps_on() {
    needs!(Assets);
    let mut t = Try::new();
    let mut bad = vec![];
    for early in [0.02f32, 0.10, 0.18, 0.26] {
        room(&mut t, 0.55, 3.0, 4.4);
        let b = t.sc.stage.blocks[0];
        t.sc.stage.blocks.push(creator::stage::Block { lo: Vec3::new(b.lo.x, 0.0, 5.2), hi: Vec3::new(b.hi.x, 1.05, 6.6), ..b });
        stand(&mut t, "", Vec2::ZERO, 0.0);
        let (mut first, mut landed, mut again, mut top) = (false, None::<f32>, false, 0.0f32);
        for _ in 0..360 {
            if !first && t.sc.place.y > 1.6 {
                first = true;
                t.sc.world_jump();
            }
            t.go(Vec2::Y, None, 1, DT);
            if landed.is_none() && t.sc.world_trace().doing.ends_with("land") { landed = Some(0.0); }
            if let Some(l) = &mut landed {
                *l += DT;
                if *l >= early && !again {
                    again = true;
                    t.sc.world_jump();
                }
            }
            if !t.sc.act.airborne() { top = top.max(t.sc.act_ground()); }
        }
        println!("{} Space {early:.2} s after the feet are down: they get up to {top:.2} m", if top > 1.0 { "  " } else { "!!" });
        if top < 1.0 { bad.push(early); }
    }
    assert!(bad.is_empty(), "lost: {bad:?}");
}
// Into things: from three metres off, at a jog and a run, straight and at a slant, with the key held down all the while.
// Legs that go on running while the body stands still are what must not be seen
#[test]
fn moving_into_things() {
    needs!(Assets);
    let mut t = Try::new();
    let mut bad = 0;
    let trace = std::env::var("SAY").ok();
    for (name, mid, from) in [("table", Vec2::new(-2.6, 2.25), 180.0f32), ("table's end", Vec2::new(-2.6, 2.25), 90.0), ("shelf", Vec2::new(-2.5, 5.02), 180.0), ("shelf's end", Vec2::new(-2.5, 5.02), 90.0), ("low wall", Vec2::new(-6.2, 4.1), 180.0), ("knee ledge", Vec2::new(3.1, 6.6), 0.0), ("hip ledge", Vec2::new(5.3, 6.7), 0.0), ("high ledge", Vec2::new(7.6, 6.8), 0.0), ("door wall", Vec2::new(1.0, 7.06), 0.0)] {
        for gait in [1, 2] {
            for slant in [0.0f32, 25.0, 50.0] {
                t.sc.stage = Default::default();
                t.sc.stage.on = true;
                let go = to(slant + if from == 0.0 { 0.0 } else { from });
                stand(&mut t, "", mid - go * 3.6, 0.0);
                t.sc.act.log.clear();
                let what1 = format!("{name} {gait} {slant}");
                let say = trace.as_ref() == Some(&what1);
                let (mut spot, mut worst, mut awake, mut did, mut wide, mut fast) = (0.0f32, 0.0f32, 0.0f32, vec![], 0.0f32, 0.0f32);
                let mut inside = 0.0f32;
                for i in 0..270 {
                    let was = t.sc.place;
                    t.go(go, None, gait, DT);
                    let q = t.sc.world_trace();
                    let (own, real) = (q.going.length(), (t.sc.place - was).length() / DT);
                    // the legs go this fast, and they get on this fast
                    let idle = !matches!(q.body, "fall" | "down" | "rise") && own > 1.0 && real < own * 0.4;
                    spot = if idle { spot + DT } else { 0.0 };
                    worst = worst.max(spot);
                    awake += if q.body == "balance" { DT } else { 0.0 };
                    let f = t.sc.world_soles().map(|p| p.0);
                    if own < 1.0 && q.body != "fall" && q.body != "down" && q.body != "rise" { wide = wide.max(f[0].distance(f[1])); }
                    // the trunk may touch, not go in
                    let hips = t.sc.world_hips();
                    if t.sc.on_their_feet() { inside = inside.max(t.sc.stage.out(Vec2::new(hips.x, hips.z), t.sc.act.ground(), 0.10).length()); }
                    fast = fast.max((t.sc.place - was).length() / DT);
                    let s = what(&t);
                    if did.last() != Some(&s) { did.push(s); }
                    if say { println!("  {:.2} at {:.2?} hips {hips:.2?} own {own:.1} real {real:.1} {} {} feet {:.2}", i as f32 * DT, t.sc.place, what(&t), q.clip.trim_start_matches("MOB1_"), f[0].distance(f[1])); t.sc.act.log.drain(..).for_each(|l| println!("      {l}")); }
                }
                if say { t.sc.act.log.iter().for_each(|l| println!("  {l}")); }
                let ok = worst < 0.2;
                bad += !ok as usize;
                println!("{} {what1}: legs run on the spot {worst:.2} s, body awake {awake:.1} s, feet {wide:.2} apart, {inside:.2} m in, at most {fast:.1} m/s   {}", if ok { "  " } else { "!!" }, did.join(", "));
                t.sc.act.log.iter().filter(|l| l.contains("body:") && !l.contains("follows")).take(6).for_each(|l| println!("        {l}"));
            }
        }
    }
    assert!(bad == 0, "{bad} times they run on the spot");
}
// Thrown off balance without falling: the feet are set down, not slid, and the arms work to keep them up
#[test]
fn moving_feet_and_arms() {
    needs!(Assets);
    let mut t = Try::new();
    let mut bad = vec![];
    // newtons and which way of them (standing); or none: they run against a wall, from nearer or further away
    for (n, by) in [(450.0f32, 0.0f32), (450.0, 90.0), (450.0, 180.0), (700.0, 90.0), (700.0, 135.0), (700.0, 180.0), (700.0, -90.0), (0.0, 0.0), (0.0, 1.0)] {
        room(&mut t, 2.5, 3.2, 3.4);
        stand(&mut t, "", if n > 0.0 { Vec2::new(0.0, -2.0) } else { Vec2::new(0.0, if by == 0.0 { 1.9 } else { 1.5 }) }, 0.0);
        t.sc.act.log.clear();
        let say = std::env::var("SAY").is_ok_and(|q| q == format!("{n} {by}"));
        let go = if n > 0.0 { Vec2::ZERO } else { to(by) };
        if n > 0.0 {
            let push = to(by) * n;
            t.sc.world_shove(creator::stage::body::PART_CHEST, Vec3::new(push.x, 0.0, push.y), 0.25);
        }
        let hands = |t: &Try| {
            let (c, q) = (t.sc.d.bone("spine01"), &t.sc.pose);
            ["wrist.L", "wrist.R"].map(|b| q.r[c].inverse() * (q.t[t.sc.d.bone(b)] - q.t[c]))
        };
        let (mut hit, mut slid, mut wide, mut swung, mut high, mut fell) = (None::<f32>, [0.0f32; 2], 0.0f32, [0.0f32; 2], f32::MIN, false);
        let (mut was, mut hand) = (t.sc.world_soles(), hands(&t));
        for _ in 0..300 {
            t.go(if hit.is_some() { Vec2::ZERO } else { go }, None, 2, DT);
            let q = t.sc.world_trace();
            fell |= matches!(q.body, "fall" | "down");
            if hit.is_none() && q.body == "balance" { hit = Some(0.0); }
            let (now, h) = (t.sc.world_soles(), hands(&t));
            if let Some(s) = &mut hit {
                *s += DT;
                if *s < 3.0 && !fell {
                    for i in 0..2 {
                        if now[i].1.max(was[i].1) < 0.035 { slid[i] += now[i].0.distance(was[i].0); }
                        if *s < 1.0 { swung[i] += h[i].distance(hand[i]); }
                    }
                    if *s > 0.7 && now[0].0.distance(now[1].0) > 0.55 { wide += DT; }
                    high = high.max(h[0].y.min(h[1].y));
                }
            }
            if say && hit.is_some() && !fell { println!("  {:.2} {} left {:.2} {:.2} up {:.3} by {:.3}  right {:.2} {:.2} up {:.3} by {:.3}  ankles {:.3} {:.3} hips {:.2} {:.2}", hit.unwrap(), q.body, now[0].0.x, now[0].0.y, now[0].1, now[0].0.distance(was[0].0), now[1].0.x, now[1].0.y, now[1].1, now[1].0.distance(was[1].0), t.sc.pose.t[t.sc.d.bone("foot.L")].y, t.sc.pose.t[t.sc.d.bone("foot.R")].y, t.sc.pose.t[0].x, t.sc.pose.t[0].z); }
            (was, hand) = (now, h);
        }
        // (the harder the shove the more the arms do; and against a wall that fast they may well sit down after a few steps back)
        let arms = if n == 450.0 { 0.45 } else { 0.7 };
        let ok = hit.is_some() && (!fell || n == 0.0) && slid[0].max(slid[1]) < 0.30 && wide < 1.2 && swung[0].min(swung[1]) > arms;
        println!("{} {}: feet slide {:.2} and {:.2} m, legs wide apart for {wide:.1} s, hands swing {:.1} and {:.1} m, the lower one up to {high:.2} of the chest{}", if ok { "  " } else { "!!" }, if n > 0.0 { format!("{n:.0} N at {by}") } else { format!("a wall at a run, {by}") }, slid[0], slid[1], swung[0], swung[1], if fell { ", falls" } else { "" });
        t.sc.act.log.iter().filter(|l| l.contains("body:")).take(8).for_each(|l| println!("        {l}"));
        if !ok { bad.push(format!("{n} {by}")); }
    }
    assert!(bad.is_empty(), "wrong: {}", bad.join("; "));
}
