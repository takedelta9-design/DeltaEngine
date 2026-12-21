// What the dead see and hear. Only the rules: nothing here knows a scene, a wall or a body. Whoever asks says how far something is, which way, how
// light it is and how many walls stand between; the answer is the same every time. The outbreak itself, who is bitten and gets up, is another matter.
use crate::grid::{hash, unit};

// All first guesses, in one place: change them here only. Metres, if nothing else is said
#[derive(Clone)]
pub struct Senses {
    pub sight: f32,  // how far they see somebody who walks upright, straight ahead, by day
    pub ahead: f32,  // so far to each side they see that well (radians)
    pub edge: f32,   // from there on it gets worse, and beyond this there is nothing
    pub night: f32,  // the share of it that is left in the dark
    pub low: f32,    // when somebody crouches
    pub still: f32,  // when somebody does not move
    pub touch: f32,  // so near they notice anybody, wherever they look
    pub step: f32,   // how far steps are heard, for every metre a second
    pub creep: f32,  // the share of it when somebody crouches
    pub wall: f32,   // what a wall leaves of a noise
    pub rain: f32,   // what the hardest rain takes from it
    pub shout: f32,
    pub shove: f32,
    pub door: f32,
    pub talk: f32,
}
impl Default for Senses {
    fn default() -> Senses {
        Senses { sight: 38.0, ahead: 0.9, edge: 1.75, night: 0.30, low: 0.5, still: 0.7, touch: 1.2, step: 5.0, creep: 0.4, wall: 0.45, rain: 0.4, shout: 60.0, shove: 10.0, door: 9.0, talk: 7.0 }
    }
}

// somebody who could be seen
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub far: f32,
    pub off: f32,   // the angle between where they look and where that one is, radians
    pub light: f32, // 0 dark .. 1 day, see `light`
    pub low: bool,
    pub moves: bool,
}
// something that is heard once. Doors: only those somebody opens
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Noise {
    Step { pace: f32, low: bool }, // metres a second
    Land(f32),                     // seconds in the air before it
    Shove,
    Door,
    Talk,
    Shout,
}

// how light it is at an hour of the day: up at 5:36 and down at 20:00 as the sun of the game, with dusk and dawn of 48 minutes
pub fn light(hour: f32) -> f32 {
    let h = hour.rem_euclid(24.0);
    ((h - 5.6).min(20.0 - h) / 0.8 + 1.0).clamp(0.0, 1.0)
}

impl Senses {
    // how far they would see that one, whatever stands between
    pub fn sight_of(&self, s: &Sight) -> f32 {
        let off = s.off.sin().atan2(s.off.cos()).abs();
        let side = ((self.edge - off) / (self.edge - self.ahead)).clamp(0.0, 1.0);
        let dark = self.night + (1.0 - self.night) * s.light.clamp(0.0, 1.0);
        let r = self.sight * side * dark * if s.low { self.low } else { 1.0 } * if s.moves { 1.0 } else { self.still };
        r.max(self.touch)
    }
    // wall: is there one between, asked only when it matters
    pub fn sees(&self, s: &Sight, wall: impl FnOnce() -> bool) -> bool {
        s.far <= self.sight_of(s) && !wall()
    }
    // how far a noise is heard in the open on a dry day
    pub fn reach(&self, n: Noise) -> f32 {
        match n {
            Noise::Step { pace, low } => self.step * pace.max(0.0) * if low { self.creep } else { 1.0 },
            Noise::Land(air) => self.step * (1.5 + 5.0 * air.clamp(0.0, 1.5)),
            Noise::Shove => self.shove,
            Noise::Door => self.door,
            Noise::Talk => self.talk,
            Noise::Shout => self.shout,
        }
    }
    // How clearly: next to nothing at the edge .. 1 right beside them, None: not at all. rain: 0..1
    pub fn hears(&self, n: Noise, far: f32, walls: u32, rain: f32) -> Option<f32> {
        let r = self.reach(n) * self.wall.powi(walls.min(16) as i32) * (1.0 - self.rain * rain.clamp(0.0, 1.0));
        (far < r).then(|| 1.0 - far.max(0.0) / r)
    }
    // How far beside the real place they look for it, along x and z: the fainter, the farther off. key: the one who hears and the noise
    pub fn astray(&self, far: f32, clear: f32, key: u32) -> (f32, f32) {
        let h = hash(key);
        let off = far * 0.35 * (1.0 - clear.clamp(0.0, 1.0)) * unit(h).sqrt();
        let (s, c) = (unit(hash(h ^ 0x51ed)) * std::f32::consts::TAU).sin_cos();
        (off * c, off * s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const OPEN: Sight = Sight { far: 0.0, off: 0.0, light: 1.0, low: false, moves: true };
    #[test]
    fn senses_see() {
        let s = Senses::default();
        let at = |far: f32, q: Sight| s.sees(&Sight { far, ..q }, || false);
        assert!(at(30.0, OPEN) && !at(45.0, OPEN));
        // behind them only what they could touch
        let behind = Sight { off: std::f32::consts::PI, ..OPEN };
        assert!(!at(3.0, behind) && at(1.0, behind));
        // night, crouching and standing still each help, and together the most
        let night = Sight { light: 0.0, ..OPEN };
        let hidden = Sight { low: true, moves: false, ..night };
        for (n, q) in [("day", OPEN), ("night", night), ("crouched", Sight { low: true, ..OPEN }), ("still", Sight { moves: false, ..OPEN }), ("all three", hidden)] {
            println!("RESULT seen {n}: {:.1} m", s.sight_of(&q));
        }
        assert!(at(20.0, OPEN) && !at(20.0, night) && !at(20.0, Sight { low: true, ..OPEN }) && !at(5.0, hidden));
        // never through a wall, and the wall is not asked for when it does not matter
        assert!(!s.sees(&Sight { far: 5.0, ..OPEN }, || true));
        assert!(!s.sees(&Sight { far: 90.0, ..OPEN }, || panic!("asked for a wall")));
        // the farther to the side the worse, the same on both sides and however the angle is counted
        let mut last = f32::MAX;
        for k in 0..=180 {
            let off = (k as f32).to_radians();
            let r = s.sight_of(&Sight { off, ..OPEN });
            assert!(r <= last && r >= s.touch, "{k} degrees: {r}");
            for same in [-off, off + std::f32::consts::TAU, off - std::f32::consts::TAU] {
                assert!((s.sight_of(&Sight { off: same, ..OPEN }) - r).abs() < 0.01);
            }
            last = r;
        }
    }
    #[test]
    fn senses_day_and_night() {
        assert!(light(12.0) == 1.0 && light(0.0) == 0.0 && light(23.5) == 0.0 && light(36.0) == 1.0);
        // no jump at any hour, midnight too
        for k in 0..2400 {
            let (a, b) = (light(k as f32 / 100.0), light((k + 1) as f32 / 100.0));
            assert!((0.0..=1.0).contains(&a) && (a - b).abs() < 0.02, "{} h", k as f32 / 100.0);
        }
    }
    #[test]
    fn senses_hear() {
        let s = Senses::default();
        let step = |pace, low| Noise::Step { pace, low };
        for (n, q) in [("creeping", step(0.8, true)), ("walking", step(1.4, false)), ("jogging", step(3.4, false)), ("running", step(6.0, false)), ("a jump", Noise::Land(0.6)), ("a shove", Noise::Shove), ("a door", Noise::Door), ("talk", Noise::Talk), ("a shout", Noise::Shout)] {
            let r = s.reach(q);
            println!("RESULT heard {n}: {r:.1} m, next door {:.1}, in hard rain {:.1}", r * s.wall, r * (1.0 - s.rain));
            // clearer the nearer, and quite gone at the edge
            let mut last = 1.1;
            for k in 0..100 {
                let c = s.hears(q, r * k as f32 / 100.0, 0, 0.0).unwrap();
                assert!(c < last && c > 0.0 && c <= 1.0);
                last = c;
            }
            assert!(s.hears(q, r, 0, 0.0).is_none());
            // walls and rain only ever take away
            assert!(s.hears(q, r * 0.7, 1, 0.0).is_none() && s.hears(q, r * 0.7, 0, 1.0).is_none());
        }
        // somebody who runs next door is heard, somebody who creeps there is not
        assert!(s.hears(step(6.0, false), 8.0, 1, 0.0).is_some() && s.hears(step(0.8, true), 2.0, 1, 0.0).is_none());
        // whoever stands makes no steps
        assert!(s.hears(step(0.0, false), 0.0, 0, 0.0).is_none());
    }
    #[test]
    fn senses_astray() {
        let s = Senses::default();
        let mut mid = (0.0, 0.0);
        for key in 0..4000 {
            let (x, z) = s.astray(20.0, 0.25, key);
            assert_eq!((x, z), s.astray(20.0, 0.25, key), "the same every time");
            assert!(x.hypot(z) <= 20.0 * 0.35 * 0.75 + 1e-3);
            mid = (mid.0 + x / 4000.0, mid.1 + z / 4000.0);
        }
        assert!(mid.0.hypot(mid.1) < 0.25, "to no side more than to another: {mid:?}");
        assert!(s.astray(20.0, 1.0, 7) == (0.0, 0.0), "what is quite clear is found");
    }
}
