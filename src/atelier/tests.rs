use super::*;

// a square of cloth n by n points, `size` metres, lying level at `at`
fn square(n: usize, size: f32, at: Vec3) -> Cloth {
    let (pos, tris, uv) = pieces::grid(n, n, false, |i, j| Vec2::new(i as f32, j as f32) * (size / (n - 1) as f32), |i, j| at + Vec3::new(i as f32 / (n - 1) as f32 - 0.5, 0.0, j as f32 / (n - 1) as f32 - 0.5) * size);
    Cloth::new(pos, tris, uv)
}
fn card() -> (wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).expect("a graphics card");
    pollster::block_on(adapter.request_device(&Default::default())).expect("device")
}
// `pictures` of it, then where the points are and how fast they go
fn run(c: &Cloth, f: &Fabric, body: &Body, pictures: usize) -> (Vec<Vec3>, Vec<Vec3>) {
    let (dv, q) = card();
    let mut sim = gpu::Sim::new(&dv, &q, c, f, &dress::Mesh::plain(c, f), body.now.len());
    let held: Vec<Vec3> = c.pins.iter().map(|p| p.1).collect();
    for _ in 0..pictures {
        sim.step(&dv, &q, 1.0 / 60.0, f, body, &Around::default(), &held);
    }
    sim.read(&dv, &q)
}
fn ball(r: f32) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let (rows, round) = (25, 48);
    let mut p = vec![];
    for j in 0..rows {
        let v = std::f32::consts::PI * j as f32 / (rows - 1) as f32;
        for i in 0..round {
            let a = std::f32::consts::TAU * i as f32 / round as f32;
            p.push(Vec3::new(v.sin() * a.sin(), v.cos(), v.sin() * a.cos()) * r);
        }
    }
    let mut t = vec![];
    for j in 0..rows as u32 - 1 {
        for i in 0..round as u32 {
            let k = |i: u32, j: u32| j * round as u32 + i % round as u32;
            for tri in [[k(i, j), k(i, j + 1), k(i + 1, j)], [k(i + 1, j), k(i, j + 1), k(i + 1, j + 1)]] {
                let [a, b, c] = tri.map(|v| p[v as usize]);
                if (b - a).cross(c - a).length() > 1e-7 {
                    t.push(tri);
                }
            }
        }
    }
    (p, t)
}
// along the threads only: on the bias cloth gives, as it should
fn worst_stretch(c: &Cloth, pos: &[Vec3]) -> f32 {
    c.tris.iter().zip(&c.uv).flat_map(|(t, u)| (0..3).filter_map(move |k| {
        let d = u[(k + 1) % 3] - u[k];
        (d.x.abs() < 1e-6 || d.y.abs() < 1e-6).then(|| pos[t[k] as usize].distance(pos[t[(k + 1) % 3] as usize]) / d.length())
    })).fold(0.0, f32::max)
}
const NOTHING: Body = Body { was: &[], now: &[], tris: &[] };

#[test]
fn hung_cloth_does_not_stretch_away_or_blow_up() {
    let mut c = square(31, 0.6, Vec3::new(0.0, 1.5, 0.0));
    for i in 0..31 {
        c.pin(i, c.pos[i as usize]);
    }
    let (pos, vel) = run(&c, &FABRICS[1], &NOTHING, 480);
    assert!(pos.iter().all(|p| p.is_finite()));
    assert!(worst_stretch(&c, &pos) < 1.1, "stretched {}", worst_stretch(&c, &pos));
    assert!(pos.iter().any(|p| p.y < 1.0), "did not fall");
    // and it has come to rest
    let fast = vel.iter().map(|v| v.length()).fold(0.0, f32::max);
    assert!(fast < 0.35, "still moving at {fast}");
}
#[test]
fn a_sheet_on_a_ball_stays_outside_it() {
    let (p, t) = ball(0.2);
    let p: Vec<Vec3> = p.iter().map(|p| *p + Vec3::Y * 0.6).collect();
    let body = Body { was: &p, now: &p, tris: &t };
    for f in &FABRICS {
        let c = square(41, 0.8, Vec3::new(0.0, 0.83, 0.0));
        let (pos, _) = run(&c, f, &body, 150);
        let mut long: Vec<f32> = c.tris.iter().zip(&c.uv).flat_map(|(t, u)| (0..3).filter_map(|k| {
            let d = u[(k + 1) % 3] - u[k];
            (d.x.abs() < 1e-6 || d.y.abs() < 1e-6).then(|| pos[t[k] as usize].distance(pos[t[(k + 1) % 3] as usize]) / d.length())
        }).collect::<Vec<_>>()).collect();
        long.sort_by(f32::total_cmp);
        let inside = pos.iter().map(|q| 0.2 - q.distance(Vec3::Y * 0.6)).fold(f32::MIN, f32::max);
        assert!(inside < 0.004, "{}: {inside} m inside", f.name);
        // (one thread caught in a fold may give more, the cloth as a whole does not)
        assert!(long[long.len() * 99 / 100] < 1.15, "{}: stretched {}", f.name, long[long.len() * 99 / 100]);
        assert!(pos.iter().any(|p| p.y < 0.5), "{}: does not drape", f.name);
    }
}
#[test]
fn a_fold_does_not_pass_through_itself() {
    // a strip bent over on itself, the upper half let fall on the lower, which lies on the floor
    let (nx, ny) = (11, 41);
    let (pos, tris, uv) = pieces::grid(nx, ny, false, |i, j| Vec2::new(i as f32, j as f32) * 0.01, |i, j| {
        let d = j as f32 * 0.01;
        let x = i as f32 * 0.01;
        if d <= 0.2 {
            Vec3::new(x, 0.005, d)
        } else {
            Vec3::new(x, 0.017, 0.4 - d)
        }
    });
    let c = Cloth::new(pos, tris, uv);
    let (pos, _) = run(&c, &FABRICS[0], &NOTHING, 90);
    // what was on top still is
    for j in 32..ny {
        for i in 1..nx - 1 {
            let (top, under) = (pos[j * nx + i], pos[(ny - 1 - j) * nx + i]);
            assert!(top.y > under.y + 0.002, "row {j}: {} under {}", top.y, under.y);
        }
    }
}
#[test]
fn a_body_that_moves_far_at_once_does_not_overflow() {
    // as many triangles as a person has, a long way in one picture
    let (p, t) = ball(0.4);
    let tris: Vec<[u32; 3]> = (0..12).flat_map(|_| t.iter().copied()).collect();
    let was: Vec<Vec3> = p.iter().map(|p| *p + Vec3::Y * 0.6).collect();
    let now: Vec<Vec3> = was.iter().map(|p| *p + Vec3::new(0.35, 0.35, 0.35)).collect();
    let c = square(11, 0.3, Vec3::new(0.0, 1.5, 0.0));
    let (pos, _) = run(&c, &FABRICS[1], &Body { was: &was, now: &now, tris: &tris }, 2);
    assert!(pos.iter().all(|p| p.is_finite()));
}
// cargo test --release how_long_it_takes -- --ignored --nocapture
#[test]
#[ignore]
fn how_long_it_takes() {
    let (p, t) = ball(0.2);
    let p: Vec<Vec3> = p.iter().map(|p| *p + Vec3::Y * 0.6).collect();
    let body = Body { was: &p, now: &p, tris: &t };
    let (dv, q) = card();
    for n in [53, 61] {
        let c = square(n, 1.3, Vec3::new(0.0, 0.83, 0.0));
        let mut sim = gpu::Sim::new(&dv, &q, &c, &FABRICS[1], &dress::Mesh::plain(&c, &FABRICS[1]), p.len());
        let t0 = std::time::Instant::now();
        for _ in 0..300 {
            sim.step(&dv, &q, 1.0 / 60.0, &FABRICS[1], &body, &Around::default(), &[]);
            dv.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        }
        println!("{} points: {:.2} ms a picture, the card and waiting for it", n * n, t0.elapsed().as_secs_f64() * 1000.0 / 300.0);
    }
}
// two halves of a strip with a crease between them, held at one end in the air: it folds the way it was ironed, and not through itself
#[test]
fn a_crease_folds_the_way_it_was_ironed() {
    for by in [90.0f32, -90.0, 150.0] {
        let (nx, ny) = (13, 5);
        let (pos, tris, uv) = pieces::grid(nx, ny, false, |i, j| Vec2::new(i as f32, j as f32) * 0.01, |i, j| Vec3::new(i as f32 * 0.01, 1.0 + j as f32 * 0.01, 0.0002 * (i * j % 3) as f32));
        let mut c = Cloth::new(pos, tris, uv);
        c.press(&(0..ny as u32).map(|j| j * nx as u32 + 6).collect::<Vec<_>>(), by);
        for j in 0..ny as u32 {
            for i in 0..2 {
                c.pin(j * nx as u32 + i, c.pos[(j * nx as u32 + i) as usize]);
            }
        }
        let (pos, _) = run(&c, &FABRICS[1], &NOTHING, 240);
        let at = |i: usize| pos[2 * nx + i];
        let (a, b) = ((at(6) - at(5)).normalize(), (at(7) - at(6)).normalize());
        // (seen from +z, outwards: a crease outwards goes back from there)
        let is = a.cross(b).y.atan2(a.dot(b)).to_degrees();
        assert!((is - by).abs() < 35.0, "folded by {is}, ironed for {by}");
    }
}
// a pocket is held all round, its opening is free; what is written is read back
#[test]
fn a_pocket_is_sewn_down_and_everything_is_kept_in_the_file() {
    let text = "pattern 1\nfabric denim\npiece layer 1\n  0.0 0.0 trim zip\n  0.4 0.0\n  0.4 0.5\n  0.0 0.5\n  look wool 102030 405060 tartan 0.0500 45.0\n  line 0.20000 0.00000 0.20000 0.50000 -60.0\n  button 0.05000 0.40000 0.0150 ffffff\n  held 0.10000 0.10000 12 0.0100 0.0200 0.0300\npiece layer 1\n  0.1 0.35\n  0.1 0.2 down trim stitch\n  0.25 0.2 down trim stitch\n  0.25 0.35 trim double\n";
    let p = pattern::Pattern::read(text).unwrap();
    assert_eq!(pattern::Pattern::read(&p.text()), Some(p.clone()));
    let (cuts, same, _) = p.cut_all();
    assert!(cuts.iter().all(|c| c.is_ok()));
    let (a, b) = (cuts[0].as_ref().unwrap(), cuts[1].as_ref().unwrap());
    assert!(same.len() > 12);
    for [(i, x), (j, y)] in &same {
        assert_eq!((*i, *j), (1, 0));
        assert!(b.flat[*x as usize].distance(a.flat[*y as usize]) < 0.008);
        assert!(b.along[1].contains(x) || b.along[2].contains(x));
    }
    let mesh = dress::Mesh::new(&p, &cuts, &|i, k| k + if i == 0 { 0 } else { a.flat.len() as u32 }, true);
    let n = (a.flat.len() + b.flat.len()) as u32;
    assert!(mesh.spots.iter().all(|s| s.v.iter().all(|v| *v < n) && s.off.iter().chain(&s.out).all(|x| x.is_finite())));
    assert!(mesh.ix.iter().all(|i| (*i as usize) < mesh.spots.len()) && mesh.paint.len() == mesh.spots.len());
}

// DESIGNS="a.txt;b.txt" cargo test --release sewn_again -- --ignored --nocapture: designs that somebody sewed by hand, their seams taken out:
// how many of them does the board find by itself?
#[test]
#[ignore]
fn sewn_again() {
    for f in std::env::var("DESIGNS").unwrap_or_default().split(';').filter(|f| !f.is_empty()) {
        let was = pattern::Pattern::read(&std::fs::read_to_string(f).unwrap()).unwrap();
        let mut p = pattern::Pattern { seams: vec![], ..was.clone() };
        let there = board::somebody();
        let n = p.close(&there);
        let key = |p: &pattern::Pattern, s: &pattern::Seam| {
            let mid = |r: &pattern::Run| { let l = p.edges(r); let q = p.pieces[r.piece].edge(l[l.len() / 2]).at(if l.len() % 2 == 1 { 0.5 } else { 0.0 }); (r.piece, (q * 50.0).round().as_ivec2().to_array()) };
            let (a, b) = (mid(&s.a), mid(&s.b));
            (a.min(b), a.max(b))
        };
        let (old, new): (Vec<_>, Vec<_>) = (was.all().iter().map(|s| key(&was, s)).collect(), p.all().iter().map(|s| key(&p, s)).collect());
        println!("{f}: {} by hand, {n} found, {} of them the same", old.len(), new.iter().filter(|k| old.contains(k)).count());
        old.iter().filter(|k| !new.contains(k)).for_each(|k| println!("   missed {k:?}"));
        new.iter().filter(|k| !old.contains(k)).for_each(|k| println!("   other  {k:?}"));
    }
}
// CHANGE="from.txt to.txt hem:x,y rib:x,y collar:x,y ease:piece,share" cargo test --release changed_design -- --ignored: a design with its openings
// finished at the free edge nearest to a place on the board, or pieces cut wider: to look at them with `creator still --pattern to.txt`
#[test]
#[ignore]
fn changed_design() {
    let l = std::env::var("CHANGE").unwrap();
    let w: Vec<&str> = l.split_whitespace().collect();
    let mut p = pattern::Pattern::read(&std::fs::read_to_string(w[0]).unwrap()).unwrap();
    for c in &w[2..] {
        let (what, n) = c.split_once(':').unwrap();
        let n: Vec<f32> = n.split(',').map(|x| x.parse().unwrap()).collect();
        if what == "ease" {
            p.pieces[n[0] as usize].ease = n[1];
            continue;
        }
        let q = Vec2::new(n[0], n[1]);
        let (i, e, far) = (0..p.pieces.len()).flat_map(|i| (0..p.pieces[i].count()).map(move |e| (i, e))).filter(|(i, e)| p.seam_at(*i, *e).is_none()).map(|(i, e)| (i, e, p.pieces[i].edge(e).near(q).1)).min_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
        let how = match what { "hem" => tailor::Finish::Hem, "rib" => tailor::Finish::Rib, _ => tailor::Finish::Collar };
        println!("{what} at piece {i}, edge {e} ({far:.3} away), opening {:?}: {:?}", p.opening(i, e), p.finish(i, e, how, true));
    }
    p.cut().0.iter().enumerate().filter_map(|(i, c)| Some((i, c.as_ref().err()?))).for_each(|c| println!("cannot be cut: {c:?}"));
    std::fs::write(w[1], p.text()).unwrap();
}
#[test]
fn a_long_edge_on_a_very_short_one_does_not_crowd() {
    let mut p = pattern::Pattern::new();
    p.pieces.push(pattern::Piece::square(Vec2::new(-0.2, 1.0), Vec2::new(0.2, 1.01)));
    p.pieces.push(pattern::Piece::square(Vec2::new(-0.2, 0.5), Vec2::new(0.2, 0.9)));
    let short = (0..4).find(|e| p.pieces[0].edge(*e).long() < 0.02).unwrap();
    let k = p.sew(p.run(0, short), p.run(1, 0)).unwrap();
    assert!(p.share(&p.seams[k]) < 0.05);
    let (cuts, same) = p.cut();
    for c in &cuts {
        let c = c.as_ref().unwrap();
        let mut at = vec![0; c.flat.len()];
        c.tris.iter().flatten().for_each(|i| at[*i as usize] += 1);
        assert!(*at.iter().max().unwrap() < 24, "{at:?}");
    }
    assert!(same.len() >= 2);
}
