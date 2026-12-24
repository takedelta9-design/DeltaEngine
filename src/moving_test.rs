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
