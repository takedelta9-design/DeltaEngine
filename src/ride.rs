// What somebody who plays can steer in place of their person: a thing they sit in. Only what the player and the camera have to do with it is
// here. Whoever moves it (cars: drive.rs) puts it into `Seat::ride`, reads `asks` and takes `pressed`, and writes down where it has got to; to
// get out it is taken away again (`Seat::behind`). Each of the two players has a place for one.
use super::*;
use glam::{Quat, Vec2};
use seat::{Press, Wish};

const REST: f32 = 1.4; // seconds that a look round lasts before the camera goes back behind it

#[allow(dead_code)] // (until there are cars)
pub struct Ride {
    pub which: usize,        // one of theirs, for those who move it
    pub asks: Wish,          // the wheel and the pedals now (Wish::wheel, Wish::gas), and the rest
    pub pressed: Vec<Press>, // the keys that came since they were last taken out
    pub at: Vec3,            // the middle of it, on the ground, from world::org like everything near
    pub turn: Quat,          // it goes along its Z
    pub vel: Vec3,           // m/s
    pub half: Vec3,          // half of how wide, high and long it is
    felt: Vec3,              // `vel`, evened out: what the camera goes by
    yaw: f32,                // where the camera was turned to; elsewhere now, it was the player who looked
    looks: f32,              // so long they still look round; below 0, how far the camera has set out to go back
}
#[allow(dead_code)]
impl Ride {
    pub fn new(which: usize, at: Vec3, turn: Quat, half: Vec3) -> Ride {
        Ride { which, asks: Wish::default(), pressed: vec![], at, turn, vel: Vec3::ZERO, half, felt: Vec3::ZERO, yaw: f32::NAN, looks: -1.0 }
    }
    pub fn fast(&self) -> f32 {
        self.felt.length()
    }
    // The middle of the picture. From above it is ahead of it, as far as it gets in a moment, so that they see where they are driving
    pub fn middle(&self, over: bool, far: f32) -> Vec3 {
        let on = if over { (self.felt * 0.45).clamp_length_max(far * 0.28) } else { Vec3::ZERO };
        self.at + Vec3::Y * (self.half.y * 2.0 + 0.15) + Vec3::new(on.x, 0.0, on.z)
    }
    // how far behind it the camera stands. set: how far they have it from their person
    pub fn back(&self, set: f32) -> f32 {
        self.half.z * 2.0 + set * 0.75 + (self.fast() * 0.06).min(2.2)
    }
    // The camera swings behind it, the sooner the faster it goes, and looks where it slides to; not while they look round themselves. Standing
    // or going backwards it stays as it is. Gives the new yaw (as Seat::yaw)
    pub fn step(&mut self, yaw: f32, dt: f32) -> f32 {
        if !self.yaw.is_nan() && (yaw - self.yaw).abs() > 1e-4 {
            self.looks = REST;
        }
        self.looks = (self.looks - dt).max(-1.0);
        self.felt += (self.vel - self.felt) * (1.0 - (-dt * 3.0).exp());
        self.yaw = yaw;
        let ahead = self.turn * Vec3::Z;
        let pace = self.vel.dot(ahead);
        if self.looks < 0.0 && pace > 0.0 {
            let way = Vec2::new(ahead.x, ahead.z).normalize_or(Vec2::Y) + Vec2::new(self.vel.x, self.vel.z).normalize_or_zero() * (pace / 20.0).min(0.6);
            let by = (way.y.atan2(way.x) - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            self.yaw += by * (1.0 - (dt * self.looks * (pace * 0.35).min(3.5)).exp());
        }
        self.yaw
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // It drives off, round a long bend at 100 km/h, stops and goes back a little: the camera stays behind it, never jolts, and lets them look round
    #[test]
    fn the_camera_goes_behind_what_they_drive() {
        const DT: f32 = 1.0 / 60.0;
        for over in [false, true] {
            let mut me = seat::Seat::new(0, above::Above::new(over));
            let mut r = Ride::new(0, Vec3::new(0.0, 500.0, 0.0), Quat::IDENTITY, Vec3::new(0.9, 0.7, 2.2));
            (me.yaw, me.focus) = (1.2, r.at);
            r.at.y = world::land(0.0, 0.0).0.max(0.0) + 40.0; // (over whatever land lies there)
            me.ride = Some(r);
            let (mut heading, mut pace, mut last, mut most, mut off) = (0.0f32, 0.0f32, None::<(Vec3, Vec3)>, 0.0f32, 0.0f32);
            for i in 0..60 * 24 {
                let t = i as f32 * DT;
                let (to, bend) = match t { t if t < 8.0 => (28.0, 0.0), t if t < 14.0 => (28.0, 0.45), t if t < 20.0 => (0.0, 0.0), _ => (-3.0, 0.0) };
                pace += (to - pace).clamp(-8.0 * DT, 5.0 * DT);
                heading += bend * (pace / 28.0) * DT;
                let r = me.ride.as_mut().unwrap();
                r.turn = Quat::from_rotation_y(heading);
                r.vel = r.turn * Vec3::Z * pace;
                r.at += r.vel * DT;
                me.follow(DT);
                let cam = me.see(None, DT);
                let r = me.ride.as_ref().unwrap();
                let rel = cam.pos - r.at;
                // between two pictures the car stays where it is on the screen
                if let Some((was, vel)) = last.filter(|_| t > 0.5) {
                    most = most.max(((rel - was) - vel).length() / DT / DT);
                }
                last = Some((rel, last.map_or(Vec3::ZERO, |l| rel - l.0)));
                if !over && t > 5.0 && t < 20.0 {
                    let d = cam.fwd.normalize().dot((r.turn * Vec3::Z).normalize());
                    off = off.max(d.clamp(-1.0, 1.0).acos().to_degrees());
                }
                assert!((3.0..70.0).contains(&rel.length()), "{t:.1} s: {rel}");
            }
            println!("RESULT from above {over}: the camera is jolted by {most:.0} m/s2 at most, and looks {off:.0} degrees past the way it goes");
            assert!(most < 30.0 && off < 35.0, "{most} {off}");
            // they look to the side while it goes on: for a moment that stays
            let r = me.ride.as_mut().unwrap();
            r.vel = r.turn * Vec3::Z * 20.0;
            if !over {
                me.yaw += 1.0;
                let was = me.yaw;
                (0..60).for_each(|_| me.follow(DT));
                assert!((me.yaw - was).abs() < 1e-3);
                (0..240).for_each(|_| me.follow(DT));
                assert!((me.yaw - was).abs() > 0.8, "{} {was}", me.yaw);
            }
        }
    }
}
