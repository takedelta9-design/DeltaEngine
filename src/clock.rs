// What drawing the person costs: GPU milliseconds of every part of the frame, at the distance they are played at and close by.
use glam::Vec3;
pub fn run(r: &crate::Renderer, sc: &mut crate::creator::Scene, st: &crate::studio::Studio, t: f32, max_d: f32) {
    for (name, dist, fov) in [("played at 3.6 m", 3.6f32, 60.0f32), ("head at 0.75 m", 0.75, 30.0)] {
        r.params.borrow_mut().set("fov", fov);
        let at = if dist > 2.0 { sc.world_hips() + Vec3::Y * 0.3 } else { sc.world_head() + Vec3::Y * 0.075 };
        let eye = at + Vec3::new(0.34, 0.1, 0.94).normalize() * dist;
        let cam = crate::Cam { pos: eye, fwd: (at - eye).normalize() };
        let go = |n: usize, t0: f32| {
            for i in 0..n {
                r.frame_with(&cam, t + t0 + i as f32 / 60.0, true, true, max_d, false, Some((&*sc, st)));
            }
        };
        go(40, 0.0);
        r.prof.on.set(true);
        r.prof.sums.borrow_mut().clear();
        go(120, 1.0);
        r.prof.on.set(false);
        let s = r.prof.sums.take();
        let all: f64 = s.iter().map(|x| x.1).sum::<f64>() / 120.0;
        println!("{name}: whole frame {all:.2} ms; {}", s.iter().map(|x| format!("{} {:.2}", x.0, x.1 / 120.0)).collect::<Vec<_>>().join(", "));
    }
}
