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
    pub asks: Wish,          // the wheel, the pedals and the handbrake now (Wish::wheel, gas, hand), and the rest
    pub pressed: Vec<Press>, // the keys that came since they were last taken out
    pub at: Vec3,            // the middle of it, on the ground, from world::org like everything near
    pub turn: Quat,          // it goes along its Z
    pub vel: Vec3,           // m/s
    pub half: Vec3,          // half of how wide, high and long it is
    pub eye: Option<Vec3>,   // for the view from the seat: where the camera stands in it, from `at` and turned with it (before their face, not in it)
    pub inside: bool,        // they look from there (C, or the right stick pressed)
    pub two: bool,           // the picture has two halves: a little more of the road in each
    felt: Vec3,              // `vel`, evened out: what the camera goes by
    yaw: f32,                // where the camera was turned to; elsewhere now, it was the player who looked
    looks: f32,              // so long they still look round; below 0, how far the camera has set out to go back
    aback: f32,              // so long it has been going backwards
    faced: Vec2,             // where it was turned to a picture ago
}
#[allow(dead_code)]
impl Ride {
    pub fn new(which: usize, at: Vec3, turn: Quat, half: Vec3) -> Ride {
        Ride { which, asks: Wish::default(), pressed: vec![], at, turn, vel: Vec3::ZERO, half, eye: None, inside: false, two: false, felt: Vec3::ZERO, yaw: f32::NAN, looks: -1.0, aback: 0.0, faced: Vec2::ZERO }
    }
    pub fn fast(&self) -> f32 {
        self.felt.length()
    }
    // how wide the view is, in degrees: a fifth more at 30 m/s
    pub fn fov(&self, set: f32) -> f32 {
        set * (1.0 + 0.2 * (self.fast() / 30.0).min(1.0))
    }
    // where the camera is while they look from their seat
    pub fn seated(&self) -> Option<Vec3> {
        self.eye.filter(|_| self.inside).map(|e| self.at + self.turn * e)
    }
    // The middle of the picture. From above it is ahead of it, as far as it gets in a moment, so that they see where they are driving
    pub fn middle(&self, over: bool, far: f32) -> Vec3 {
        // (it comes to its limit softly: at a hard stop the whole picture would jerk)
        let most = far * 0.28;
        let on = if over { self.felt.normalize_or_zero() * most * (self.fast() * 0.45 / most).tanh() } else { Vec3::ZERO };
        self.at + Vec3::Y * (self.half.y * 2.0 + 0.15) + Vec3::new(on.x, 0.0, on.z)
    }
    // how far behind it the camera stands. set: how far they have it from their person
    pub fn back(&self, set: f32) -> f32 {
        self.half.z * 2.0 + set * 0.75 + (self.fast() * 0.06).min(2.2) + if self.two { 1.0 } else { 0.0 }
    }
    // The camera swings behind it, the sooner the faster it goes, and looks where it slides to; not while they look round themselves. Standing
    // it stays as it is, and after half a second backwards it looks that way. In the seat it turns with it. Gives the new yaw (as Seat::yaw)
    pub fn step(&mut self, yaw: f32, dt: f32) -> f32 {
        if !self.yaw.is_nan() && (yaw - self.yaw).abs() > 1e-4 {
            self.looks = REST;
        }
        self.looks = (self.looks - dt).max(-1.0);
        self.felt += (self.vel - self.felt) * (1.0 - (-dt * 3.0).exp());
        self.yaw = yaw;
        let ahead = self.turn * Vec3::Z;
        let ahead = Vec2::new(ahead.x, ahead.z).normalize_or(Vec2::Y);
        let pace = Vec2::new(self.vel.x, self.vel.z).dot(ahead);
        self.aback = if pace < -0.5 { self.aback + dt } else { 0.0 };
        let was = std::mem::replace(&mut self.faced, ahead);
        let (way, pull) = if self.seated().is_some() {
            self.yaw += if was == Vec2::ZERO { 0.0 } else { was.angle_to(ahead) };
            (ahead, 3.5)
        } else if self.aback > 0.5 {
            (-ahead, ((self.aback - 0.5) * 0.75).min(1.5))
        } else {
            (ahead + Vec2::new(self.vel.x, self.vel.z).normalize_or_zero() * (pace / 20.0).clamp(0.0, 0.6), (pace * 0.35).clamp(0.0, 3.5))
        };
        if self.looks < 0.0 {
            let by = (way.y.atan2(way.x) - self.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            self.yaw += by * (1.0 - (dt * self.looks * pull).exp());
        }
        self.yaw
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gamepad::{Pad, BTN_X};
    // X is a tap to get in and out, and the brake while it is held: never both, and nothing is put down over it
    #[test]
    fn x_brakes_and_gets_out() {
        let mut me = seat::Seat::new(0, above::Above::new(false));
        me.ride = Some(Ride::new(0, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE));
        let held = |me: &mut seat::Seat, n: usize| {
            let (mut brakes, mut does) = (0, vec![]);
            for i in 0..n + 2 {
                let at = |i: usize| if (1..=n).contains(&i) { BTN_X } else { 0 };
                let mut pad = Pad::default();
                (pad.connected, pad.buttons, pad.prev_buttons) = (true, at(i), if i > 0 { at(i - 1) } else { 0 });
                does.extend(me.buttons(&pad, 1.0 / 60.0).into_iter().map(|p| p.1));
                brakes += me.wish(&pad, false).hand as usize;
            }
            (brakes, does)
        };
        let (tap, long) = (held(&mut me, 6), held(&mut me, 90));
        assert!(tap.0 == 6 && matches!(tap.1[..], [Press::Use]), "{}", tap.1.len());
        assert!(long.0 == 90 && long.1.is_empty(), "{}", long.1.len());
        me.ride = None;
        assert!(matches!(held(&mut me, 90).1[..], [Press::Down]));
    }
    // It drives off, round a long bend at 100 km/h, stops and goes back a little: the camera stays behind it, then looks back, never jolts, and lets
    // them look round
    #[test]
    fn the_camera_goes_behind_what_they_drive() {
        const DT: f32 = 1.0 / 60.0;
        for over in [false, true] {
            let mut me = seat::Seat::new(0, above::Above::new(over));
            let mut r = Ride::new(0, Vec3::new(0.0, 500.0, 0.0), Quat::IDENTITY, Vec3::new(0.9, 0.7, 2.2));
            r.at.y = world::land(0.0, 0.0).0.max(0.0) + 40.0; // (over whatever land lies there)
            (me.yaw, me.focus) = (1.2, r.at);
            me.ride = Some(r);
            let (mut heading, mut pace, mut last, mut most, mut off) = (0.0f32, 0.0f32, None::<(Vec3, Vec3)>, (0.0f32, 0.0f32, 0.0f32), 0.0f32);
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
                    let jolt = ((rel - was) - vel).length() / DT / DT;
                    if jolt > most.0 {
                        most = (jolt, t, cam.pos.y - world::land(cam.pos.x, cam.pos.z).0);
                    }
                }
                last = Some((rel, last.map_or(Vec3::ZERO, |l| rel - l.0)));
                if !over && t > 5.0 && t < 20.0 {
                    let d = cam.fwd.normalize().dot((r.turn * Vec3::Z).normalize());
                    off = off.max(d.clamp(-1.0, 1.0).acos().to_degrees());
                }
                assert!((3.0..70.0).contains(&rel.length()), "{t:.1} s: {rel}");
            }
            println!("RESULT from above {over}: the camera is jolted by {:.0} m/s2 at most, after {:.1} s and {:.1} m over the land, and looks {off:.0} degrees past the way it goes", most.0, most.1, most.2);
            assert!(most.0 < 30.0 && off < 35.0, "{most:?} {off}");
            if !over {
                let r = me.ride.as_mut().unwrap();
                let (ahead, sees) = (r.turn * Vec3::Z, Vec3::new(me.yaw.cos(), 0.0, me.yaw.sin()));
                assert!(ahead.dot(sees) < -0.9, "going backwards it looks {sees}, and it stands towards {ahead}");
                // from the seat they turn with it at once
                (r.eye, r.inside, r.vel) = (Some(Vec3::new(0.35, 1.2, 0.1)), true, Vec3::ZERO);
                (0..300).for_each(|_| me.follow(DT));
                me.ride.as_mut().unwrap().turn = Quat::from_rotation_y(heading + 0.5);
                me.follow(DT);
                let r = me.ride.as_ref().unwrap();
                let (seat, ahead) = (r.at + r.turn * r.eye.unwrap(), r.turn * Vec3::Z);
                let cam = me.see(None, DT);
                let sees = Vec2::new(cam.fwd.x, cam.fwd.z).normalize();
                assert!(cam.pos.distance(seat) < 1e-3 && sees.dot(Vec2::new(ahead.x, ahead.z)) > 0.999, "{} {seat}, {sees} {ahead}", cam.pos);
                me.ride.as_mut().unwrap().inside = false;
            }
            // they look to the side while it goes on: for a moment that stays, then they see the road again
            let r = me.ride.as_mut().unwrap();
            r.vel = r.turn * Vec3::Z * 20.0;
            if !over {
                me.yaw += 1.0;
                let was = me.yaw;
                (0..60).for_each(|_| me.follow(DT));
                assert!((me.yaw - was).abs() < 1e-3);
                (0..240).for_each(|_| me.follow(DT));
                let ahead = me.ride.as_ref().unwrap().turn * Vec3::Z;
                assert!(ahead.dot(Vec3::new(me.yaw.cos(), 0.0, me.yaw.sin())) > 0.99, "{} {was} {ahead}", me.yaw);
            }
        }
    }
}
