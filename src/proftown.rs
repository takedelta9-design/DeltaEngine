// `treeworld proftown`: what a picture of the largest town costs, seen from above with its people, without a window. The player stands before a house
// near the middle, walks, and stands there at night; the sun goes on twice a second as in the game. WORLD=worlds/<seed>, --w --h --scale.
// Nothing is saved and nobody hears anything. Behind the table: is the picture the same as with everything drawn anew (CHECK=0 leaves it out).
use super::*;

pub fn run(r: &Renderer, start: Params) {
    let (Some(b), Some(w)) = (towns::people(), towns::get()) else { return println!("this world has no towns") };
    let place = (0..b.places.len()).filter(|p| b.places[*p].to > worldsim::people::book::TODAY).max_by_key(|p| b.places[*p].pop).unwrap();
    let mid = glam::DVec2::new(b.places[place].at.0 as f64, b.places[place].at.1 as f64);
    let s = w.solids.iter().filter(|s| s.inner.is_some()).min_by(|a, b| towns::off(a.at, mid).length().total_cmp(&towns::off(b.at, mid).length())).unwrap();
    let door = paths::door(inside::make(s.k).unwrap(), s.inner.unwrap().half).unwrap().1;
    let at = world::to_local2(s.at + s.turn(door * 1.3).as_dvec2());
    let Some((mut sc, st)) = creator::Scene::new_world(r.gpu.clone(), r.rw, r.rh, None) else { return println!("no player") };
    sc.place_world(at, 0.0);
    println!("{} with {} people at {:.0} {:.0}; {} x {} drawn at {} x {}, rays {}, FSR {}", b.places[place].name, b.places[place].pop, s.at.x, s.at.y, r.w, r.h, r.rw, r.rh, r.rays.on, r.taa.fsr_on());
    let (mut npcs, mut wild, mut folk) = (npc::NpcManager::default(), wild::Wild::default(), folk::Folk::default());
    folk.clock = 12.4;
    let mut above = above::Above::new(true);
    let mut focus = sc.world_hips() + Vec3::Y * 0.42;
    let (mut time, mut p) = (3.0f32, start);
    p.set("fov", above::FOV);
    const DT: f32 = 1.0 / 60.0;
    let mut n = 0u32;
    let mut one = |walk: glam::Vec2, npcs: &mut npc::NpcManager, folk: &mut folk::Folk| {
        if n % 30 == 0 {
            let (e, a) = folk::sun(folk.hour());
            p.set("sun_elev", e);
            p.set("sun_azim", a);
        }
        n += 1;
        time += DT;
        r.set_params(&p);
        r.sun.set(p.sun_dir());
        let near = above.as_near(focus);
        above.step(focus, false, DT);
        sc.world_guard(false);
        sc.set_world_steer(walk, None, 1, above.sight(sc.world_head(), sc.world_facing()));
        folk.tick(npcs, &mut sc, &st, DT, true);
        let _ = npcs.step_all(&mut sc, &st, near, DT);
        focus = focus.lerp(sc.world_hips() + Vec3::Y * 0.42, 1.0 - (-DT * 16.0).exp());
        let cam = Cam { pos: above.eye(focus), fwd: above.fwd() };
        r.focus.set(Some(world::to_abs2(sc.place)));
        r.cut.set(above.cut(sc.world_hips(), sc.act.ground(), cam.pos));
        *r.moved.borrow_mut() = (sc.stage.taken.clone(), sc.stage.grown_now());
        let people: Vec<Vec3> = npcs.npcs.iter().map(|n| Vec3::new(n.scene.place.x, cam.pos.y, n.scene.place.y)).collect();
        wild.step(r, cam.pos, cam.fwd, &people, DT);
        r.frame_with_npcs(&cam, time, true, true, 1500000.0, false, Some((&sc, &st)), Some(npcs), DT);
        cam
    };
    // the town comes to life
    let t0 = Instant::now();
    while t0.elapsed().as_secs() < 25 {
        one(glam::Vec2::ZERO, &mut npcs, &mut folk);
    }
    let walk = glam::Vec2::new(0.7, 0.7);
    let (mut table, mut order, mut flow, mut last): (Vec<Vec<(&str, f64)>>, Vec<&str>, Vec<(f32, f32, f32, usize)>, _) = (vec![], vec![], vec![], None);
    let looks = [("noon, standing", 12.4, false), ("noon, walking", 12.4, true), ("night, standing", 23.0, false)];
    for (_, hour, go) in looks {
        folk.clock = hour;
        let go = if go { walk } else { glam::Vec2::ZERO };
        let t0 = Instant::now();
        while t0.elapsed().as_secs() < 12 {
            one(glam::Vec2::ZERO, &mut npcs, &mut folk);
        }
        // part by part
        const N: usize = 240;
        r.set_live(true);
        for i in 0..N + 20 {
            if i == 20 {
                *r.prof.live.borrow_mut() = Default::default();
            }
            r.prof.arm(&r.gpu, true, true, DT);
            one(go, &mut npcs, &mut folk);
        }
        r.prof.arm(&r.gpu, false, true, DT);
        let t: Vec<_> = r.prof.live.borrow().parts.iter().map(|x| (x.name, x.sum / x.n.max(1) as f64)).collect();
        t.iter().for_each(|k| if !order.contains(&k.0) { order.push(k.0) });
        table.push(t);
        // and without the marks
        let mut ms = vec![];
        for i in 0..N + 20 {
            let t = Instant::now();
            last = Some(one(-go, &mut npcs, &mut folk));
            if i >= 20 {
                ms.push(t.elapsed().as_secs_f32() * 1000.0);
            }
        }
        r.set_live(false);
        let mean = ms.iter().sum::<f32>() / ms.len() as f32;
        ms.sort_by(f32::total_cmp);
        flow.push((mean, ms[ms.len() * 99 / 100], ms[ms.len() - 1], npcs.npcs.len()));
    }
    println!("\nms of the graphics card for each part");
    let row = |name: &str, v: Vec<String>| println!("{name:<26}{}", v.iter().map(|s| format!("{s:>18}")).collect::<String>());
    row("", looks.iter().map(|l| l.0.to_string()).collect());
    let of = |t: &Vec<(&str, f64)>, k: &str| t.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1);
    order.sort_by(|a, b| of(&table[0], b).total_cmp(&of(&table[0], a)));
    for k in &order {
        row(k, table.iter().map(|t| format!("{:.2}", of(t, k))).collect());
    }
    row("the card works", table.iter().map(|t| format!("{:.2}", t.iter().filter(|x| x.0 != prof::IDLE_GAP).map(|x| x.1).sum::<f64>())).collect());
    row("a frame, mean", flow.iter().map(|f| format!("{:.1} ({:.0} fps)", f.0, 1000.0 / f.0)).collect());
    row("slowest 1 %, worst", flow.iter().map(|f| format!("{:.1}, {:.1}", f.1, f.2)).collect());
    row("people", flow.iter().map(|f| f.3.to_string()).collect());
    //<check
    if std::env::var("CHECK").is_ok_and(|v| v == "0") {
        return;
    }
    // nobody about, noon again: the same pictures as the game makes them, and with every grass cell looked at and every map drawn anew
    let cam = last.unwrap();
    (|| { let (e, a) = folk::sun(12.4); p.set("sun_elev", e); p.set("sun_azim", a) })();
    r.set_params(&p);
    r.sun.set(p.sun_dir());
    let picture = |all: bool| {
        blades::ALL.store(all, std::sync::atomic::Ordering::Relaxed);
        r.force_shadow.set(all);
        for k in 0..64 {
            // comes from the side, so that maps kept too long would show
            let c = Cam { pos: cam.pos + Vec3::new(1.0, 0.0, -1.0) * (0.05 * (40 - k.min(40)) as f32), fwd: cam.fwd };
            r.frame_with_npcs(&c, 500.0 + k as f32 / 60.0, true, true, 1500000.0, k == 63, None, None, DT);
        }
        r.frame_pixels()
    };
    let _ = picture(false);
    let (a, b, c) = (picture(false), picture(true), picture(false));
    let far = |a: &[u8], b: &[u8]| {
        let d: Vec<u8> = a.chunks(4).zip(b.chunks(4)).map(|(a, b)| (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap()).collect();
        format!("on average {:.3} of 255, {:.3} % of the pixels by more than 16", d.iter().map(|d| *d as f64).sum::<f64>() / d.len() as f64, d.iter().filter(|d| **d > 16).count() as f64 * 100.0 / d.len() as f64)
    };
    println!("\nthe picture against everything drawn anew: {}\nagainst itself, a second time:             {}", far(&a, &b), far(&a, &c));
    //>
}
