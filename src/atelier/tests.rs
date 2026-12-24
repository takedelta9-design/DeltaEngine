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
    let mut sim = gpu::Sim::new(&dv, c, f, body.now.len());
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
        let mut sim = gpu::Sim::new(&dv, &c, &FABRICS[1], p.len());
        let t0 = std::time::Instant::now();
        for _ in 0..300 {
            sim.step(&dv, &q, 1.0 / 60.0, &FABRICS[1], &body, &Around::default(), &[]);
            dv.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        }
        println!("{} points: {:.2} ms a picture, the card and waiting for it", n * n, t0.elapsed().as_secs_f64() * 1000.0 / 300.0);
    }
}
