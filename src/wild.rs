// What goes on by itself around the player: the year, the weather, and the birds that fit the place. Called once a frame by the game.
use super::*;
use crate::birds::Mind;

const MOST: usize = 16; // birds around the player

#[derive(Default)]
pub struct Wild {
    pub hours: f32, // since the start
    next: f32,
    seed: u32,
    said: std::collections::HashMap<String, u32>,
    older: f32, // so many years the trees are behind the date
}
// the air at a place: mean warmth of the year at its own height, half the swing of the year, millimetres of rain
pub fn air(x: f32, z: f32) -> (f32, f32, f32) {
    let m = landmap::M;
    let p = world::to_abs2(glam::Vec2::new(x, z));
    let (i, j) = (((p.x / 512.0).floor() as i32).rem_euclid(m), ((p.y / 512.0).floor() as i32).rem_euclid(m));
    let v = landmap::maps().m[(2 * m * m + j * m + i) as usize][0].to_le_bytes().map(|b| b as f32 / 255.0);
    (v[0] * 80.0 - 40.0 - 0.0065 * land(x, z).0.max(0.0), v[1] * 40.0, v[2] * v[2] * 5000.0)
}
// how warm it is there on a day of the year
pub fn warmth(x: f32, z: f32, day: f32) -> f32 {
    let a = air(x, z);
    a.0 + a.1 * ((day - 222.0) * 0.0172142).cos()
}
// how well a kind likes a place, and how many come together
fn likes(name: &str, x: f32, z: f32, day: f32) -> (f32, u32) {
    let (t, _, rain) = air(x, z);
    let (h, wet) = birds::floor(x, z);
    let round = |d: f32| (0..8).map(move |i| { let a = i as f32 * 0.785; birds::floor(x + a.sin() * d, z + a.cos() * d) });
    let near_water = round(25.0).filter(|f| f.1).count();
    let by_sea = h < 12.0 && round(220.0).filter(|f| f.1 && f.0 < 0.5).count() > 1;
    let summer = (105.0..270.0).contains(&day);
    let r = |a: f32, b: f32| (t > a && t < b) as u32 as f32;
    match name {
        "mallard" => (if wet && near_water < 8 { 1.2 * r(1.0, 20.0) } else { 0.0 }, 3),
        "herring_gull" => (if by_sea { 1.0 * r(-4.0, 17.0) } else { 0.0 }, 3),
        "grey_heron" => (if !wet && near_water > 2 { 0.8 * r(4.0, 24.0) } else { 0.0 }, 1),
        "robin" => (if !wet { 0.8 * r(3.0, 18.0) } else { 0.0 }, 1),
        "raven" => (if !wet { 0.5 * r(-12.0, 16.0) } else { 0.0 }, 2),
        "golden_eagle" => (if !wet { (if h > 220.0 { 0.6 } else { 0.12 }) * r(-8.0, 16.0) } else { 0.0 }, 1),
        "barn_owl" => (if !wet { 0.15 * r(6.0, 26.0) } else { 0.0 }, 1),
        "white_stork" => (if !wet && summer && h < 200.0 { 0.3 * r(8.0, 22.0) } else { 0.0 }, 2),
        "barn_swallow" => (if !wet && summer { 0.6 * r(6.0, 24.0) } else { 0.0 }, 4),
        "scarlet_macaw" => (if !wet && rain > 1400.0 { 1.2 * r(21.0, 40.0) } else { 0.0 }, 2),
        _ => (0.0, 1),
    }
}
// how well a kind likes to pass over a place in a flock
fn flies(name: &str, x: f32, z: f32, day: f32) -> f32 {
    let (t, _, rain) = air(x, z);
    let h = birds::floor(x, z).0;
    let round = |d: f32| (0..8).map(move |i| { let a = i as f32 * 0.785; birds::floor(x + a.sin() * d, z + a.cos() * d) });
    let water = round(250.0).filter(|f| f.1).count();
    let sea = round(400.0).filter(|f| f.1 && f.0 < 0.5).count();
    let summer = (105.0..270.0).contains(&day);
    let r = |a: f32, b: f32| (t > a && t < b) as u32 as f32;
    match name {
        // in summer where it is mild, in winter where it is hot
        "barn_swallow" => if summer { 0.9 * r(5.0, 24.0) } else { 0.8 * r(19.0, 40.0) },
        "white_stork" => if h > 600.0 { 0.0 } else if summer { 0.5 * r(8.0, 22.0) } else { 0.7 * r(19.0, 40.0) },
        "robin" => if summer { 0.0 } else { 0.4 * r(3.0, 18.0) },
        "herring_gull" => if sea > 0 { 1.0 * r(-6.0, 19.0) } else { 0.0 },
        "mallard" => if water > 0 { 0.8 * r(0.0, 21.0) } else { 0.15 * r(0.0, 18.0) },
        "grey_heron" => if water > 0 { 0.35 * r(4.0, 28.0) } else { 0.0 },
        "raven" => 0.6 * r(-14.0, 17.0),
        "golden_eagle" => (if h > 220.0 { 0.35 } else { 0.06 }) * r(-8.0, 18.0),
        "scarlet_macaw" => if rain > 1200.0 { 1.0 * r(20.0, 40.0) } else { 0.0 },
        _ => 0.0,
    }
}
impl Wild {
    fn dice(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.0
    }
    // the date goes on. The trees are a year older with every new one, or later all at once: that is much work (Renderer::grow)
    pub fn days(&mut self, r: &Renderer, days: f32, grow: bool) {
        let mut y = r.year.get();
        let on = y[0] - 1.0 + days;
        y[0] = on.rem_euclid(365.0) + 1.0;
        r.year.set(y);
        self.older += (on / 365.0).floor();
        if grow && self.older != 0.0 {
            r.grow(r.years.get() + std::mem::take(&mut self.older));
        }
    }
    // eye: where the player is; people: what birds keep away from
    pub fn step(&mut self, r: &Renderer, eye: Vec3, fwd: Vec3, people: &[Vec3], dt: f32) {
        // (asked once: it is set before the start or not at all)
        static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *OFF.get_or_init(|| std::env::var("WILD").is_ok_and(|v| v == "0")) {
            return;
        }
        // a day of the year passes in a minute, an hour of weather in twenty seconds
        self.hours += dt / 20.0;
        self.days(r, dt / 60.0, true);
        let y = r.year.get();
        let (_, _, mm) = air(eye.x, eye.z);
        let mut w = r.weather.get();
        w.step(dt, self.hours + 9.0, mm, warmth(eye.x, eye.z, y[0]) < 0.0);
        r.weather.set(w);
        let mut guard = r.birds.borrow_mut();
        let Some(b) = guard.as_mut() else { return };
        r.canopy.update(&r.gpu, world::to_abs(eye).as_vec3(), self.hours * 20.0);
        b.tops = r.canopy.tops.borrow().clone();
        for p in people {
            b.scare(*p);
        }
        b.leave(eye, 430.0);
        b.fauna.step(r, eye, people, y[0], dt);
        let light = r.sun.get().normalize_or(Vec3::Y).y > -0.02;
        b.flocks_step(eye, fwd, people.first().copied().unwrap_or(Vec3::splat(1.0e6)), light, &|n, x, z| flies(n, x, z, y[0]), dt);
        self.next -= dt;
        if self.next < 0.0 && b.all.len() < MOST && !b.kinds.is_empty() {
            self.next = 0.35;
            // somewhere around, not in front of one's nose
            let (a, d) = (self.dice() * std::f32::consts::TAU, 60.0 + 220.0 * self.dice());
            let at = glam::Vec2::new(eye.x + a.sin() * d, eye.z + a.cos() * d);
            let seen = (at - glam::Vec2::new(eye.x, eye.z)).normalize().dot(glam::Vec2::new(fwd.x, fwd.z)) > 0.3;
            let k = ((self.dice() * b.kinds.len() as f32) as usize).min(b.kinds.len() - 1);
            let name = b.kinds[k].name.clone();
            let (like, many) = likes(&name, at.x, at.y, y[0]);
            let have = b.all.iter().filter(|o| o.kind == k).count() as u32;
            if self.dice() < like && have < many.max(2) && !(seen && d < 150.0) && (birds::floor(at.x, at.y).1 || r.near_trunks(at, 12.0).len() < 2) {
                let n = 1 + (self.dice() * many as f32) as u32;
                let up = name == "barn_swallow" || name == "golden_eagle" || self.dice() < 0.4;
                for i in 0..n.min(many) {
                    let o = glam::Vec2::new(self.dice() - 0.5, self.dice() - 0.5) * (4.0 + 3.0 * n as f32) * if i == 0 { 0.0 } else { 1.0 };
                    let high = if up { b.usual(k) + 3.0 * i as f32 } else { 0.0 };
                    let yaw = self.dice() * 6.283;
                    let seed = (self.dice() * 1.0e9) as u32;
                    // the others of a group do not come down on water beside dry land (or the other way), and nobody inside a house
                    let p = at + o;
                    let (y, wet) = birds::floor(p.x, p.y);
                    if high <= 0.0 && (wet != birds::floor(at.x, at.y).1 || crate::towns::out_whole(p, y, 0.3, 0.5, 0.2) != glam::Vec2::ZERO) {
                        continue;
                    }
                    let n = b.add(k, at.x + o.x, at.y + o.y, yaw, high, seed);
                    // half of those that do not fly sit in a tree
                    if high <= 0.0 && seed % 2 == 0 && !birds::floor(at.x + o.x, at.y + o.y).1 {
                        if let Some(s) = b.grip(k).and_then(|g| perch::seat(r, at + o, 22.0, g, &b.tops, seed)) {
                            b.sit(n, s, true);
                        }
                    }
                }
                *self.said.entry(name).or_default() += n.min(many);
            }
        }
        // whoever wants to come down and can hold a branch looks for one first, three times out of four
        if let Some(i) = (0..b.all.len()).find(|i| b.all[*i].mind == Mind::Land && !b.all[*i].asked) {
            b.all[i].asked = true;
            let (k, home, seed) = (b.all[i].kind, b.home_of(i), (self.dice() * 1.0e9) as u32);
            if let (Some(g), true) = (b.grip(k), self.dice() < 0.75 && !birds::floor(home.x, home.y).1) {
                if let Some(s) = perch::seat(r, home, 26.0, g, &b.tops, seed) {
                    b.sit(i, s, false);
                }
            }
        }
        b.step(dt);
    }
    pub fn report(&self) -> String {
        let mut v: Vec<_> = self.said.iter().map(|(k, n)| format!("{n} {k}")).collect();
        v.sort();
        v.join(", ")
    }
}
