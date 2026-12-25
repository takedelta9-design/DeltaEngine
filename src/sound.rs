// What is heard. Everything is worked out, there is not one recording: wind, leaves, rain, surf and rivers are noise that is shaped, steps, doors,
// what the hands do, cloth and voices are short notes (`Note`). The game says each frame what there is to hear (`Sound::tick`), a thread of the sound card asks `Mixer` for
// samples. The mixer knows nothing of the world and can be listened to without a sound card:
//   WAV=out/sound cargo test --release sound_ -- --nocapture       writes a file for every voice and every kind of weather
use super::*;
use creator::act::{AtWork, Deed};
use glam::{DVec2, Vec2};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::{Arc, Mutex};

// ---------------------------------------------------------------- the notes
#[derive(Clone, Copy, PartialEq, Debug)]
enum How {
    Whistle,             // a clean tone
    Throat(f32, f32, f32), // a voice: the two tones its mouth makes louder, how rough it is (0..1)
    Hiss(f32),           // noise around a tone; how narrow (0.3 wide .. 8 almost a whistle)
}
#[derive(Clone, Copy, Debug)]
struct Note {
    how: How,
    at: f32, // seconds after the start
    long: f32,
    from: f32, // Hz
    to: f32,
    loud: f32,
    rise: f32, // which share of it the beginning takes; next to nothing: it is struck, and dies away
}
const NOTES: usize = 12;
// something that is heard once
#[derive(Clone, Copy, Debug)]
pub struct Cry {
    n: usize,
    notes: [Note; NOTES],
}
impl Cry {
    fn new() -> Cry {
        Cry { n: 0, notes: [Note { how: How::Whistle, at: 0.0, long: 0.0, from: 0.0, to: 0.0, loud: 0.0, rise: 0.0 }; NOTES] }
    }
    fn with(mut self, how: How, at: f32, long: f32, from: f32, to: f32, loud: f32, rise: f32) -> Cry {
        if self.n < NOTES {
            self.notes[self.n] = Note { how, at, long, from, to, loud, rise };
            self.n += 1;
        }
        self
    }
    fn long(&self) -> f32 {
        self.notes[..self.n].iter().map(|n| n.at + n.long).fold(0.0, f32::max)
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ground { Grass, Leaves, Earth, Mud, Stone, Sand, Snow, Wood, Water }

pub struct Dice(u32);
impl Dice {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16777216.0
    }
    fn in_(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}
use How::*;
// a foot comes down. hard: 0.3 creeping .. 1 running .. 2 out of a jump
fn step(g: Ground, hard: f32, d: &mut Dice) -> Cry {
    let c = Cry::new();
    let p = d.in_(0.88, 1.14);
    let h = hard.clamp(0.15, 2.2);
    match g {
        Ground::Grass => c.with(Hiss(0.7), 0.0, 0.13, 1500.0 * p, 700.0, 0.30 * h, 0.25).with(Whistle, 0.0, 0.08, 95.0 * p, 55.0, 0.22 * h, 0.03),
        Ground::Leaves => {
            let mut c = c.with(Whistle, 0.0, 0.08, 90.0 * p, 50.0, 0.18 * h, 0.03).with(Hiss(0.6), 0.0, 0.16, 3200.0 * p, 1800.0, 0.24 * h, 0.2);
            for _ in 0..4 {
                c = c.with(Hiss(1.6), d.in_(0.0, 0.15), 0.03, d.in_(2400.0, 5200.0), 2000.0, d.in_(0.15, 0.40) * h, 0.05);
            }
            c
        }
        Ground::Earth => c.with(Whistle, 0.0, 0.09, 105.0 * p, 52.0, 0.34 * h, 0.02).with(Hiss(0.8), 0.0, 0.07, 1100.0 * p, 500.0, 0.26 * h, 0.08),
        // it gives way, and lets go of the sole again with a smack
        Ground::Mud => c.with(Hiss(0.6), 0.0, 0.17, 800.0 * p, 350.0, 0.42 * h, 0.3).with(Whistle, 0.0, 0.10, 90.0 * p, 45.0, 0.30 * h, 0.03).with(Whistle, 0.13, 0.07, 240.0 * p, 560.0 * p, 0.12 * h, 0.35).with(Hiss(2.0), 0.15, 0.04, 1300.0 * p, 2100.0, 0.14 * h, 0.2),
        Ground::Stone => c.with(Hiss(1.8), 0.0, 0.045, 2300.0 * p, 1500.0, 0.55 * h, 0.02).with(Whistle, 0.0, 0.05, 190.0 * p, 120.0, 0.22 * h, 0.02).with(Hiss(1.0), 0.05, 0.06, 3000.0 * p, 2300.0, 0.10 * h, 0.2),
        Ground::Sand => c.with(Hiss(0.5), 0.0, 0.19, 1000.0 * p, 600.0, 0.34 * h, 0.35),
        Ground::Snow => c.with(Hiss(2.2), 0.0, 0.11, 900.0 * p, 1500.0, 0.42 * h, 0.4).with(Hiss(2.6), 0.07, 0.10, 1500.0 * p, 1000.0, 0.30 * h, 0.3),
        Ground::Wood => c.with(Whistle, 0.0, 0.11, 175.0 * p, 120.0, 0.42 * h, 0.02).with(Whistle, 0.0, 0.05, 420.0 * p, 330.0, 0.14 * h, 0.02).with(Hiss(1.4), 0.0, 0.03, 1700.0 * p, 1200.0, 0.22 * h, 0.03),
        Ground::Water => {
            let mut c = c.with(Hiss(0.5), 0.0, 0.32, 1300.0 * p, 600.0, 0.50 * h, 0.12);
            for _ in 0..4 {
                let f = d.in_(500.0, 1100.0);
                c = c.with(Whistle, d.in_(0.05, 0.32), d.in_(0.03, 0.06), f, f * 1.7, 0.10 * h, 0.2);
            }
            c
        }
    }
}
// something falls or is run into: how heavy, how fast
fn thud(kg: f32, v: f32, d: &mut Dice) -> Cry {
    let low = (190.0 / (1.0 + kg).powf(0.28)).clamp(42.0, 200.0) * d.in_(0.92, 1.08);
    let h = (v * 0.22).clamp(0.1, 1.4);
    Cry::new().with(Whistle, 0.0, 0.10 + 0.02 * kg.min(6.0), low, low * 0.6, 0.55 * h, 0.02).with(Hiss(0.9), 0.0, 0.07, low * 9.0, low * 5.0, 0.35 * h, 0.03)
}
fn latch(shut: bool) -> Cry {
    if shut {
        Cry::new().with(Whistle, 0.0, 0.16, 120.0, 78.0, 0.55, 0.02).with(Hiss(1.2), 0.0, 0.05, 900.0, 600.0, 0.45, 0.03).with(Hiss(4.0), 0.03, 0.03, 2600.0, 2400.0, 0.30, 0.05)
    } else {
        Cry::new().with(Hiss(4.0), 0.0, 0.03, 2300.0, 2700.0, 0.35, 0.05).with(Hiss(3.0), 0.06, 0.025, 1700.0, 1500.0, 0.25, 0.05).with(Throat(700.0, 1500.0, 0.5), 0.15, 0.50, 95.0, 140.0, 0.16, 0.4)
    }
}
// cloth on cloth. hard: 0.5 a turn .. 1.5 a jump
fn cloth(hard: f32, d: &mut Dice) -> Cry {
    let p = d.in_(0.85, 1.18);
    Cry::new().with(Hiss(0.5), 0.0, 0.14, 2600.0 * p, 3800.0 * p, 0.20 * hard, 0.45).with(Hiss(0.7), d.in_(0.07, 0.11), 0.13, 3900.0 * p, 2200.0 * p, 0.14 * hard, 0.4)
}
// the small things in a bag or a drawer, pushed about by a hand
fn rummage(wood: bool, d: &mut Dice) -> Cry {
    let mut c = cloth(if wood { 0.5 } else { 1.1 }, d);
    for _ in 0..3 {
        let f = if wood { d.in_(300.0, 900.0) } else { d.in_(1400.0, 3600.0) };
        c = c.with(Whistle, d.in_(0.0, 0.22), d.in_(0.02, 0.05), f, f * 0.93, d.in_(0.06, 0.14), 0.02);
    }
    c
}
// something heavy that is pulled along
fn scrape(g: Ground, d: &mut Dice) -> Cry {
    let f = match g {
        Ground::Wood => 420.0,
        Ground::Stone => 1900.0,
        Ground::Water | Ground::Mud => 600.0,
        Ground::Snow | Ground::Sand => 2600.0,
        Ground::Grass | Ground::Leaves | Ground::Earth => 1100.0,
    } * d.in_(0.85, 1.15);
    Cry::new().with(Hiss(0.9), 0.0, 0.34, f, f * 0.8, 0.34, 0.35).with(Hiss(2.5), d.in_(0.02, 0.16), 0.12, f * 0.45, f * 0.4, 0.22, 0.3)
}
// what the player has just done (act.rs says when). g: what they stand on
fn deed(what: Deed, g: Ground, d: &mut Dice) -> Cry {
    let p = d.in_(0.9, 1.12);
    // how much a thing of so many kilograms is heard
    let heft = |kg: f32| (0.6 + kg.max(0.0).sqrt() * 0.22).min(1.6);
    match what {
        Deed::Rustle => cloth(1.0, d),
        Deed::Jump => step(g, 1.3, d).with(Hiss(0.5), 0.02, 0.22, 2200.0 * p, 4200.0 * p, 0.24, 0.5),
        // a palm slaps down, the other follows, the clothes drag over the edge
        Deed::Climb => Cry::new().with(Hiss(1.0), 0.0, 0.05, 1500.0 * p, 900.0, 0.50, 0.03).with(Whistle, 0.0, 0.07, 150.0 * p, 90.0, 0.34, 0.02).with(Hiss(1.0), 0.14, 0.05, 1350.0 * p, 850.0, 0.36, 0.03).with(Hiss(0.6), 0.22, 0.34, 1700.0 * p, 2900.0, 0.26, 0.4),
        Deed::Take(kg) => cloth(0.6, d).with(Hiss(1.5), 0.05, 0.05, 1500.0 * p, 1100.0, 0.30 * heft(kg), 0.04).with(Whistle, 0.05, 0.06, 260.0 * p / heft(kg), 180.0 / heft(kg), 0.20 * heft(kg), 0.02),
        Deed::Set(kg) => thud(kg, 1.6, d).with(Hiss(0.6), 0.06, 0.12, 2600.0 * p, 2000.0, 0.10, 0.4),
        Deed::Stow(kg, true) => Cry::new().with(Whistle, 0.0, 0.09, 230.0 * p / heft(kg), 170.0 / heft(kg), 0.34 * heft(kg), 0.02).with(Hiss(1.4), 0.0, 0.04, 1500.0 * p, 1000.0, 0.24 * heft(kg), 0.03),
        Deed::Stow(kg, false) => rummage(false, d).with(Whistle, 0.18, 0.09, 150.0 * p / heft(kg), 90.0 / heft(kg), 0.22 * heft(kg), 0.03),
        // the same the other way round: it scrapes free first
        Deed::Fetch(kg, wood) => Cry::new().with(Hiss(1.0), 0.0, 0.14, if wood { 700.0 } else { 2400.0 } * p, if wood { 1100.0 } else { 3600.0 }, 0.22 * heft(kg), 0.6).with(Whistle, 0.13, 0.05, 340.0 * p / heft(kg), 280.0 / heft(kg), 0.18 * heft(kg), 0.02),
        // the catch, the hinge, the door against its stop
        Deed::Cupboard => Cry::new().with(Hiss(4.0), 0.0, 0.025, 2800.0 * p, 2500.0, 0.34, 0.04).with(Throat(900.0, 1900.0, 0.4), 0.05, 0.28, 180.0 * p, 250.0 * p, 0.15, 0.4).with(Whistle, 0.32, 0.07, 210.0 * p, 160.0, 0.24, 0.02),
        // a buckle, and the flap pulled open
        Deed::Bag => (0..6).fold(cloth(0.8, d), |c, i| c.with(Hiss(3.0), 0.12 + i as f32 * 0.028, 0.018, (1800.0 + 220.0 * i as f32) * p, 1700.0, 0.26, 0.05)).with(Hiss(5.0), 0.0, 0.03, 3200.0 * p, 3000.0, 0.30, 0.04),
        // the air past the arms
        Deed::Shove => cloth(1.2, d).with(Hiss(1.0), 0.05, 0.20, 500.0 * p, 1600.0 * p, 0.36, 0.6),
        Deed::Hold => Cry::new().with(Hiss(1.1), 0.0, 0.06, 1200.0 * p, 800.0, 0.42, 0.03).with(Whistle, 0.0, 0.08, 140.0 * p, 95.0, 0.28, 0.02),
        // the hinge, the door against its frame, the catch
        Deed::Shut => Cry::new().with(Throat(900.0, 1900.0, 0.4), 0.0, 0.20, 240.0 * p, 180.0 * p, 0.12, 0.4).with(Whistle, 0.22, 0.07, 190.0 * p, 140.0, 0.30, 0.02).with(Hiss(4.0), 0.24, 0.025, 2600.0 * p, 2300.0, 0.28, 0.04),
        // teeth go through it, three times, each softer than the last
        Deed::Chew => (0..3).fold(Cry::new(), |c, i| c.with(Hiss(2.5), 0.02 + i as f32 * 0.19, 0.06, (1900.0 - 300.0 * i as f32) * p, 900.0 * p, 0.30 - 0.06 * i as f32, 0.15)),
        // (it is heard when the recorded hand gets there)
        Deed::Work(AtWork::Table) => later(cloth(0.4, d), 0.05).with(Whistle, 0.35, 0.06, 260.0 * p, 180.0, 0.24, 0.02).with(Hiss(1.4), 0.35, 0.04, 1500.0 * p, 1100.0, 0.20, 0.03),
        Deed::Work(AtWork::Shelf) => later(rummage(true, d), 0.7),
        Deed::Work(AtWork::Ground) => later(cloth(0.8, d), 0.3).with(Whistle, 0.9, 0.07, 140.0 * p, 90.0, 0.26, 0.02).with(Hiss(0.8), 0.9, 0.06, 900.0 * p, 600.0, 0.18, 0.05),
    }
}
fn later(mut c: Cry, secs: f32) -> Cry {
    c.notes[..c.n].iter_mut().for_each(|n| n.at += secs);
    c
}
// when the clothes are heard without any deed: they set off, or turn round
#[derive(Clone, Copy, Default)]
struct Body {
    was: Option<(Vec2, f32)>, // the place and the way they faced
    pace: f32,
    turn: f32,
    going: bool,
    turning: bool,
}
impl Body {
    // -> how hard the cloth moves, in the moment it starts to
    fn tick(&mut self, at: Vec2, facing: f32, dt: f32) -> Option<f32> {
        let (was, faced) = self.was.replace((at, facing))?;
        if dt <= 0.0 {
            return None;
        }
        let v = at.distance(was) / dt;
        // put down somewhere else
        if v > 40.0 {
            *self = Body { was: self.was, ..Default::default() };
            return None;
        }
        let ease = 1.0 - (-dt * 12.0).exp();
        self.pace += (v - self.pace) * ease;
        self.turn += ((crate::human::motion::wrap(facing - faced) / dt).abs() - self.turn) * ease;
        let mut heard = None;
        if !self.going && self.pace > 0.6 {
            heard = Some(0.8);
        } else if !self.turning && self.turn > 2.2 {
            heard = Some(0.6);
        }
        self.going = self.pace > if self.going { 0.25 } else { 0.6 };
        self.turning = self.turn > if self.turning { 0.8 } else { 2.2 };
        heard
    }
}
// by the water the ground is soft, and a path turns soft in the rain. over: how high it is above that water
fn muddy(water: bool, over: f32, wet: f32, path: bool) -> bool {
    water && (-0.05..0.35).contains(&over) || path && wet > 0.45
}
// what a kind of bird calls, and how often it does (times a minute). At night only the owl
fn bird(name: &str, d: &mut Dice) -> Option<(Cry, f32)> {
    let mut c = Cry::new();
    let mut t = 0.0;
    let per = match name {
        "robin" => {
            for _ in 0..7 {
                let (l, f) = (d.in_(0.05, 0.20), d.in_(2600.0, 6200.0));
                c = c.with(Whistle, t, l, f, f * d.in_(0.72, 1.35), d.in_(0.25, 0.5), 0.25);
                t += l + d.in_(0.01, 0.10);
            }
            9.0
        }
        "barn_swallow" => {
            for _ in 0..10 {
                let f = d.in_(2800.0, 6000.0);
                c = c.with(Whistle, t, 0.045, f, f * d.in_(0.6, 1.5), 0.28, 0.3);
                t += d.in_(0.06, 0.10);
            }
            5.0
        }
        "herring_gull" => {
            for i in 0..5 {
                let l = if i == 0 { 0.55 } else { 0.24 };
                c = c.with(Throat(1500.0, 2900.0, 0.25), t, l, 980.0, 720.0, 0.55, 0.25);
                t += l + 0.09;
            }
            3.0
        }
        "mallard" => {
            for i in 0..5 {
                c = c.with(Throat(1150.0, 2300.0, 0.55), t, 0.15, 270.0, 205.0, 0.62 - 0.09 * i as f32, 0.15);
                t += 0.23;
            }
            3.0
        }
        "raven" => {
            for _ in 0..3 {
                c = c.with(Throat(1150.0, 1800.0, 0.85), t, 0.30, 330.0, 270.0, 0.62, 0.2);
                t += d.in_(0.42, 0.60);
            }
            2.5
        }
        "golden_eagle" => {
            for _ in 0..4 {
                c = c.with(Whistle, t, 0.22, 2900.0, 2100.0, 0.36, 0.2);
                t += 0.32;
            }
            1.2
        }
        "barn_owl" => {
            c = c.with(Hiss(3.0), 0.0, 1.3, 2100.0, 3100.0, 0.55, 0.45).with(Throat(2300.0, 3400.0, 1.0), 0.0, 1.3, 900.0, 1200.0, 0.28, 0.45);
            1.5
        }
        "grey_heron" => {
            c = c.with(Throat(900.0, 1700.0, 1.0), 0.0, 0.42, 260.0, 190.0, 0.62, 0.15);
            0.8
        }
        "white_stork" => {
            for _ in 0..NOTES {
                c = c.with(Hiss(5.0), t, 0.035, 1500.0, 1200.0, 1.3, 0.03);
                t += 0.085;
            }
            1.2
        }
        "scarlet_macaw" => {
            for _ in 0..2 {
                c = c.with(Throat(1600.0, 3000.0, 0.7), t, 0.42, 640.0, 470.0, 0.62, 0.2);
                t += 0.6;
            }
            3.0
        }
        _ => return None,
    };
    Some((c, per))
}
// the same for whatever walks. young or small ones are not told apart
fn beast(name: &str, d: &mut Dice) -> Option<(Cry, f32)> {
    let c = Cry::new();
    let p = d.in_(0.9, 1.12);
    let bark = |n: usize, f: f32, l: f32, gap: f32, how: How, loud: f32| (0..n).fold(Cry::new(), |c, i| c.with(how, i as f32 * gap, l, f * p, f * p * 0.72, loud, 0.12));
    Some(match name {
        "cattle" => (c.with(Throat(420.0, 900.0, 0.15), 0.0, 1.5, 105.0 * p, 145.0 * p, 0.8, 0.3), 0.7),
        "sheep" => ((0..6).fold(c, |c, i| c.with(Throat(850.0, 1700.0, 0.3), i as f32 * 0.11, 0.13, 330.0 * p, 300.0 * p, 0.55, 0.3)), 1.4),
        "goat" => ((0..6).fold(c, |c, i| c.with(Throat(1100.0, 2100.0, 0.35), i as f32 * 0.09, 0.11, 430.0 * p, 390.0 * p, 0.5, 0.3)), 1.4),
        "pig" => (bark(3, 110.0, 0.17, 0.27, Throat(520.0, 1250.0, 0.9), 0.55), 2.0),
        "horse" => ((0..9).fold(c, |c, i| c.with(Throat(900.0, 2100.0, 0.4), i as f32 * 0.13, 0.15, (900.0 - 60.0 * i as f32) * p, (760.0 - 60.0 * i as f32) * p, 0.5, 0.3)), 0.4),
        "dog" => (bark(3, 420.0, 0.14, 0.34, Throat(750.0, 1500.0, 0.6), 0.7), 0.8),
        "cat" => (c.with(Throat(900.0, 2000.0, 0.05), 0.0, 0.6, 520.0 * p, 700.0 * p, 0.28, 0.4), 0.4),
        "wolf" => (c.with(Throat(500.0, 1000.0, 0.05), 0.0, 0.7, 260.0 * p, 480.0 * p, 0.5, 0.5).with(Throat(500.0, 1000.0, 0.05), 0.5, 2.6, 480.0 * p, 400.0 * p, 0.75, 0.25), 0.25),
        "fox" => (bark(3, 780.0, 0.16, 0.42, Throat(1300.0, 2300.0, 0.7), 0.45), 0.25),
        "lion" => (c.with(Throat(300.0, 750.0, 0.7), 0.0, 1.7, 85.0 * p, 62.0 * p, 1.0, 0.25).with(Throat(300.0, 700.0, 0.8), 2.1, 0.8, 75.0 * p, 60.0 * p, 0.8, 0.25), 0.25),
        "elephant" => (c.with(Throat(1000.0, 2100.0, 0.5), 0.0, 1.1, 390.0 * p, 520.0 * p, 0.9, 0.15), 0.2),
        "monkey" => (bark(6, 620.0, 0.13, 0.21, Throat(900.0, 1700.0, 0.2), 0.5), 1.2),
        "chicken" => (bark(4, 520.0, 0.09, 0.24, Throat(1100.0, 2300.0, 0.3), 0.32), 4.0),
        "goose" => (bark(3, 430.0, 0.20, 0.31, Throat(1200.0, 2400.0, 0.4), 0.6), 1.5),
        "frogs" => (bark(5, 340.0, 0.11, 0.24, Throat(700.0, 1600.0, 0.7), 0.35), 6.0),
        "seal" => (bark(4, 230.0, 0.24, 0.40, Throat(650.0, 1300.0, 0.6), 0.6), 1.0),
        _ => return None,
    })
}

// ---------------------------------------------------------------- what is heard all the time
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Air {
    pub all: f32,    // how loud everything is, 0..1
    pub wind: f32,   // 0..1.5
    pub leaves: f32, // trees around: 0..1
    pub rain: f32,
    pub roof: f32, // 1: indoors, the world outside is dull and the rain falls on the roof
    pub sea: f32,
    pub sea_side: f32, // -1 left .. 1 right
    pub river: f32,
    pub river_side: f32,
    pub crickets: f32,
    pub motors: [Motor; MOTORS],
}
// a vehicle, or what is left of the sound of one
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Motor {
    pub loud: f32,  // its engine
    pub hz: f32,    // how many times a second it fires
    pub gas: f32,   // 0..1: it growls
    pub old: f32,   // 0..1: how much it rattles
    pub rolls: f32, // its wheels on the road
    pub fast: f32,  // m/s
    pub side: f32,  // -1 left .. 1 right
}
const MOTORS: usize = 5;
impl Motor {
    fn list(&self) -> [f32; 7] {
        [self.loud, self.hz, self.gas, self.old, self.rolls, self.fast, self.side]
    }
}
impl Air {
    fn list(&self) -> [f32; 10] {
        [self.all, self.wind, self.leaves, self.rain, self.roof, self.sea, self.sea_side, self.river, self.river_side, self.crickets]
    }
}

// two integrators: low, band and high at once, stable whatever the tone (Simper's form)
#[derive(Clone, Copy, Default)]
struct Filter {
    a: f32,
    b: f32,
}
impl Filter {
    // -> low, band
    fn run(&mut self, x: f32, hz: f32, narrow: f32, rate: f32) -> (f32, f32) {
        let g = (PI * (hz / rate).clamp(0.0002, 0.45)).tan();
        let k = 1.0 / narrow.max(0.3);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.b;
        let v1 = a1 * self.a + a1 * g * v3;
        let v2 = self.b + g * v1;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        (v2, v1 * k)
    }
}
fn sides(pan: f32) -> [f32; 2] {
    let a = (pan.clamp(-0.9, 0.9) + 1.0) * 0.25 * PI;
    [a.cos(), a.sin()]
}
#[derive(Clone, Copy)]
struct Voice {
    cry: Cry,
    t: f32,
    ends: f32,
    gain: [f32; 2],
    dull: f32, // Hz: what is higher is lost on the way
    lost: f32,
    state: [(f32, Filter, Filter); NOTES],
}
const VOICES: usize = 40;
const LANES: usize = 9;
struct Mixer {
    rate: f32,
    to: [f32; 10],
    now: [f32; 10],
    voices: Vec<Voice>,
    dice: Dice,
    beds: [[Filter; LANES]; 2],
    drops: [(f32, f32); 2],
    clock: f64,
    motors: [([f32; 7], [f32; 7], [f32; 2], [Filter; 3]); MOTORS], // what is asked for, what is, how far round the crank is, and what its box and the road make of it
    gust: f32,
    pink: [[f32; 3]; 2],
}
impl Mixer {
    fn new(rate: f32) -> Mixer {
        Mixer { rate, to: [0.0; 10], now: [0.0; 10], voices: Vec::with_capacity(VOICES), dice: Dice(0x2545_f491), beds: Default::default(), motors: Default::default(), drops: Default::default(), clock: 0.0, gust: 0.0, pink: Default::default() }
    }
    fn say(&mut self, s: Said) {
        if self.voices.len() < VOICES {
            self.voices.push(Voice { cry: s.cry, t: -s.wait, ends: s.cry.long(), gain: s.gain, dull: s.dull, lost: 0.0, state: Default::default() });
        }
    }
    // the next moment, left and right
    fn next(&mut self) -> [f32; 2] {
        let (r, dt) = (self.rate, 1.0 / self.rate);
        // nothing jumps: what is asked for comes within a third of a second
        let ease = dt * 3.2;
        for (n, t) in self.now.iter_mut().zip(&self.to) {
            *n += (t - *n) * ease;
        }
        self.clock += dt as f64;
        let [all, wind, leaves, rain, roof, sea, sea_side, river, river_side, crickets] = self.now;
        if all < 1.0e-4 && self.to[0] <= 0.0 {
            // silent, and the voices do not wait for it to end
            self.voices.clear();
            return [0.0; 2];
        }
        let t = self.clock;
        let slow = |hz: f64, off: f64| ((t * hz + off).fract() * std::f64::consts::TAU).sin() as f32;
        self.gust = (0.5 + 0.28 * slow(0.071, 0.0) + 0.22 * slow(0.193, 0.3) + 0.12 * slow(0.41, 0.6)).clamp(0.05, 1.1);
        // the swell: it comes up, breaks and runs out, two trains of waves of different length
        let wave = |hz: f64, off: f64| { let u = (t * hz + off).fract() as f32; if u < 0.35 { (u / 0.35).powi(3) } else { (1.0 - (u - 0.35) / 0.65).powi(2) } };
        let surf = [0.22 + 0.62 * wave(0.108, 0.0) + 0.30 * wave(0.083, 0.45), 0.22 + 0.62 * wave(0.108, 0.96) + 0.30 * wave(0.083, 0.52)];
        // white noise is spread over everything up to half the card's rate: on a fast card less of it falls where it is listened to
        let even = (r / 48000.0).sqrt();
        let mut o = [0.0; 2];
        let (ss, rs) = (sides(sea_side * 0.7), sides(river_side * 0.8));
        let chirp = if crickets > 0.001 { (slow(4350.0, 0.0) * (0.5 + 0.5 * slow(38.0, 0.0)) * soft(slow(1.35, 0.0)), slow(4710.0, 0.0) * (0.5 + 0.5 * slow(33.0, 0.2)) * soft(slow(1.07, 0.4))) } else { (0.0, 0.0) };
        for e in 0..2 {
            let w = self.dice.next() * 2.0 - 1.0;
            // noise that has as much in every octave
            let p = &mut self.pink[e];
            p[0] = 0.997 * p[0] + 0.0299 * w;
            p[1] = 0.963 * p[1] + 0.0761 * w;
            p[2] = 0.570 * p[2] + 0.2100 * w;
            let pink = p[0] + p[1] + p[2] + 0.12 * w;
            let w = w * even;
            let f = &mut self.beds[e];
            let g = self.gust;
            let mut out = 0.0;
            if wind > 0.001 {
                out += f[0].run(pink, 170.0 + 260.0 * g, 0.9, r).1 * wind * (0.25 + 0.95 * g * g) * 0.9;
                out += f[1].run(pink, 620.0 + 420.0 * g, 3.2, r).1 * wind * g * g * g * 0.22;
            }
            if leaves * wind > 0.001 {
                out += f[2].run(w, 3600.0 + 1500.0 * g, 0.5, r).1 * leaves * wind * (0.05 + 0.95 * g * g) * 0.13;
            }
            if sea > 0.001 {
                let s = surf[e];
                out += (f[3].run(pink, 260.0 + 500.0 * s, 0.6, r).0 * 0.9 + f[4].run(w, 1500.0 + 2400.0 * s, 0.4, r).1 * s * s * 0.17) * s * sea * ss[e] * 1.3;
            }
            if river > 0.001 {
                let b = 1.0 + 0.25 * slow(2.3, e as f64 * 0.4) + 0.2 * slow(5.1, 0.7);
                out += (f[5].run(w, 720.0 * b, 1.3, r).1 * 0.16 + f[6].run(w, 2100.0 * b, 0.7, r).1 * 0.10) * river * rs[e] * 3.0;
            }
            if rain > 0.001 {
                // the many as noise, the near ones one by one
                out += f[7].run(w, 5200.0, 0.4, r).1 * rain * 0.20 * (1.0 - 0.3 * roof);
                let d = &mut self.drops[e];
                if self.dice.next() < dt * 260.0 * rain {
                    *d = (0.05 + 0.16 * self.dice.next(), 900.0 + 3800.0 * self.dice.next());
                }
                d.0 *= 1.0 - 220.0 * dt;
                out += d.0 * w * (0.5 + 0.8 * rain);
            }
            out += (chirp.0 * [0.7, 0.3][e] + chirp.1 * [0.25, 0.75][e]) * crickets * 0.05;
            // through walls and roof
            let shut = f[8].run(out, 16000.0 * (1.0 - roof) * (1.0 - roof) + 1100.0, 0.7, r).0;
            o[e] = shut * (1.0 - 0.30 * roof);
        }
        // engines and wheels. (An engine answers the pedal faster than the wind turns)
        for (to, now, round, f) in &mut self.motors {
            for (n, t) in now.iter_mut().zip(&*to) {
                *n += (t - *n) * dt * 11.0;
            }
            let [loud, hz, gas, old, rolls, fast, side] = *now;
            if loud.max(rolls) < 0.0005 { continue }
            let w = (self.dice.next() * 2.0 - 1.0) * even;
            round[0] = (round[0] + hz * dt).fract();
            round[1] = (round[1] + hz * 0.25 * dt).fract();
            // every fourth stroke is a little stronger than the others, and none is quite like the last
            let beat = 1.0 + (0.12 + 0.25 * old) * (round[1] * TAU).sin();
            let stroke = (-round[0] * (5.0 - 2.0 * gas)).exp() * beat - 0.2;
            let low = f[0].run(stroke + w * stroke.max(0.0) * (0.15 + 0.35 * old + 0.2 * gas), 160.0 + hz * 2.2 + 900.0 * gas, 0.8, r).0;
            let growl = f[1].run(stroke, 420.0 + hz * 3.0, 1.6, r).1 * (0.10 + 0.35 * gas + 0.25 * old);
            let road = f[2].run(w, 260.0 + 34.0 * fast + 300.0 * old, 0.6, r).1 * (1.0 + old * 0.8 * (round[1] * TAU * 2.0).sin());
            let s = (low + growl) * loud + road * rolls;
            let two = sides(side);
            for e in 0..2 {
                o[e] += s * two[e] * (1.0 - 0.55 * roof);
            }
        }
        for v in &mut self.voices {
            v.t += dt;
            if v.t < 0.0 {
                continue;
            }
            let mut s = 0.0;
            for (n, st) in v.cry.notes[..v.cry.n].iter().zip(&mut v.state) {
                let u = (v.t - n.at) / n.long;
                if !(0.0..1.0).contains(&u) {
                    continue;
                }
                let hz = n.from + (n.to - n.from) * u;
                let begin = n.rise.max(0.002 / n.long).min(0.9);
                let env = if u < begin { u / begin } else { let k = (1.0 - u) / (1.0 - begin); if n.rise < 0.1 { k * k * k } else { k.sqrt().min(k * 6.0) } };
                let w = (self.dice.next() * 2.0 - 1.0) * even;
                st.0 = (st.0 + hz * dt).fract();
                s += env * n.loud * match n.how {
                    Whistle => (st.0 * TAU).sin(),
                    Hiss(q) => st.1.run(w, hz, q, r).1 * 1.1,
                    Throat(a, b, rough) => {
                        let saw = (1.0 - 2.0 * st.0) * (1.0 - 0.5 * rough) + w * rough * 0.7;
                        (st.1.run(saw, a, 2.6, r).1 + st.2.run(saw, b, 3.0, r).1 * 0.6) * 0.9
                    }
                };
            }
            v.lost += (s - v.lost) * (1.0 - (-TAU * v.dull * dt).exp());
            for e in 0..2 {
                o[e] += v.lost * v.gain[e];
            }
        }
        self.voices.retain(|v| v.t < v.ends);
        // never beyond what the card can say
        let g = gain(all);
        o.map(|x| (x * g).tanh())
    }
}
// what the volume setting (0..1) makes of it. From 70 %, where it starts, to full it goes by the square; below that
// less steeply, or the lowest steps can hardly be heard
fn gain(all: f32) -> f32 {
    1.4 * if all < 0.7 { 0.49 * (all.max(0.0) / 0.7).powf(1.3) } else { all * all }
}
fn soft(x: f32) -> f32 {
    let k = (x * 1.6).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

// ---------------------------------------------------------------- the way to the sound card
#[derive(Clone, Copy, Debug)]
struct Said {
    cry: Cry,
    wait: f32,
    gain: [f32; 2],
    dull: f32,
}
#[derive(Default)]
struct Post {
    air: Air,
    said: Vec<Said>,
    end: bool,
}
fn feed(m: &mut Mixer, post: &Mutex<Post>) {
    // (it does not wait for the game: then the news come with the next piece)
    if let Ok(mut p) = post.try_lock() {
        m.to = p.air.list();
        m.motors.iter_mut().zip(&p.air.motors).for_each(|(m, a)| m.0 = a.list());
        p.said.drain(..).for_each(|s| m.say(s));
    }
}
// How much is worked out ahead: what happens is heard at most this much later. The usual of the system can be five times as long
const AHEAD_MS: u32 = 20;
fn ahead(rate: u32, can: &cpal::SupportedBufferSize) -> cpal::BufferSize {
    let want = rate * AHEAD_MS / 1000;
    match can {
        cpal::SupportedBufferSize::Range { min, max } => cpal::BufferSize::Fixed(want.clamp(*min, (*max).max(*min))),
        cpal::SupportedBufferSize::Unknown => cpal::BufferSize::Default,
    }
}
// a thread of its own holds the sound card, and takes another one when it goes away (headphones pulled out)
fn play(post: Arc<Mutex<Post>>) {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let mut told = false;
    loop {
        // what was said while nobody could hear it is old news: without this a card that turns up plays all of it at once
        if let Ok(mut p) = post.lock() {
            p.said.clear();
        }
        let broken = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let open = |short: bool| -> Result<cpal::Stream, String> {
            let dev = cpal::default_host().default_output_device().ok_or("no sound card")?;
            let c = dev.default_output_config().map_err(|e| e.to_string())?;
            let (n, rate, form) = (c.channels() as usize, c.sample_rate().0 as f32, c.sample_format());
            let mut how: cpal::StreamConfig = c.config();
            if short {
                how.buffer_size = ahead(c.sample_rate().0, c.buffer_size());
            }
            let mut m = Mixer::new(rate);
            let (p, b) = (post.clone(), broken.clone());
            let fail = move |_| b.store(true, std::sync::atomic::Ordering::Relaxed);
            let mut fill = move |o: &mut dyn FnMut(usize, f32), len: usize| {
                feed(&mut m, &p);
                for k in 0..len / n {
                    let s = m.next();
                    for c in 0..n {
                        o(k * n + c, if n == 1 { (s[0] + s[1]) * 0.5 } else if c < 2 { s[c] } else { 0.0 });
                    }
                }
            };
            let s = match form {
                cpal::SampleFormat::F32 => dev.build_output_stream(&how, move |d: &mut [f32], _: &_| { let l = d.len(); fill(&mut |i, x| d[i] = x, l) }, fail, None),
                cpal::SampleFormat::I16 => dev.build_output_stream(&how, move |d: &mut [i16], _: &_| { let l = d.len(); fill(&mut |i, x| d[i] = (x * 32767.0) as i16, l) }, fail, None),
                cpal::SampleFormat::I32 => dev.build_output_stream(&how, move |d: &mut [i32], _: &_| { let l = d.len(); fill(&mut |i, x| d[i] = (x as f64 * 2147483647.0) as i32, l) }, fail, None),
                f => return Err(format!("the sound card wants {f:?}")),
            }
            .map_err(|e| e.to_string())?;
            s.play().map_err(|e| e.to_string())?;
            Ok(s)
        };
        // (Windows keeps a stream on the card it was made for: when another one becomes the usual one, that one is taken)
        let usual = || cpal::default_host().default_output_device().and_then(|d| d.name().ok());
        let taken = usual();
        // (a card that will not work with so little ahead gets what it likes)
        let s = open(true).or_else(|_| open(false));
        if let (Err(e), false) = (&s, told) {
            println!("no sound: {e}");
            told = true;
        }
        let since = Instant::now();
        let mut looked = Instant::now();
        while !broken.load(std::sync::atomic::Ordering::Relaxed) && (s.is_ok() || since.elapsed().as_secs() < 5) {
            std::thread::sleep(std::time::Duration::from_millis(100));
            if post.lock().is_ok_and(|p| p.end) {
                return;
            }
            if s.is_ok() && looked.elapsed().as_secs() >= 2 {
                looked = Instant::now();
                if usual().is_some_and(|now| Some(now) != taken) {
                    break;
                }
            }
        }
        drop(s);
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
}

// ---------------------------------------------------------------- listening to the world
// Feet: one that stands does not move, one that swings is about twice as fast as the body. It comes down when that ends
#[derive(Clone, Copy, Default)]
struct Feet {
    was: Option<[Vec3; 2]>,
    pace: f32, // of the body, evened out
    swings: [bool; 2],
    air: f32, // seconds with both feet off the ground
}
impl Feet {
    // -> which feet came down, and how long they were in the air if it was a jump
    fn tick(&mut self, now: [Vec3; 2], floor: f32, dt: f32) -> ([bool; 2], Option<f32>) {
        let mut down = [false; 2];
        let Some(was) = self.was.replace(now) else { return (down, None) };
        if dt <= 0.0 {
            return (down, None);
        }
        let v = [0, 1].map(|i| Vec2::new(now[i].x - was[i].x, now[i].z - was[i].z).length() / dt);
        // put down somewhere else
        if v[0].max(v[1]) > 40.0 {
            *self = Feet { was: Some(now), ..Default::default() };
            return (down, None);
        }
        self.pace += ((v[0] + v[1]) * 0.5 - self.pace) * (1.0 - (-dt * 5.0).exp());
        let high = now[0].y.min(now[1].y) - floor;
        let mut jumped = None;
        if high > 0.32 {
            self.air += dt;
        } else if high < 0.2 {
            if self.air > 0.18 {
                jumped = Some(self.air);
                self.swings = [false; 2];
            }
            self.air = 0.0;
        }
        for i in 0..2 {
            if v[i] > 1.3 * self.pace && v[i] > 0.45 {
                self.swings[i] = true;
            } else if self.swings[i] && v[i] < 0.6 * self.pace && self.air == 0.0 {
                self.swings[i] = false;
                down[i] = self.pace > 0.2;
            }
        }
        (down, jumped)
    }
}
// the world stands still and is silent, but a new volume is let be heard for a moment, so that it can be set by ear
#[derive(Default)]
struct Trying {
    was: Option<f32>,
    till: Option<Instant>,
}
impl Trying {
    // -> how loud it is to be now
    fn heard(&mut self, loud: f32, still: bool, now: Instant) -> f32 {
        if self.was.replace(loud).is_some_and(|was| was != loud) {
            self.till = Some(now + std::time::Duration::from_secs(2));
        }
        if still && !self.till.is_some_and(|till| now < till) { 0.0 } else { loud }
    }
}
// what the game knows this frame
pub struct Now<'a> {
    pub r: &'a Renderer,
    pub who: [Option<Hears<'a>>; 2], // the players; everything is heard from the nearer of the two
    pub npcs: &'a npc::NpcManager,
    pub hour: f32,
    pub loud: f32, // the setting, 0..1
    pub still: bool, // the world stands still
    pub dt: f32,
}
#[derive(Clone, Copy)]
pub struct Hears<'a> {
    pub eye: Vec3,   // where it is heard from
    pub right: Vec3, // of the picture
    pub player: Option<&'a creator::Scene>,
}
#[derive(Clone, Copy, Default)]
struct Ear {
    at: Vec3,
    right: Vec3,
    roof: bool,
}
// what is remembered of a player from one picture to the next
#[derive(Default)]
struct Own {
    me: Feet,
    fell: f32,
    hips: Option<f32>,
    bumped: f32,
    body: Body,
    deeds: u32, // how many of the player's deeds have been heard
    busy: f32,  // seconds until the hands at work are heard again
}
const LONG: f64 = 262144.0; // once round the world
const SQ: f64 = 64.0;
type Way = (DVec2, Vec2, f32);
pub struct Sound {
    post: Arc<Mutex<Post>>,
    on: bool,
    dice: Dice,
    ears: Vec<Ear>,
    roof: bool, // whoever is being listened to is in a house
    look: f32, // seconds until the surroundings are looked at again
    air: Air,
    trying: Trying,
    warm: f32,
    own: Own, // of the player who is being listened to
    second: Own,
    others: HashMap<u32, Feet>,
    worked: HashMap<u32, u32>, // how many deeds of each have been heard
    quiet: f32,                // seconds until another one's hands are heard
    pub stirred: Vec<motes::Stir>, // what hit the ground, for the picture (motes.rs)
    doors: HashMap<inside::Key, f32>,
    drops: Vec<f32>, // how fast each thing fell a frame ago
    slots: [(u32, f32); MOTORS], // whose engine each of the voices is, and for how long it has been quiet
    hoofs: HashMap<u32, f32>, // how far each team is to its next hoofbeat
    ways: Option<HashMap<(i32, i32), Vec<Way>>>,
}
impl Sound {
    pub fn new() -> Sound {
        let on = std::env::var("SOUND").map_or(true, |v| v != "0");
        let post = Arc::new(Mutex::new(Post::default()));
        if on {
            let p = post.clone();
            let _ = std::thread::Builder::new().name("sound".into()).spawn(move || play(p));
        }
        Sound { post, on, slots: Default::default(), hoofs: HashMap::new(), dice: Dice(0x9e37_79b9), ears: vec![], roof: false, look: 0.0, air: Air::default(), trying: Trying::default(), warm: 10.0, own: Own::default(), second: Own::default(), others: HashMap::new(), worked: HashMap::new(), quiet: 0.0, stirred: vec![], doors: HashMap::new(), drops: vec![], ways: None }
    }
    // the one of the two who hears it best
    fn near(&self, at: Vec3) -> Option<Ear> {
        self.ears.iter().copied().min_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at)))
    }
    // reach: at this distance it is half as loud
    fn say(&mut self, at: Vec3, cry: Cry, loud: f32, reach: f32, roofed: bool) {
        let Some(ear) = self.near(at) else { return };
        let to = at - ear.at;
        let d = to.length();
        let through = roofed != ear.roof;
        let g = loud / (1.0 + (d / reach).powi(2)).max(1.0) * if through { 0.45 } else { 1.0 };
        if g < 0.004 {
            return;
        }
        // near by there is no left and right
        let pan = to.dot(ear.right) / d.max(2.5) * 0.9;
        let s = sides(pan).map(|s| s * g);
        // the high tones are lost first, in the air and in walls
        let dull = (15000.0 / (1.0 + d / 60.0)).min(if through { 900.0 } else { 15000.0 });
        if let Ok(mut p) = self.post.lock() {
            if p.said.len() < VOICES {
                p.said.push(Said { cry, wait: (d / 343.0).min(1.5), gain: s, dull });
            }
        }
    }
    fn ground(&mut self, p: Vec3, r: &Renderer, roofed: bool) -> Ground {
        if roofed {
            return Ground::Wood;
        }
        let q = Vec2::new(p.x, p.z);
        let (h, wet) = birds::floor(p.x, p.z);
        // the city knows what its ground is made of
        if let Some(u) = downtown::underfoot(p) {
            use downtown::Under;
            return match u {
                Under::Water => Ground::Water,
                _ if self.warm < -1.5 => Ground::Snow,
                Under::Grass => Ground::Grass,
                Under::Earth => if muddy(false, 0.0, r.weather.get().wet, true) { Ground::Mud } else { Ground::Earth },
                _ => Ground::Stone,
            };
        }
        // a bridge or a roof
        if towns::top(q, p.y + 0.4).is_some_and(|t| t > terrain_h(p.x, p.z) + 0.12 && t > p.y - 0.6) {
            return Ground::Wood;
        }
        if wet && h - terrain_h(p.x, p.z) > 0.04 && p.y < h + 0.15 {
            return Ground::Water;
        }
        if self.warm < -1.5 {
            return Ground::Snow;
        }
        let wet = r.weather.get().wet;
        if let Some(half) = self.way(world::to_abs2(q)) {
            // (a street is paved with cobbles, a path is trodden earth)
            if half > (worldsim::people::town::PATH + worldsim::people::town::STREET) * 0.5 {
                return Ground::Stone;
            }
            return if muddy(false, 0.0, wet, true) { Ground::Mud } else { Ground::Earth };
        }
        if world::terrain_normal(p.x, p.z).y < 0.74 {
            return Ground::Stone;
        }
        if h < 2.2 && self.air.sea > 0.05 {
            return Ground::Sand;
        }
        let (bed, water) = world::land(p.x, p.z);
        if muddy(water > 0.01, bed - water, wet, false) {
            return Ground::Mud;
        }
        let crowns = r.birds.borrow().as_ref().map_or(-1.0e9, |b| b.tops.top(p.x, p.z));
        if crowns > h + 4.0 { Ground::Leaves } else { Ground::Grass }
    }
    // the street or path somebody stands on: half its width
    fn way(&mut self, p: DVec2) -> Option<f32> {
        let cell = |p: DVec2| ((p.x.rem_euclid(LONG) / SQ) as i32 & 4095, (p.y.rem_euclid(LONG) / SQ) as i32 & 4095);
        if self.ways.is_none() {
            let mut m: HashMap<(i32, i32), Vec<Way>> = HashMap::new();
            for (a, b, w) in towns::get()?.ways() {
                let d = towns::off(a, b);
                let n = (d.length() / (SQ as f32 * 0.5)).ceil().max(1.0);
                let mut cells = vec![];
                for i in 0..=n as i32 {
                    let q = a + (d * (i as f32 / n)).as_dvec2();
                    cells.extend([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|c| cell(q + DVec2::new(c.0, c.1) * SQ * 0.3)));
                }
                cells.sort();
                cells.dedup();
                cells.into_iter().for_each(|c| m.entry(c).or_default().push((a, d, w * 0.5)));
            }
            self.ways = Some(m);
        }
        self.ways.as_ref()?.get(&cell(p))?.iter().filter(|(a, d, half)| { let q = towns::off(*a, p); let k = (q.dot(*d) / d.length_squared().max(1.0e-6)).clamp(0.0, 1.0); q.distance(*d * k) < *half }).map(|w| w.2).reduce(f32::max)
    }
    // water, trees and warmth around, four times a second
    fn surroundings(&mut self, n: &Now) {
        // (what blows and flows is as loud as for the one of them who hears it better)
        let mut air = Air::default();
        for k in 0..self.ears.len() {
            self.around(n, k);
            let a = self.air;
            air = Air { motors: a.motors, sea: a.sea.max(air.sea), river: a.river.max(air.river), leaves: a.leaves.max(air.leaves), sea_side: if a.sea >= air.sea { a.sea_side } else { air.sea_side }, river_side: if a.river >= air.river { a.river_side } else { air.river_side }, ..a };
        }
        self.air = air;
    }
    fn around(&mut self, n: &Now, k: usize) {
        let Ear { at: e, right, .. } = self.ears[k];
        let day = n.r.year.get()[0];
        self.warm = wild::warmth(e.x, e.z, day);
        let mut to = Vec3::ZERO;
        let mut near = f32::MAX;
        for k in 0..12 {
            let (s, c) = (k as f32 / 12.0 * TAU).sin_cos();
            for d in [0.0f32, 12.0, 30.0, 60.0, 110.0, 180.0, 280.0] {
                let f = birds::floor(e.x + s * d, e.z + c * d);
                if f.1 && f.0 < 0.6 {
                    near = near.min(d);
                    to += Vec3::new(s, 0.0, c) / (20.0 + d);
                    break;
                }
            }
        }
        let up = (e.y - birds::floor(e.x, e.z).0).max(0.0);
        // far out there is no surf, only water
        let out = birds::floor(e.x, e.z);
        let open = if out.1 && out.0 < 0.6 { 0.45 } else { 1.0 };
        self.air.sea = if near == f32::MAX { 0.0 } else { open / (1.0 + ((near + up) / 55.0).powi(2)) };
        self.air.sea_side = to.normalize_or(Vec3::Y).dot(right);
        (self.air.river, self.air.river_side) = (0.0, 0.0);
        if let Some(v) = world::river_at(e.x, e.z) {
            let d = v.bank.max(0.0) + up;
            // a steep one roars, a lazy one is hardly heard; high water is louder
            let fast = (0.22 + (v.fall * 1000.0).max(0.0).sqrt() * 0.10).min(1.0) * (v.half / 6.0).clamp(0.3, 1.2) * (1.0 + 0.6 * n.r.weather.get().river);
            self.air.river = fast / (1.0 + (d / 22.0).powi(2));
            self.air.river_side = if v.bank < 0.0 { 0.0 } else { Vec3::new(v.mid[0] - e.x, 0.0, v.mid[1] - e.z).normalize_or(Vec3::Y).dot(right) };
        }
        if let Some(b) = n.r.birds.borrow().as_ref() {
            let many = (0..16).filter(|k| {
                let (a, d) = (*k as f32 * 2.4, 7.0 + 2.2 * *k as f32);
                let (x, z) = (e.x + a.sin() * d, e.z + a.cos() * d);
                b.tops.top(x, z) > terrain_h(x, z) + 4.0
            });
            self.air.leaves = many.count() as f32 / 16.0;
        }
        // (by where it is heard from: in free flight that is not where the player stands)
        self.ears[k].roof = inside::at(Vec2::new(e.x, e.z), e.y).is_some();
    }
    // something hits the ground at p. hit: see motes.rs. Indoors nothing flies up
    fn stir(&mut self, p: Vec3, g: Ground, hit: f32, r: &Renderer) {
        if inside::at(Vec2::new(p.x, p.z), p.y).is_none() {
            self.stirred.extend(motes::Stir::of(p, g, hit, r.weather.get().wet));
        }
    }
    // vehicles: engines and wheels all the time, hooves one by one, and what bangs
    fn motors(&mut self, n: &Now) {
        let ears: Vec<Vec3> = self.ears.iter().map(|e| e.at).collect();
        let (all, bangs) = crate::roads::with(|r| (r.noises(&ears, 70.0), std::mem::take(&mut r.bangs)));
        if n.still || n.dt <= 0.0 {
            self.air.motors.iter_mut().for_each(|m| (m.loud, m.rolls) = (0.0, 0.0));
            return;
        }
        // who is heard keeps their voice; a voice falls silent before it is somebody else's
        let heard = &all[..all.len().min(MOTORS)];
        for k in 0..MOTORS {
            let (id, quiet) = self.slots[k];
            if !heard.iter().any(|h| h.id == id) {
                (self.air.motors[k].loud, self.air.motors[k].rolls) = (0.0, 0.0);
                self.slots[k].1 = quiet + n.dt;
                let new = heard.iter().find(|h| self.slots.iter().all(|s| s.0 != h.id));
                if let Some(h) = new.filter(|_| id == 0 || quiet > 0.4) { self.slots[k] = (h.id, 0.0) }
            }
        }
        for h in heard {
            let (Some(k), Some(ear)) = (self.slots.iter().position(|s| s.0 == h.id), self.near(h.at)) else { continue };
            self.slots[k].1 = 0.0;
            let (to, sort) = (h.at - ear.at, h.make.sort());
            let d = to.length();
            let g = if h.own && d < 9.0 { 0.55 } else { 1.0 / (1.0 + (d / 9.0).powi(2)) };
            let heavy = sort.kg > 2200.0;
            // (four cylinders, six in what is heavy; they got quieter with the years)
            let old = ((1965.0 - sort.years.0 as f32) / 60.0).clamp(0.0, 1.0);
            let engine = h.rpm > 0.0;
            self.air.motors[k] = Motor {
                loud: if engine { g * (0.20 + 0.22 * h.gas + 0.12 * old + 0.12 * heavy as u32 as f32) } else { 0.0 },
                hz: if engine { h.rpm / 60.0 * if heavy { 3.0 } else { 2.0 } } else { self.air.motors[k].hz },
                gas: h.gas,
                old: if engine { old } else { 1.0 },
                rolls: g * (h.v / if engine { 28.0 } else { 7.0 }).min(1.2) * if h.make.sort().kg < 40.0 { 0.03 } else { 0.30 },
                fast: h.v,
                side: to.dot(ear.right) / d.max(2.5) * 0.9,
            };
        }
        // a walk has four beats, a trot two
        self.hoofs.retain(|id, _| all.iter().any(|h| h.id == *id));
        for h in all.iter().filter(|h| matches!(h.make.sort().pull, crate::cars::Pull::Horses(_)) && h.v > 0.25).take(4) {
            let two = matches!(h.make.sort().pull, crate::cars::Pull::Horses(k) if k > 1);
            let p = self.hoofs.entry(h.id).or_insert(0.0);
            *p += h.v / if h.v < 2.3 { 0.45 } else { 1.15 } * if two { 1.7 } else { 1.0 } * n.dt;
            if *p >= 1.0 {
                *p = self.dice.in_(-0.12, 0.12);
                let (f, l) = (self.dice.in_(0.86, 1.16), self.dice.in_(0.7, 1.0));
                let c = Cry::new().with(Whistle, 0.0, 0.045, 820.0 * f, 610.0 * f, 0.34 * l, 0.02).with(Whistle, 0.0, 0.07, 210.0 * f, 130.0, 0.30 * l, 0.02).with(Hiss(1.6), 0.0, 0.03, 2300.0 * f, 1500.0, 0.30 * l, 0.02);
                self.say(h.at, c, 0.8, 9.0, false);
            }
        }
        use crate::roads::Bang;
        for (at, b) in bangs {
            let c = Cry::new();
            let (c, loud, reach) = match b {
                Bang::Door => (c.with(Hiss(3.0), 0.0, 0.03, 1900.0, 1500.0, 0.3, 0.05).with(Whistle, 0.03, 0.13, 125.0, 70.0, 0.8, 0.02).with(Hiss(0.8), 0.03, 0.08, 700.0, 350.0, 0.6, 0.02), 0.8, 7.0),
                Bang::Horn(t) => { let f = 440.0 / (0.8 + 0.2 * t); (c.with(Throat(1100.0, 2300.0, 0.05), 0.0, 0.5, f, f, 0.55, 0.05).with(Throat(1300.0, 2600.0, 0.05), 0.0, 0.5, f * 1.25, f * 1.25, 0.45, 0.05), 1.0, 25.0) }
                Bang::Call => (c.with(Throat(600.0, 1200.0, 0.3), 0.0, 0.22, 170.0, 230.0, 0.7, 0.2).with(Throat(700.0, 1100.0, 0.3), 0.24, 0.3, 220.0, 140.0, 0.6, 0.2), 0.9, 12.0),
                Bang::Crash(v) => {
                    let h = (v / 7.0).clamp(0.12, 1.3);
                    let mut c = c.with(Whistle, 0.0, 0.22, 95.0, 45.0, 1.0 * h, 0.01).with(Hiss(0.6), 0.0, 0.30, 1500.0, 500.0, 0.9 * h, 0.01);
                    // tin, and from some speed on glass
                    for _ in 0..if v > 4.0 { 8 } else { 3 } {
                        let f = self.dice.in_(900.0, if v > 4.0 { 5200.0 } else { 2200.0 });
                        c = c.with(Hiss(6.0), self.dice.in_(0.0, 0.35), self.dice.in_(0.04, 0.16), f, f * 0.9, self.dice.in_(0.15, 0.4) * h, 0.02);
                    }
                    (c, 1.0, 22.0)
                }
            };
            self.say(at, c, loud, reach, false);
        }
    }
    // (it runs with the sound switched off too: the picture answers by the same events)
    pub fn tick(&mut self, n: Now) {
        self.ears.resize(n.who.iter().flatten().count(), Ear::default());
        n.who.iter().flatten().zip(&mut self.ears).for_each(|(h, e)| (e.at, e.right) = (h.eye, h.right));
        let first = self.ears.first().copied().unwrap_or_default();
        self.look -= n.dt;
        if self.look <= 0.0 && !n.still {
            self.look = 0.25;
            self.surroundings(&n);
        }
        let w = n.r.weather.get();
        let all = self.trying.heard(n.loud, n.still, Instant::now());
        let night = !(5.5..20.0).contains(&n.hour);
        self.motors(&n);
        let a = &mut self.air;
        a.all = all;
        // higher up, by the sea and with a front the wind is stronger
        let force = 0.38 + 0.25 * w.cloud + 0.35 * w.rain + 0.22 * a.sea + ((first.at.y - 250.0) / 1500.0).clamp(0.0, 0.5);
        a.wind = force * n.r.params.borrow().get("wind").min(2.0);
        a.rain = w.rain;
        a.roof = self.ears.iter().all(|e| e.roof) as i32 as f32;
        a.crickets = if night { ((self.warm - 11.0) / 8.0).clamp(0.0, 1.0) * (1.0 - w.rain * 3.0).max(0.0) * (1.0 - a.sea) } else { 0.0 };
        if let Ok(mut p) = self.post.lock() {
            p.air = *a;
        }
        if n.still || n.dt <= 0.0 {
            return;
        }
        for (k, h) in n.who.iter().flatten().enumerate() {
            let Some(p) = h.player else { continue };
            if k == 1 {
                std::mem::swap(&mut self.own, &mut self.second);
            }
            self.roof = self.ears[k].roof;
            self.person(p, &n);
            self.doing(p, &n);
            if k == 0 {
                self.things(p, n.r);
            } else {
                std::mem::swap(&mut self.own, &mut self.second);
            }
        }
        self.roof = first.roof;
        self.folk(&n);
        self.doors();
        if let Some(b) = n.r.birds.borrow().as_ref() {
            for o in &b.all {
                let name = b.kinds[o.kind].name.as_str();
                if (name == "barn_owl") == night && self.dice.next() < n.dt * 0.2 {
                    // (looked at every five seconds, that is often enough for the dice)
                    let c = bird(name, &mut self.dice);
                    self.calls(c, 5.0, o.body, 0.75, 26.0);
                }
            }
            for (name, at) in b.fauna.about() {
                // the wild ones keep quiet while there is somebody near
                if self.dice.next() < n.dt * 0.2 && self.near(at).is_some_and(|e| at.distance(e.at) < 220.0) && (night || !matches!(name, "wolf" | "fox" | "lion" | "frogs")) && !(night && matches!(name, "chicken" | "goose")) {
                    let c = beast(name, &mut self.dice);
                    self.calls(c, 5.0, at, 0.85, if matches!(name, "wolf" | "lion" | "elephant") { 90.0 } else { 24.0 });
                }
            }
        }
    }
    fn calls(&mut self, c: Option<(Cry, f32)>, every: f32, at: Vec3, loud: f32, reach: f32) {
        if let Some((c, _)) = c.filter(|c| self.dice.next() < c.1 * every / 60.0) {
            self.say(at, c, loud, reach, false);
        }
    }
    // the player: steps, landings, falls, walls
    fn person(&mut self, p: &creator::Scene, n: &Now) {
        let t = p.world_touch_spheres();
        let feet = [0, 1].map(|i| Vec3::new(t[i][0], t[i][1], t[i][2]));
        let state = p.world_ragdoll_state();
        let mut me = self.own.me;
        let (down, jumped) = me.tick(feet, p.act.ground(), n.dt);
        self.own.me = me;
        // (whoever falls, lies or gets up moves their feet without stepping)
        let up = p.on_their_feet();
        if up {
            for i in (0..2).filter(|i| down[*i]) {
                let g = self.ground(feet[i], n.r, self.roof);
                let c = step(g, 0.30 + me.pace * 0.20, &mut self.dice);
                self.say(feet[i], c, 0.36, 7.0, self.roof);
                self.stir(feet[i], g, motes::step_hit(me.pace), n.r);
                // at a run the clothes go with every step
                if me.pace > 2.8 {
                    let c = cloth(0.6, &mut self.dice);
                    self.say(p.world_hips(), c, 0.30, 4.0, self.roof);
                }
            }
        }
        if let Some(long) = jumped.filter(|_| up) {
            let g = self.ground(feet[0], n.r, self.roof);
            let c = step(g, 1.0 + long * 1.2, &mut self.dice);
            self.say(feet[0], c, 0.5, 8.0, self.roof);
            self.stir(feet[0].lerp(feet[1], 0.5), g, 1.0 + long, n.r);
        }
        // a body that falls and is stopped
        let y = p.world_hips().y;
        let v = self.own.hips.replace(y).map_or(0.0, |was| (y - was) / n.dt);
        if state == "fall" && self.own.fell < -1.6 && v > self.own.fell * 0.35 && v > -30.0 {
            let c = thud(60.0, -self.own.fell, &mut self.dice);
            self.say(p.world_hips(), c, 0.7, 9.0, self.roof);
            let at = p.world_hips().with_y(p.act.ground());
            let g = self.ground(at, n.r, self.roof);
            self.stir(at, g, motes::FALL, n.r);
        }
        self.own.fell = if v.abs() < 40.0 { v } else { 0.0 };
        self.own.bumped -= n.dt;
        let hard = p.stage.bump.length();
        if hard > 1.5 && self.own.bumped <= 0.0 {
            self.own.bumped = 0.5;
            let c = thud(35.0, hard, &mut self.dice);
            self.say(p.world_hips(), c, 0.55, 8.0, self.roof);
        }
    }
    // what the player does besides walking: every deed, the cloth, hands that are at something for a while
    fn doing(&mut self, p: &creator::Scene, n: &Now) {
        let at = p.world_hips();
        let t = p.world_touch_spheres();
        let feet = Vec3::new(t[0][0], t[0][1], t[0][2]);
        let mut seen = self.own.deeds;
        for d in p.act.deeds.since(&mut seen) {
            let g = self.ground(feet, n.r, self.roof);
            let c = deed(d, g, &mut self.dice);
            self.say(at, c, 0.45, 6.0, self.roof);
            if let Deed::Set(kg) = d {
                // (a step ahead of them)
                let way = p.world_facing();
                let put = feet + Vec3::new(way.sin(), 0.0, way.cos()) * 0.5;
                self.stir(put.with_y(p.act.ground()), g, motes::heavy_hit(kg), n.r);
            }
        }
        self.own.deeds = seen;
        let mut body = self.own.body;
        let stir = body.tick(p.place, p.world_facing(), n.dt);
        self.own.body = body;
        if let Some(hard) = stir.filter(|_| p.on_their_feet()) {
            let c = cloth(hard, &mut self.dice);
            self.say(at, c, 0.35, 4.0, self.roof);
        }
        self.own.busy -= n.dt;
        if self.own.busy > 0.0 {
            return;
        }
        let hands = &p.act.hands;
        if hands.rummages() || p.bags.digging() || p.bags.handling() {
            // (in furniture it knocks on wood, in a bag things clink)
            let wood = hands.at.is_some() && hands.rummages();
            let c = rummage(wood, &mut self.dice);
            self.say(at, c, 0.35, 4.0, self.roof);
            self.own.busy = self.dice.in_(0.35, 0.6);
        } else if hands.drags().is_some() && body.pace > 0.15 {
            let g = self.ground(feet, n.r, self.roof);
            let c = scrape(g, &mut self.dice);
            self.say(at, c, 0.45, 7.0, self.roof);
            self.own.busy = 0.28;
        }
    }
    // the steps of those close by
    fn folk(&mut self, n: &Now) {
        let mut near: Vec<(f32, &npc::Npc)> = n.npcs.npcs.iter().filter(|p| !p.hidden).map(|p| (self.near(p.scene.world_hips()).map_or(f32::MAX, |e| p.scene.world_hips().distance(e.at)), p)).filter(|p| p.0 < 16.0).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(6);
        self.others.retain(|k, _| near.iter().any(|p| p.1.id == *k));
        self.worked.retain(|k, _| near.iter().any(|p| p.1.id == *k));
        self.quiet -= n.dt;
        for (far, p) in near {
            let roofed = || inside::at(p.scene.place, p.scene.act.ground()).is_some();
            if let Some(d) = others_hands(&mut self.worked, p.id, &p.scene.act.deeds, far, &mut self.quiet) {
                let c = deed(d, Ground::Wood, &mut self.dice);
                self.say(p.scene.world_hips(), c, 0.20, 3.0, roofed());
            }
            let t = p.scene.world_touch_spheres();
            let feet = [0, 1].map(|i| Vec3::new(t[i][0], t[i][1], t[i][2]));
            let floor = p.scene.act.ground();
            let f = self.others.entry(p.id).or_default();
            let (down, _) = f.tick(feet, floor, n.dt);
            let pace = f.pace;
            for i in (0..2).filter(|i| down[*i] && p.scene.on_their_feet()) {
                let roofed = roofed();
                let g = self.ground(feet[i], n.r, roofed);
                let c = step(g, 0.28 + pace * 0.20, &mut self.dice);
                self.say(feet[i], c, 0.26, 5.0, roofed);
                self.stir(feet[i], g, motes::step_hit(pace), n.r);
            }
        }
    }
    fn doors(&mut self) {
        let now = inside::angles();
        let heard = swung(&self.doors, &now, inside::ajar);
        self.doors = now.into_iter().collect();
        for (k, shut) in heard {
            if let Some((hinge, along, _, y)) = inside::gate(k) {
                let at = hinge + along * 0.8;
                let at = Vec3::new(at.x, y + 1.0, at.y);
                self.say(at, latch(shut), 0.6, 8.0, self.near(at).is_some_and(|e| e.roof));
            }
        }
    }
    // things that were falling and lie now
    fn things(&mut self, p: &creator::Scene, r: &Renderer) {
        self.drops.resize(p.stage.items.len(), 0.0);
        let mut hit = vec![];
        for (i, it) in p.stage.items.iter().enumerate() {
            let v = if it.loose() && !it.still { it.v.y } else { 0.0 };
            let was = std::mem::replace(&mut self.drops[i], v);
            if was < -1.1 && v > was * 0.4 && it.loose() && self.near(it.at).is_some_and(|e| it.at.distance_squared(e.at) < 900.0) {
                hit.push((it.at, it.kind.kg, -was));
            }
        }
        for (at, kg, v) in hit.into_iter().take(6) {
            self.roof = self.near(at).is_some_and(|e| e.roof);
            let c = thud(kg, v, &mut self.dice);
            self.say(at, c, 0.5, 7.0, self.roof);
            // (not what came to lie on a table or a roof)
            let (floor, water) = birds::floor(at.x, at.z);
            if at.y - floor < 0.4 {
                let g = if water && floor > terrain_h(at.x, at.z) + 0.04 { Ground::Water } else { self.ground(at.with_y(floor), r, self.roof) };
                self.stir(at.with_y(floor), g, motes::heavy_hit(kg), r);
            }
        }
    }
    // everything counts from somewhere else now, or somebody was put down elsewhere
    pub fn moved(&mut self) {
        (self.own.me, self.own.body) = (Feet::default(), Body::default());
        (self.second.me, self.second.body, self.second.hips, self.second.fell) = (Feet::default(), Body::default(), None, 0.0);
        self.others.clear();
        self.worked.clear();
        self.stirred.clear();
        self.drops.clear();
        (self.own.hips, self.own.fell, self.look) = (None, 0.0, 0.0);
    }
}
// What one of the others does with their hands that is heard now: only work, only close by, and not one on top of the other.
// Whoever comes near has done nothing yet
fn others_hands(seen: &mut HashMap<u32, u32>, who: u32, deeds: &creator::act::Deeds, far: f32, quiet: &mut f32) -> Option<Deed> {
    let met = seen.contains_key(&who);
    let new = deeds.since(seen.entry(who).or_insert(0)).filter(|d| matches!(d, Deed::Work(_))).last();
    let new = new.filter(|_| met && far < HANDS_FAR && *quiet <= 0.0)?;
    *quiet = HANDS_QUIET;
    Some(new)
}
const HANDS_FAR: f32 = 10.0;
const HANDS_QUIET: f32 = 1.2;
// the doors that came open or shut since the last picture. One that is met for the first time stood as it was left: shut, or ajar
fn swung(was: &HashMap<inside::Key, f32>, now: &[(inside::Key, f32)], ajar: impl Fn(inside::Key) -> f32) -> Vec<(inside::Key, bool)> {
    let changed = |(k, a): &(inside::Key, f32)| {
        let was = was.get(k).copied().unwrap_or_else(|| ajar(*k));
        ((was == 0.0) != (*a == 0.0)).then_some((*k, *a == 0.0))
    };
    now.iter().filter_map(changed).collect()
}
impl Drop for Sound {
    fn drop(&mut self) {
        if let Ok(mut p) = self.post.lock() {
            p.end = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const RATE: f32 = 48000.0;
    fn wav(name: &str, s: &[[f32; 2]]) {
        let Ok(dir) = std::env::var("WAV") else { return };
        std::fs::create_dir_all(&dir).unwrap();
        let data: Vec<u8> = s.iter().flatten().flat_map(|x| ((x * 32767.0) as i16).to_le_bytes()).collect();
        let mut o = b"RIFF".to_vec();
        o.extend((36 + data.len() as u32).to_le_bytes());
        o.extend(b"WAVEfmt ");
        o.extend(16u32.to_le_bytes());
        o.extend([1u16, 2].iter().flat_map(|v| v.to_le_bytes()));
        o.extend([48000u32, 192000].iter().flat_map(|v| v.to_le_bytes()));
        o.extend([4u16, 16].iter().flat_map(|v| v.to_le_bytes()));
        o.extend(b"data");
        o.extend((data.len() as u32).to_le_bytes());
        o.extend(data);
        std::fs::write(format!("{dir}/{name}.wav"), o).unwrap();
    }
    // the lowest step can be heard, each step is louder than the one before, and from where it starts on nothing is changed
    #[test]
    fn sound_volume() {
        assert_eq!(gain(0.0), 0.0);
        assert!(gain(0.1) > 0.04);
        for i in 0..10 {
            assert!(gain((i + 1) as f32 / 10.0) > gain(i as f32 / 10.0) * 1.2, "step {i}");
        }
        for x in [0.7, 0.8, 1.0f32] {
            assert!((gain(x) - x * x * 1.4).abs() < 1.0e-5);
        }
        assert!((gain(0.6999) - gain(0.7)).abs() < 1.0e-3, "no jump");
        for i in 1..=10 {
            let x = i as f32 / 10.0;
            println!("{:3} %: {:6.1} dB, before {:6.1} dB", i * 10, 20.0 * (gain(x) / 1.4).log10(), 40.0 * x.log10());
        }
    }
    // loudest, and how loud on the whole
    fn level(s: &[[f32; 2]]) -> (f32, f32) {
        assert!(s.iter().flatten().all(|x| x.is_finite()), "not a number");
        (s.iter().flatten().fold(0.0, |a, x| a.max(x.abs())), (s.iter().flatten().map(|x| x * x).sum::<f32>() / (2 * s.len()) as f32).sqrt())
    }
    fn hear(air: Air, cries: &[(f32, Cry)], secs: f32) -> Vec<[f32; 2]> {
        let mut m = Mixer::new(RATE);
        m.to = air.list();
        m.now = m.to;
        for (wait, cry) in cries {
            m.say(Said { cry: *cry, wait: *wait, gain: [0.5; 2], dull: 15000.0 });
        }
        (0..(secs * RATE) as usize).map(|_| m.next()).collect()
    }
    // An engine is heard, higher with more turns, and neither it nor five at once are too much. SAVE: out/engine.wav, to listen to
    #[test]
    fn sound_engines() {
        let one = |rpm: f32, gas: f32, fast: f32| Motor { loud: 0.11 + 0.12 * gas, hz: rpm / 30.0, gas, old: 0.2, rolls: 0.16 * fast / 28.0, fast, side: 0.0 };
        let run = |l: &[(Motor, f32)], n: usize| {
            let mut m = Mixer::new(RATE);
            (m.to[0], m.now[0]) = (0.7, 0.7);
            let mut o = vec![];
            for (a, secs) in l {
                m.motors.iter_mut().take(n).for_each(|m| m.0 = a.list());
                o.extend((0..(secs * RATE) as usize).map(|_| m.next()));
            }
            o
        };
        let turns = |s: &[[f32; 2]]| s.windows(2).filter(|w| w[0][0] <= 0.0 && w[1][0] > 0.0).count();
        let (idle, high) = (run(&[(one(800.0, 0.0, 0.0), 2.0)], 1), run(&[(one(4500.0, 1.0, 20.0), 2.0)], 1));
        let (a, b, c) = (level(&idle), level(&high), level(&run(&[(one(5000.0, 1.0, 40.0), 2.0)], MOTORS)));
        println!("RESULT standing {a:?} with {} turns, at full gas {b:?} with {}, five at once {c:?}", turns(&idle), turns(&high));
        assert!(a.1 > 0.004 && b.1 > a.1 * 1.5 && c.0 < 0.98 && turns(&high) > turns(&idle));
        assert!(level(&run(&[(Motor::default(), 1.0)], MOTORS)).0 < 1.0e-3);
        if std::env::var("SAVE").is_ok() {
            let mut l = vec![(one(800.0, 0.0, 0.0), 1.5)];
            for g in 0..3 { for k in 0..20 { let x = k as f32 / 20.0; l.push((one(1500.0 + 3000.0 * x, 0.9, (g as f32 + x) * 8.0), 0.11)) } }
            l.push((one(2300.0, 0.25, 22.0), 2.0));
            l.push((one(900.0, 0.0, 3.0), 1.5));
            let s: Vec<i16> = run(&l, 1).iter().flatten().map(|x| (x * 32000.0) as i16).collect();
            let mut o = b"RIFF".to_vec();
            o.extend((36 + s.len() as u32 * 2).to_le_bytes());
            o.extend(b"WAVEfmt ");
            o.extend(16u32.to_le_bytes());
            [1u16, 2].iter().for_each(|x| o.extend(x.to_le_bytes()));
            [RATE as u32, RATE as u32 * 4].iter().for_each(|x| o.extend(x.to_le_bytes()));
            [4u16, 16].iter().for_each(|x| o.extend(x.to_le_bytes()));
            o.extend(b"data");
            o.extend((s.len() as u32 * 2).to_le_bytes());
            o.extend(bytemuck::cast_slice::<i16, u8>(&s));
            std::fs::write("out/engine.wav", o).unwrap();
        }
    }
    // rain, rivers and steps are as loud on a card that runs fast as on one that does not
    #[test]
    fn sound_rates() {
        let q = Air { all: 0.7, ..Default::default() };
        let c = step(Ground::Stone, 1.0, &mut Dice(5));
        let loud = |a: Air, c: Option<Cry>, rate: f32| {
            let mut m = Mixer::new(rate);
            m.to = a.list();
            m.now = m.to;
            c.into_iter().for_each(|cry| m.say(Said { cry, wait: 0.0, gain: [0.5; 2], dull: 15000.0 }));
            let secs = if c.is_some() { 0.2 } else { 8.0 };
            level(&(0..(secs * rate) as usize).map(|_| m.next()).collect::<Vec<_>>()).1
        };
        for (n, a, c) in [("rain", Air { rain: 0.8, ..q }, None), ("river", Air { river: 0.7, ..q }, None), ("step", Air { all: 1.0, ..Default::default() }, Some(c))] {
            let usual = loud(a, c, 48000.0);
            for rate in [44100.0, 96000.0, 192000.0] {
                let l = loud(a, c, rate);
                println!("{n:6} {rate:>6}: {:.2} of what it is at 48000", l / usual);
                assert!((l / usual - 1.0).abs() < 0.15, "{n} at {rate}: {l} and {usual}");
            }
        }
    }
    #[test]
    fn sound_weather() {
        let q = Air { all: 0.7, ..Default::default() };
        assert_eq!(level(&hear(q, &[], 0.5)).0, 0.0, "nothing to hear is silence");
        let all = [
            ("wind", Air { wind: 0.5, ..q }),
            ("storm", Air { wind: 1.4, leaves: 1.0, rain: 1.0, ..q }),
            ("wood", Air { wind: 0.5, leaves: 1.0, ..q }),
            ("rain", Air { rain: 0.8, ..q }),
            ("rain_indoors", Air { rain: 0.8, roof: 1.0, ..q }),
            ("sea", Air { sea: 1.0, ..q }),
            ("river", Air { river: 0.7, ..q }),
            ("night", Air { crickets: 1.0, wind: 0.2, ..q }),
        ];
        let l: HashMap<&str, (f32, f32)> = all.iter().map(|(n, a)| { let s = hear(*a, &[], 14.0); wav(n, &s); let l = level(&s); println!("{n:14} loudest {:.3}, on the whole {:.4}", l.0, l.1); (*n, l) }).collect();
        for (n, l) in &l {
            assert!(l.0 < 0.95 && l.1 > 0.003 && l.1 < 0.3, "{n}: {l:?}");
        }
        assert!(l["rain_indoors"].1 < l["rain"].1 * 0.7 && l["storm"].1 > l["wind"].1 * 1.5);
        // with everything at once and as loud as it goes it stays within bounds
        let c = step(Ground::Stone, 2.0, &mut Dice(5));
        let s = hear(Air { all: 1.0, wind: 1.5, leaves: 1.0, rain: 1.0, sea: 1.0, river: 1.2, crickets: 1.0, ..q }, &vec![(0.0, c); 60], 2.0);
        assert!(level(&s).0 <= 1.0);
        // turned off it ends, voices and all
        let mut m = Mixer::new(RATE);
        m.now = Air { wind: 1.0, ..q }.list();
        m.say(Said { cry: c, wait: 1.0e6, gain: [0.5; 2], dull: 15000.0 });
        (0..(8.0 * RATE) as usize).for_each(|_| { m.next(); });
        assert!(m.next() == [0.0; 2] && m.voices.is_empty());
    }
    // while there is no card to play it, nothing piles up (with a card it is played, silently here)
    #[test]
    fn sound_no_card() {
        let post = Arc::new(Mutex::new(Post::default()));
        let p = post.clone();
        let t = std::thread::spawn(move || play(p));
        std::thread::sleep(std::time::Duration::from_millis(300));
        post.lock().unwrap().said.push(Said { cry: latch(true), wait: 0.0, gain: [0.0; 2], dull: 15000.0 });
        // another card is looked for after five seconds and a bit
        std::thread::sleep(std::time::Duration::from_millis(6500));
        assert!(post.lock().unwrap().said.is_empty());
        post.lock().unwrap().end = true;
        t.join().unwrap();
    }
    #[test]
    fn sound_voices() {
        let mut d = Dice(77);
        let mut all: Vec<(String, Cry)> = vec![];
        for g in [Ground::Grass, Ground::Leaves, Ground::Earth, Ground::Mud, Ground::Stone, Ground::Sand, Ground::Snow, Ground::Wood, Ground::Water] {
            all.push((format!("step_{g:?}"), step(g, 0.6, &mut d)));
            all.push((format!("drag_{g:?}"), scrape(g, &mut d)));
            all.push((format!("jump_{g:?}"), deed(Deed::Jump, g, &mut d)));
        }
        // every deed there is, with something light and something heavy
        for what in [Deed::Jump, Deed::Climb, Deed::Rustle, Deed::Take(0.1), Deed::Take(40.0), Deed::Set(0.1), Deed::Set(40.0), Deed::Stow(0.3, true), Deed::Stow(20.0, false), Deed::Fetch(0.3, false), Deed::Fetch(20.0, true), Deed::Cupboard, Deed::Bag, Deed::Shove, Deed::Hold, Deed::Shut, Deed::Chew, Deed::Work(AtWork::Table), Deed::Work(AtWork::Shelf), Deed::Work(AtWork::Ground)] {
            all.push((format!("deed_{what:?}"), deed(what, Ground::Wood, &mut d)));
        }
        all.extend([("cloth_turn".into(), cloth(0.6, &mut d)), ("rummage_bag".into(), rummage(false, &mut d)), ("rummage_wood".into(), rummage(true, &mut d))]);
        all.extend([("door_opens".into(), latch(false)), ("door_shuts".into(), latch(true)), ("thud".into(), thud(3.0, 3.0, &mut d)), ("body".into(), thud(60.0, 4.0, &mut d))]);
        // every bird there is has a voice
        for n in ["barn_owl", "barn_swallow", "golden_eagle", "grey_heron", "herring_gull", "mallard", "raven", "robin", "scarlet_macaw", "white_stork"] {
            all.push((n.into(), bird(n, &mut d).expect(n).0));
        }
        let kinds: Vec<&str> = birds::fauna::Fauna::kinds().collect();
        for n in ["cattle", "sheep", "goat", "pig", "horse", "dog", "cat", "wolf", "fox", "lion", "elephant", "monkey", "chicken", "goose", "frogs", "seal"] {
            assert!(kinds.contains(&n) || ["chicken", "goose", "frogs"].contains(&n), "no animal is called {n}");
            all.push((n.into(), beast(n, &mut d).expect(n).0));
        }
        for (n, c) in all {
            let reps: Vec<(f32, Cry)> = if n.starts_with("step") { (0..6).map(|i| (i as f32 * 0.5, c)).collect() } else { vec![(0.0, c)] };
            let secs = reps.last().unwrap().0 + c.long() + 0.1;
            let s = hear(Air { all: 1.0, ..Default::default() }, &reps, secs);
            wav(&n, &s);
            let l = level(&s);
            println!("{n:16} {:.2} s, loudest {:.3}", c.long(), l.0);
            assert!(l.0 > 0.02 && l.0 < 0.95, "{n}: {l:?}");
            assert!(level(&s[s.len() - 480..]).0 < 0.02, "{n} does not end");
        }
    }
    // no creak from a door that only stands ajar
    #[test]
    fn sound_doors() {
        let ajar = |k: inside::Key| if k.1 == 1 { 0.8 } else { 0.0 };
        let (shut, open) = ((7, 0), (7, 1));
        let mut was = HashMap::new();
        assert!(swung(&was, &[(open, 0.8)], ajar).is_empty(), "walking up to an open door is silent");
        assert_eq!(swung(&was, &[(shut, 0.3)], ajar), [(shut, false)], "a shut one that is pushed is heard");
        was.extend([(shut, 0.3), (open, 0.8)]);
        assert_eq!(swung(&was, &[(shut, 0.0), (open, 0.0)], ajar), [(shut, true), (open, true)]);
    }
    // setting off and turning round are heard once, standing and walking on are not
    #[test]
    fn sound_cloth() {
        for fps in [30.0f32, 144.0] {
            let mut b = Body::default();
            let mut run = |secs: f32, pace: f32, turn: f32, at: &mut Vec2, way: &mut f32| (0..(secs * fps) as usize).filter(|_| {
                at.x += pace / fps;
                *way = crate::human::motion::wrap(*way + turn / fps);
                b.tick(*at, *way, 1.0 / fps).is_some()
            }).count();
            let (mut at, mut way) = (Vec2::ZERO, 3.0);
            assert_eq!(run(1.0, 0.0, 0.0, &mut at, &mut way), 0, "standing still");
            assert_eq!(run(2.0, 1.5, 0.0, &mut at, &mut way), 1, "setting off at {fps} fps");
            assert_eq!(run(1.0, 0.0, 0.0, &mut at, &mut way), 0, "stopping");
            assert_eq!(run(1.0, 0.0, 4.0, &mut at, &mut way), 1, "turning round, across half a turn");
            at.x += 500.0;
            assert_eq!(run(0.5, 0.0, 0.0, &mut at, &mut way), 0, "put down elsewhere");
        }
    }
    #[test]
    fn sound_deeds_are_read_once() {
        let mut list = creator::act::Deeds::default();
        let mut seen = 0;
        assert_eq!(list.since(&mut seen).count(), 0);
        list.push(Deed::Jump);
        list.push(Deed::Take(1.0));
        assert!(list.since(&mut seen).eq([Deed::Jump, Deed::Take(1.0)]));
        assert_eq!(list.since(&mut seen).count(), 0);
        // more than it holds: the last eight
        (0..20).for_each(|k| list.push(Deed::Take(k as f32)));
        assert!(list.since(&mut seen).eq((12..20).map(|k| Deed::Take(k as f32))));
        // another one who has done nothing yet
        assert_eq!(creator::act::Deeds::default().since(&mut seen).count(), 0);
        assert_eq!(seen, 0);
    }
    #[test]
    fn sound_others_hands() {
        use creator::act::{work_of, Deeds};
        assert_eq!([4, 8, 9, 10, 12, 13, 14].map(work_of), [None, Some(AtWork::Table), Some(AtWork::Shelf), Some(AtWork::Shelf), Some(AtWork::Table), Some(AtWork::Ground), Some(AtWork::Ground)]);
        let (mut seen, mut quiet) = (HashMap::new(), 0.0);
        let (mut a, mut b) = (Deeds::default(), Deeds::default());
        a.push(Deed::Work(AtWork::Table));
        assert_eq!(others_hands(&mut seen, 1, &a, 3.0, &mut quiet), None, "done before they came near");
        assert_eq!(others_hands(&mut seen, 2, &b, 3.0, &mut quiet), None);
        a.push(Deed::Work(AtWork::Shelf));
        b.push(Deed::Work(AtWork::Table));
        assert_eq!(others_hands(&mut seen, 1, &a, 3.0, &mut quiet), Some(Deed::Work(AtWork::Shelf)));
        assert_eq!(others_hands(&mut seen, 2, &b, 3.0, &mut quiet), None, "too soon after the other");
        quiet = 0.0;
        assert_eq!(others_hands(&mut seen, 2, &b, 3.0, &mut quiet), None, "and not later either");
        a.push(Deed::Work(AtWork::Table));
        assert_eq!(others_hands(&mut seen, 1, &a, 12.0, &mut quiet), None, "too far off");
        a.push(Deed::Rustle);
        assert_eq!(others_hands(&mut seen, 1, &a, 3.0, &mut quiet), None, "not work");
    }
    #[test]
    fn sound_mud() {
        assert!(muddy(true, 0.1, 0.0, false), "the bank of a river");
        assert!(muddy(false, 0.0, 0.8, true), "a path in the rain");
        assert!(!muddy(false, 0.0, 0.1, true) && !muddy(true, 2.0, 0.8, false) && !muddy(false, 0.1, 0.8, false));
    }
    // what happens is heard soon: little is worked out ahead
    #[test]
    fn sound_delay() {
        use cpal::{BufferSize, SupportedBufferSize};
        let wide = SupportedBufferSize::Range { min: 16, max: 1 << 20 };
        for rate in [44100, 48000, 96000, 192000] {
            let BufferSize::Fixed(n) = ahead(rate, &wide) else { panic!("the usual buffer") };
            assert!(n * 1000 <= rate * AHEAD_MS && n * 1000 > rate * (AHEAD_MS - 1), "{n} at {rate}");
        }
        assert_eq!(ahead(48000, &SupportedBufferSize::Range { min: 2048, max: 4096 }), BufferSize::Fixed(2048));
        assert_eq!(ahead(48000, &SupportedBufferSize::Unknown), BufferSize::Default);
    }
    // somebody walks, runs and stands: as many steps as were made, at every frame rate
    #[test]
    fn sound_steps() {
        for (pace, every) in [(1.4f32, 0.55f32), (3.4, 0.36), (6.0, 0.30)] {
            for fps in [30.0f32, 60.0, 144.0] {
                let mut f = Feet::default();
                let mut n = 0;
                let secs = 10.0;
                for k in 0..(secs * fps) as usize {
                    let t = k as f32 / fps;
                    // each foot stands for one step and swings for the next
                    let foot = |off: f32| { let u = t / (2.0 * every) + off; let (i, r) = (u.floor(), u.fract()); let s = ((r - 0.5) * 2.0).clamp(0.0, 1.0); (i + s * s * (3.0 - 2.0 * s)) * pace * 2.0 * every };
                    let (down, jumped) = f.tick([Vec3::new(0.0, 0.09, foot(0.0)), Vec3::new(0.2, 0.09, foot(0.5))], 0.0, 1.0 / fps);
                    n += down.iter().filter(|d| **d).count();
                    assert!(jumped.is_none());
                }
                let want = secs / every;
                assert!((n as f32 - want).abs() <= 2.0, "{pace} m/s at {fps} fps: {n} steps, not {want}");
            }
        }
        // standing still, and a jump
        let mut f = Feet::default();
        let mut lands = 0;
        for k in 0..240 {
            let t = k as f32 / 60.0;
            let y = 0.09 + if (1.0..1.6).contains(&t) { 5.0 * (t - 1.0) * (1.6 - t) * 2.0 } else { 0.0 };
            let (down, j) = f.tick([Vec3::new(0.0, y, 0.0), Vec3::new(0.2, y, 0.0)], 0.0, 1.0 / 60.0);
            assert!(!down[0] && !down[1]);
            lands += j.is_some() as usize;
        }
        assert_eq!(lands, 1);
    }
    // silent while the world stands still, except just after the volume was set
    #[test]
    fn sound_trying() {
        let mut t = Trying::default();
        let start = Instant::now();
        let at = |s: f32| start + std::time::Duration::from_secs_f32(s);
        assert_eq!(t.heard(0.7, true, at(0.0)), 0.0, "the first one is not a change");
        assert_eq!(t.heard(0.8, true, at(1.0)), 0.8);
        assert_eq!(t.heard(0.8, true, at(2.9)), 0.8);
        assert_eq!(t.heard(0.8, true, at(3.1)), 0.0);
        assert_eq!(t.heard(0.8, false, at(4.0)), 0.8, "a world that runs is heard as ever");
    }
}
