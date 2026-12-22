// Every movement with the hands and the feet, played without a window and written down picture by picture, to be looked at in numbers:
// REVIEW=<folder> cargo test --release review_moves   (tools/dev/review.py reads the files). ONLY=<part of a name>: just those
use super::*;
use crate::keys_test::Try;
use std::io::Write;

const BONES: [&str; 24] = [
    "root", "spine03", "spine01", "neck01", "head", "clavicle.L", "upperarm01.L", "lowerarm01.L", "wrist.L", "finger3-1.L", "clavicle.R", "upperarm01.R", "lowerarm01.R", "wrist.R", "finger3-1.R",
    "upperleg01.L", "lowerleg01.L", "foot.L", "toe3-1.L", "upperleg01.R", "lowerleg01.R", "foot.R", "toe3-1.R", "spine05",
];
struct Film {
    out: std::io::BufWriter<std::fs::File>,
    item: Option<usize>,
}
impl Film {
    fn new(name: &str) -> Film {
        let dir = std::env::var("REVIEW").unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        Film { out: std::io::BufWriter::new(std::fs::File::create(format!("{dir}/{name}.txt")).unwrap()), item: None }
    }
    fn go(&mut self, t: &mut Try, to: Vec2, gait: usize, secs: f32) {
        self.face(t, to, None, gait, secs)
    }
    fn face(&mut self, t: &mut Try, to: Vec2, face: Option<f32>, gait: usize, secs: f32) {
        for _ in 0..(secs * 60.0).round() as usize {
            t.go(to, face, gait, 1.0 / 60.0);
            let s = &t.sc;
            let q = s.world_trace();
            let mut l = format!("{:.4}|{}|{}|{}|{}|{:.4}", t.t, q.doing, q.state, q.clip, q.body, s.act.ground());
            for b in BONES {
                let i = s.d.bone(b);
                let (p, r) = (s.pose.t[i], s.pose.r[i]);
                l += &format!("|{:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4}", p.x, p.y, p.z, r.x, r.y, r.z, r.w);
            }
            // the thing: where it is drawn, where it belongs
            match self.item.map(|i| &s.stage.items[i]) {
                Some(i) => l += &format!("|{:?}|{:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4}", i.place, i.shown.0.x, i.shown.0.y, i.shown.0.z, i.shown.1.x, i.shown.1.y, i.shown.1.z, i.shown.1.w),
                None => l += "|-|0 0 0 0 0 0 1",
            }
            let d = &s.stage.door;
            l += &format!("|{:.4} {:.4} {}|{} {}", d.angle, d.lever, d.held as i32, q.down[0] as i32, q.down[1] as i32);
            // both hands of the door, where the fist would be
            let g = [1.0, -1.0].map(|x| d.grip(x).0);
            l += &format!("|{:.3} {:.3} {:.3} {:.3} {:.3} {:.3}", g[0].x, g[0].y, g[0].z, g[1].x, g[1].y, g[1].z);
            writeln!(self.out, "{l}").unwrap();
        }
    }
    fn wait(&mut self, t: &mut Try, most: f32) {
        let t0 = t.t;
        while t.t < t0 + most && (t.t < t0 + 0.1 || t.sc.act.busy() || !t.sc.act.hands.idle() || t.sc.bags.moving() || t.sc.bags.digging()) {
            self.go(t, Vec2::ZERO, 1, 1.0 / 60.0);
        }
    }
}
fn lay(t: &mut Try, what: &str, ahead: f32, aside: f32, over: f32) -> usize {
    let s = &mut t.sc;
    let (kind, shape, tint) = goods::ware(what).unwrap();
    let d = dir(s.mover.as_ref().unwrap().facing());
    let p = s.place + d * ahead + left(d) * aside;
    let mut i = Item::new(kind, shape, v3(p, crate::world::terrain_h(p.x, p.y) + shape.half() + 0.01 + over), tint);
    i.still = over > 0.0;
    s.stage.items.push(i);
    s.stage.items.len() - 1
}
fn fresh(t: &mut Try) {
    let s = &mut t.sc;
    s.act.fell(&mut s.stage, Vec3::ZERO);
    s.bags = Default::default();
    s.stage.afresh();
    s.act.hands = Hands { mine: true, ..Default::default() };
    s.act.low = false;
    t.begin("");
    t.log = false;
}
#[test]
fn review_moves() {
    if std::env::var("REVIEW").is_err() {
        return;
    }
    let only = std::env::var("ONLY").unwrap_or_default();
    let mut t = Try::new();
    let flat = t.spot;
    let z = Vec2::ZERO;
    let f = Vec2::Y;
    let wants = |n: &str| only.is_empty() || n.contains(&only);
    let tell = |t: &mut Try, n: &str| {
        println!("RESULT {n}: pops {:?} said {:?}", t.pops.iter().map(|p| format!("{:.2}s {:.0}m/s {}", p.0, p.1, p.2)).take(4).collect::<Vec<_>>(), std::mem::take(&mut t.sc.act.said));
        for l in t.sc.act.log.drain(..) { println!("   log {l}"); }
    };
    // ---- the feet
    let paths: [(&str, Vec<(Vec2, usize, f32)>); 12] = [
        ("stand", vec![(z, 1, 6.0)]),
        ("walk_stop", vec![(z, 0, 0.5), (f, 0, 3.0), (z, 0, 1.5)]),
        ("jog_stop", vec![(z, 1, 0.5), (f, 1, 3.0), (z, 1, 1.5)]),
        ("run_stop", vec![(z, 2, 0.5), (f, 2, 3.0), (z, 2, 2.0)]),
        ("run_back", vec![(f, 2, 2.5), (-f, 2, 2.0), (z, 2, 1.5)]),
        ("jog_side", vec![(f, 1, 2.0), (Vec2::X, 1, 2.0), (z, 1, 1.0)]),
        ("walk_taps", vec![(z, 1, 0.3), (f, 1, 0.12), (z, 1, 0.8), (f, 1, 0.12), (z, 1, 0.8), (f, 1, 0.12), (z, 1, 0.8)]),
        ("walk_back", vec![(z, 1, 0.3), (-f, 1, 2.0), (z, 1, 1.0)]),
        ("circle", (0..24).map(|i| { let a = i as f32 * 0.26; (Vec2::new(a.sin(), a.cos()), 1usize, 0.2) }).collect()),
        ("gaits", vec![(f, 0, 1.5), (f, 1, 1.5), (f, 2, 2.0), (f, 1, 1.5), (f, 0, 1.5), (z, 0, 1.0)]),
        ("zigzag", (0..10).map(|i| (Vec2::new([0.7, -0.7][i % 2], 0.7), 1usize, 0.4)).collect()),
        ("turn_spot", vec![(z, 1, 0.5)]),
    ];
    for (n, p) in &paths {
        if !wants(n) { continue }
        fresh(&mut t);
        let mut film = Film::new(n);
        for (to, gait, secs) in p { film.go(&mut t, *to, *gait, *secs); }
        if *n == "turn_spot" {
            for a in [1.57, 3.1, 0.0f32] { film.face(&mut t, z, Some(a), 1, 1.6); }
        }
        tell(&mut t, n);
    }
    for (n, run) in [("jump_stand", 9), ("jump_jog", 1), ("jump_run", 2)] {
        if !wants(n) { continue }
        fresh(&mut t);
        let mut film = Film::new(n);
        if run < 9 { film.go(&mut t, f, run, 2.0); }
        super::super::jump_it(&mut t.sc);
        film.go(&mut t, if run < 9 { f } else { z }, run.min(2), 2.0);
        tell(&mut t, n);
    }
    if wants("crouch") {
        fresh(&mut t);
        let mut film = Film::new("crouch");
        film.go(&mut t, z, 1, 0.5);
        super::super::crouch_it(&mut t.sc);
        film.go(&mut t, z, 1, 1.0);
        film.go(&mut t, f, 1, 2.0);
        film.go(&mut t, z, 1, 0.8);
        super::super::crouch_it(&mut t.sc);
        film.go(&mut t, z, 1, 1.2);
        tell(&mut t, "crouch");
    }
    // ---- taking and putting down, at every height
    for (what, short) in [("Tin of beans", "tin"), ("Water bottle", "bottle"), ("Hand axe", "axe"), ("Crowbar", "crowbar"), ("Toolbox", "toolbox"), ("Crate", "crate"), ("Backpack", "pack")] {
        for (over, at) in [(0.0, "ground"), (0.45, "seat"), (0.80, "table"), (1.35, "shelf"), (1.75, "top")] {
            let n = format!("take_{short}_{at}");
            if !wants(&n) || over > 0.0 && matches!(short, "pack" | "axe" | "crowbar") { continue }
            fresh(&mut t);
            let i = lay(&mut t, what, 0.9, 0.1, over);
            let mut film = Film::new(&n);
            film.item = Some(i);
            film.go(&mut t, z, 1, 0.4);
            use_it(&mut t.sc, Some(what));
            film.wait(&mut t, 7.0);
            film.go(&mut t, z, 1, 0.6);
            if over == 0.0 {
                film.go(&mut t, f, 1, 1.6);
                film.go(&mut t, z, 1, 1.0);
                drop_it(&mut t.sc);
                film.wait(&mut t, 7.0);
                film.go(&mut t, z, 1, 0.8);
            }
            tell(&mut t, &n);
        }
    }
    if wants("work") {
        fresh(&mut t);
        let mut film = Film::new("work");
        for k in 8..15 {
            film.go(&mut t, z, 1, 0.4);
            println!("   work {k}: {:?}", t.sc.world_emote(k));
            film.go(&mut t, z, 1, 2.4);
        }
        tell(&mut t, "work");
    }
    // ---- on the move
    for (n, gait) in [("grab_walking", 0usize), ("grab_running", 2)] {
        if !wants(n) { continue }
        fresh(&mut t);
        let i = lay(&mut t, "Tin of beans", 5.0, 0.2, 0.0);
        let mut film = Film::new(n);
        film.item = Some(i);
        for _ in 0..600 {
            film.go(&mut t, f, gait, 1.0 / 60.0);
            if v2(t.sc.stage.items[i].at).distance(t.sc.place) < 1.6 { break }
        }
        // the key is pressed while they go on
        let _ = order(&mut t.sc, Thing::Item(i), To::Hand(1));
        film.go(&mut t, f, gait, 3.0);
        tell(&mut t, n);
    }
    let with = |t: &mut Try, what: &str| {
        fresh(t);
        let i = lay(t, what, 0.7, 0.0, 0.0);
        let _ = order(&mut t.sc, Thing::Item(i), To::Hand(1));
        let t0 = t.t;
        while t.t < t0 + 6.0 && (t.t < t0 + 0.1 || t.sc.act.busy() || !t.sc.act.hands.idle()) { t.go(Vec2::ZERO, None, 1, 1.0 / 60.0); }
        t.go(Vec2::ZERO, None, 1, 0.5);
        t.pops.clear();
        i
    };
    if wants("swap") {
        let i = with(&mut t, "Water bottle");
        let mut film = Film::new("swap");
        film.item = Some(i);
        film.go(&mut t, z, 1, 0.3);
        swap_it(&mut t.sc);
        film.go(&mut t, z, 1, 1.4);
        tell(&mut t, "swap");
    }
    if wants("drop_moving") {
        let i = with(&mut t, "Water bottle");
        let mut film = Film::new("drop_moving");
        film.item = Some(i);
        film.go(&mut t, f, 1, 1.5);
        drop_it(&mut t.sc);
        film.go(&mut t, f, 1, 1.0);
        tell(&mut t, "drop_moving");
    }
    if wants("shove") {
        fresh(&mut t);
        let mut film = Film::new("shove");
        film.go(&mut t, z, 1, 0.3);
        shove(&mut t.sc);
        film.go(&mut t, z, 1, 1.2);
        tell(&mut t, "shove");
    }
    // ---- into a bag on the back and out of it, the way the inventory asks for it
    if wants("bag") {
        let i = with(&mut t, "Tin of beans");
        let (kind, shape, tint) = goods::ware("Backpack").unwrap();
        t.sc.stage.items.push(Item::new(kind, shape, Vec3::ZERO, tint));
        let b = t.sc.stage.items.len() - 1;
        put_back(&mut t.sc, b, &[]);
        t.go(z, None, 1, 0.5);
        for (n, to) in [("bag_in", To::Bag(b)), ("bag_out", To::Hand(1)), ("bag_in2", To::Bag(b)), ("bag_to_ground", To::Ground)] {
            let mut film = Film::new(n);
            film.item = Some(i);
            film.go(&mut t, z, 1, 0.3);
            println!("   {n}: {:?}", order(&mut t.sc, Thing::Item(i), to));
            film.wait(&mut t, 6.0);
            film.go(&mut t, z, 1, 1.0);
            tell(&mut t, n);
        }
    }
    // a bag on the back; a bag on the ground; a cupboard; an axe and a toolbox from hand to hand, and two things at once
    for (n, what, bag, place) in [("stow_back", "Water bottle", "Backpack", 0), ("stow_ground", "Water bottle", "Duffle", 1), ("stow_shelf", "Water bottle", "Wardrobe", 2)] {
        if !wants(n) { continue }
        let i = with(&mut t, what);
        let f = t.sc.mover.as_ref().unwrap().facing();
        let (kind, shape, tint) = goods::ware(bag).unwrap();
        let p = t.sc.place + dir(f) * 0.9 + left(dir(f)) * 0.3;
        let mut b = Item::new(kind, shape, v3(p, crate::world::terrain_h(p.x, p.y) + shape.half()), tint);
        b.rot = Quat::from_rotation_y(f + std::f32::consts::PI);
        b.place = [Place::Back, Place::Loose, Place::Stands][place];
        t.sc.stage.items.push(b);
        let b = t.sc.stage.items.len() - 1;
        t.go(z, None, 1, 0.8);
        let mut film = Film::new(n);
        film.item = Some(i);
        film.go(&mut t, z, 1, 0.3);
        println!("   in: {:?}", order(&mut t.sc, Thing::Item(i), To::Bag(b)));
        film.wait(&mut t, 8.0);
        film.go(&mut t, z, 1, 0.6);
        println!("   out: {:?}", order(&mut t.sc, Thing::Item(i), To::Hand(1)));
        film.wait(&mut t, 8.0);
        film.go(&mut t, z, 1, 0.6);
        tell(&mut t, n);
    }
    for (n, what, other) in [("swap_axe", "Hand axe", ""), ("swap_toolbox", "Toolbox", ""), ("swap_two", "Water bottle", "Hand axe")] {
        if !wants(n) { continue }
        let i = with(&mut t, what);
        if !other.is_empty() {
            let j = lay(&mut t, other, 0.7, 0.2, 0.0);
            order(&mut t.sc, Thing::Item(j), To::Hand(0)).ok();
            t.go(z, None, 1, 4.0);
        }
        let mut film = Film::new(n);
        film.item = Some(i);
        film.go(&mut t, z, 1, 0.3);
        swap_it(&mut t.sc);
        film.go(&mut t, z, 1, 1.6);
        tell(&mut t, n);
    }
    if wants("search") {
        let i = with(&mut t, "Backpack");
        let mut film = Film::new("search");
        film.item = Some(i);
        println!("   search {:?}", search(&mut t.sc));
        film.wait(&mut t, 25.0);
        tell(&mut t, "search");
    }
    // ---- the front door of a house: at every pace, out again, with full hands, asked for by key
    if !wants("door") { return }
    crate::towns::load(&|_| ());
    let Some(w) = crate::towns::get() else { return };
    let s = w.solids.iter().filter(|s| s.inner.is_some()).nth(7).unwrap();
    let m = crate::inside::make(s.k).unwrap();
    let (nr, g) = m.plan.gates.iter().enumerate().find(|g| g.1.outer).unwrap();
    let mid = g.hinge + g.along * 0.44;
    let at = |q: Vec2| crate::world::to_local2(s.at) + s.turn(q);
    let to = s.turn(Vec2::Y);
    println!("RESULT house {} gates {} hinge {:?} along {:?} away {:?}", s.k, m.plan.gates.len(), g.hinge, g.along, g.away);
    for (n, gait, out, what) in [("door_walk", 0usize, false, ""), ("door_jog", 1, false, ""), ("door_run", 2, false, ""), ("door_out", 1, true, ""), ("door_full", 1, false, "Crate"), ("door_key", 1, false, ""), ("door_slant", 1, false, "")] {
        if !wants(n) { continue }
        fresh(&mut t);
        let mut film = Film::new(n);
        crate::inside::set_leaf((s.k, nr as u16), crate::inside::Leaf::default());
        let slant = if n == "door_slant" { Vec2::new(0.5, 0.0) } else { z };
        let start = if out { at(mid + Vec2::Y * 2.2) } else { at(mid - Vec2::Y * 3.4 + slant) };
        let way = if out { -to } else { to };
        t.spot = start;
        t.sc.place_world_high(start, way.x.atan2(way.y), s.floor());
        if !what.is_empty() {
            let (kind, shape, tint) = goods::ware(what).unwrap();
            t.sc.stage.items.push(Item::new(kind, shape, Vec3::ZERO, tint));
            let i = t.sc.stage.items.len() - 1;
            put_back(&mut t.sc, i, &[0, 1]);
            film.item = Some(i);
        }
        t.go(z, None, 1, 0.5);
        t.pops.clear();
        if n == "door_key" {
            // up to it, a stop, then the use key
            for _ in 0..300 {
                let q = s.mine(crate::world::to_abs2(t.sc.place));
                if q.y > -s.half.y - 0.75 { break }
                film.go(&mut t, to * 0.5, 0, 1.0 / 60.0);
            }
            film.go(&mut t, z, 1, 0.8);
            println!("   the hint before the door: {:?}, near {:?}", hint(&t.sc), t.sc.act.near);
            use_it(&mut t.sc, None);
            film.go(&mut t, z, 1, 3.0);
            tell(&mut t, n);
            continue;
        }
        let mut done = 0.0;
        for _ in 0..420 {
            let q = s.mine(crate::world::to_abs2(t.sc.place));
            let aim = if out { mid - Vec2::Y * 2.5 } else if q.y < -s.half.y - 0.3 { mid - Vec2::Y * 0.2 } else { mid + Vec2::Y * 1.8 };
            let there = if out { q.y < -s.half.y - 1.6 } else { q.y > -s.half.y + 1.1 };
            if there { break }
            film.go(&mut t, s.turn((aim - q).normalize_or_zero()), gait, 1.0 / 60.0);
            done += 1.0 / 60.0;
        }
        film.go(&mut t, z, 1, 1.5);
        let l = crate::inside::leaf((s.k, nr as u16));
        println!("   {n}: through after {done:.1} s, the door stands at {:.0} degrees", l.angle.to_degrees());
        film.go(&mut t, z, 1, 4.0);
        let l = crate::inside::leaf((s.k, nr as u16));
        println!("   and 4 s later at {:.0}", l.angle.to_degrees());
        tell(&mut t, n);
    }
    t.spot = flat;
}
