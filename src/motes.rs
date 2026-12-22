// Small life: what is in the air of a place and moves by itself. Smoke over the chimneys, leaves coming down, butterflies, midges and
// fireflies, breath on a cold day, dust where the sun comes in at a window.
// Nearly nothing here is kept from frame to frame: where everything is follows from the time, so the same moment gives the same picture. Only
// where people have trodden (footprints, birds put up) is remembered. All of it
// is one draw of small squares (motes.wgsl), laid over the finished scene against its depth. No textures.
use crate::sound::Ground;
use crate::{build, towns, world};
use glam::{DVec2, Mat4, Vec2, Vec3};

pub const MOST: usize = 4096; // squares in a frame
const PUFF: u32 = 0; // round and soft, turned to the camera
const DOT: u32 = 1; // small and sharp, turned to the camera
const LEAF: u32 = 2; // a pointed oval that lies as u and v say
const PRINT: u32 = 3; // the mark of a shoe, lying on the ground
// metres from the camera
const SMOKE_FAR: f32 = 220.0;
const LEAF_FAR: f32 = 32.0; // (farther off a leaf is under a pixel)
const DRIFT: f32 = 10.0; // as far as one is blown or sways from where it let go
const SMALL_FAR: f32 = 30.0; // butterflies, midges, fireflies, breath
const WIND: Vec3 = Vec3::new(0.93, 0.0, 0.37); // the way the trees lean (treewind.wgsl)

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Mote {
    at: [f32; 3], // counted from the camera
    kind: u32,
    colour: [f32; 4], // light that comes from it, and how much of what is behind it hides
    u: [f32; 4],      // a leaf: its long half; w: half the size of the others
    v: [f32; 4],      // a leaf: its short half; w: how soft it goes into what it touches (metres)
}

// what the game knows that the air needs, told once a frame
#[derive(Clone, Default)]
pub struct Now {
    pub hour: f32,
    pub warmth: f32,                 // degrees at the place today
    pub mm: f32,                     // rain in a year there
    pub inside: Option<u32>,         // the house the player is in
    pub heads: Vec<(Vec3, Vec3)>,    // of the people about: where, and the way the face looks
    pub wet: f32,                    // the ground, 0..1
    pub walkers: Vec<(u32, Vec3)>,   // everybody near: which one, and where their feet are
}
impl Now {
    pub fn of(r: &crate::Renderer, eye: Vec3, hour: f32, player: Option<&crate::creator::Scene>, npcs: &crate::npc::NpcManager) -> Now {
        let day = r.year.get()[0];
        let feet = |sc: &crate::creator::Scene| Vec3::new(sc.place.x, sc.act.ground(), sc.place.y);
        let walkers = player.into_iter().map(|p| (u32::MAX, feet(p))).chain(npcs.npcs.iter().enumerate().map(|(i, n)| (i as u32, feet(&n.scene))).filter(|w| w.1.distance_squared(eye) < MARK_FAR * MARK_FAR)).collect();
        let head = |sc: &crate::creator::Scene| {
            let way = sc.world_facing();
            (sc.world_hips() + Vec3::Y * 0.66, Vec3::new(way.sin(), 0.0, way.cos()))
        };
        Now {
            hour,
            warmth: crate::wild::warmth(eye.x, eye.z, day),
            mm: crate::wild::air(eye.x, eye.z).2,
            inside: player.and_then(|p| crate::inside::at(p.place, p.act.ground())).map(|i| i.0),
            // (the ones drawn in full have a head to breathe from)
            heads: player.into_iter().chain(npcs.npcs.iter().filter(|n| n.hero_slot.is_some()).map(|n| &n.scene)).map(head).collect(),
            wet: r.weather.get().wet,
            walkers,
        }
    }
}
// and what the picture knows
pub struct View<'a> {
    pub crown: &'a dyn Fn(f32, f32) -> f32, // how high the trees reach there, far below everything where there are none
    pub time: f32,
    pub day: f32, // of the year
    pub eye: Vec3,
    pub vp: Mat4, // for places counted from the eye
    pub fwd: Vec3,
    pub rain: f32,
    pub wind: f32,
    pub sun: Vec3,
    pub sun_rad: Vec3,
    pub amb: Vec3,
    pub exposure: f32,
    pub cut: [[f32; 4]; 2], // what the view from above has opened (above.rs); zeros: nothing
}

// a number from 0 to 1 that belongs to these
fn dice(a: u32, b: u32) -> f32 {
    (worldsim::grid::hash(a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_add(0x85eb_ca6b)) >> 8) as f32 / 16777216.0
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

struct Out<'a> {
    l: &'a mut Vec<Mote>,
    eye: Vec3,
}
impl Out<'_> {
    fn round(&mut self, kind: u32, at: Vec3, size: f32, colour: [f32; 4], soft: f32) {
        if self.l.len() < MOST {
            self.l.push(Mote { at: (at - self.eye).into(), kind, colour, u: [0.0, 0.0, 0.0, size], v: [0.0, 0.0, 0.0, soft] });
        }
    }
    fn leaf(&mut self, at: Vec3, u: Vec3, v: Vec3, colour: [f32; 4]) {
        self.lie(LEAF, at, u, v, colour);
    }
    fn lie(&mut self, kind: u32, at: Vec3, u: Vec3, v: Vec3, colour: [f32; 4]) {
        if self.l.len() < MOST {
            self.l.push(Mote { at: (at - self.eye).into(), kind, colour, u: u.extend(0.0).into(), v: v.extend(0.02).into() });
        }
    }
}
// the colour of something dull of this shade out in the day
fn lit(v: &View, albedo: Vec3) -> Vec3 {
    let sun = if v.sun.y > 0.0 { v.sun_rad * smooth(0.0, 0.15, v.sun.y) } else { Vec3::ZERO };
    albedo * (sun * 0.35 * (1.0 - 0.7 * v.rain) + v.amb)
}
fn rgba(c: Vec3, a: f32) -> [f32; 4] {
    [c.x, c.y, c.z, a]
}

// ---- smoke
// Whether the fire of this house is lit: 0 cold, 1 a good fire. Who cooks is asked of the plan the lamps go by (lamps::cooking), so a
// house that smokes is one where somebody is at home and up (`k`: its place in Towns::solids). Homes keep the stove going on cold days; smithies
// and works burn while they work.
pub fn smoking(k: u32, seed: u32, trade: u8, hour: f32, warmth: f32) -> f32 {
    let d = dice(seed, 11);
    let home = trade == crate::houses::HOME;
    if crate::lamps::cooking(k, seed, trade, hour) {
        if home { 0.6 + 0.4 * dice(seed, 13) } else { 1.0 }
    } else if crate::build::smoky(trade) {
        if (6.0..18.0).contains(&hour) { 1.0 } else { 0.0 }
    } else if home && warmth < 6.0 && d < 0.65 && crate::lamps::up(k, seed, trade, hour) {
        0.6
    } else {
        0.0
    }
}
// What a chimney gives off: no two kinds of fire look alike, and no two chimneys quite
const PUFFS: u32 = 26; // of one chimney, at most
#[derive(Clone, Copy, Debug)]
pub struct Fire {
    puffs: u32,
    thick: f32,   // how much the smoke hides
    wide: f32,    // how broad the puffs are
    lift: f32,    // metres a second as it leaves the pot: with the wind, how high the plume stands
    life: f32,    // seconds until a puff is gone
    albedo: Vec3,
    beat: f32,    // it comes in clouds, one so many seconds ..
    swell: f32,   // .. this much thinner between them
}
pub fn fire(k: u32, seed: u32, trade: u8, hour: f32, warmth: f32) -> Option<Fire> {
    use worldsim::people::trades::*;
    let strength = smoking(k, seed, trade, hour, warmth);
    if strength <= 0.0 {
        return None;
    }
    // how long it has burned, up to two hours back
    let burned = (1..=10).take_while(|n| smoking(k, seed, trade, (hour - *n as f32 * 0.2).rem_euclid(24.0), warmth) > 0.0).count() as f32 * 0.2;
    let f = |puffs, thick, wide, lift, life, albedo: [f32; 3], beat, swell| Fire { puffs, thick, wide, lift, life, albedo: Vec3::from(albedo), beat, swell };
    let mut o = match trade as usize {
        _ if trade == crate::houses::HOME => {
            // not every house burns the same: dry wood smokes thin and blue, coal dirty and low, damp wood white and thick
            let (thick, wide, lift, albedo) = match (dice(seed, 34) * 10.0) as u32 {
                0..=3 => (0.8, 0.85, 0.75, [0.36, 0.54, 0.92]),
                4..=6 => (1.0, 0.8, 0.35, [0.24, 0.17, 0.10]),
                _ => (1.0, 1.3, 0.55, [0.92, 0.92, 0.90]),
            };
            f(22, thick * strength, wide, lift, 7.5, albedo, 4.0 + 6.0 * dice(seed, 31), 0.65)
        }
        BAKER | INN => f(PUFFS, 0.75, 1.25, 0.85, 8.0, [0.86, 0.84, 0.80], 11.0, 0.25),
        SMITH => f(PUFFS, 0.85, 0.7, 1.25, 5.0, [0.05, 0.05, 0.06], 1.7, 0.85), // the bellows
        BREWER => f(PUFFS, 0.7, 1.4, 0.6, 9.0, [0.78, 0.71, 0.60], 7.0, 0.5),
        PLANT => f(PUFFS, 0.9, 2.4, 1.3, 10.0, [0.34, 0.33, 0.33], 3.0, 0.2),
        ENGINES => f(PUFFS, 0.8, 1.1, 1.0, 8.0, [0.30, 0.22, 0.15], 2.4, 0.5),
        _ => f(14, 0.45, 0.7, 0.4, 6.0, [0.50, 0.50, 0.52], 8.0, 0.4),
    };
    // a fire just lit smokes thick and brown until it draws
    let fresh = 1.0 - smooth(0.2, 1.0, burned);
    o.thick = (o.thick * (1.0 + 0.45 * fresh)).min(0.9);
    o.wide *= 1.0 + 0.2 * fresh;
    o.albedo = o.albedo.lerp(Vec3::new(0.34, 0.29, 0.20), fresh * if trade == crate::houses::HOME { 0.75 } else { 0.3 });
    // and every chimney draws in its own way
    o.thick *= 0.85 + 0.2 * dice(seed, 32);
    o.lift *= 0.65 + 0.8 * dice(seed, 33);
    Some(o)
}
// puffs from one chimney: each rises, is taken by the wind, spreads and fades
// seen from above a roof over the player is taken off, and its chimney with it (cut_k in common.wgsl, the wide circle): how much of a thing
// at `at` is left
fn left_of(v: &View, at: Vec3) -> f32 {
    let [c, c2] = v.cut;
    if c[3] <= 0.0 {
        return 1.0;
    }
    let (to, rel) = (Vec3::new(c[0], c[1], c[2]), at - v.eye);
    let l = to.length();
    let along = rel.dot(to / l);
    let off = (rel - to / l * along).length() * l / along.max(0.1);
    1.0 - smooth(1.9, 3.0, rel.y - c2[0]) * (1.0 - smooth(c[3] * 0.7, c[3], off)) * (1.0 - smooth(l + c[3] * 0.8, l + c[3] * 1.3, along))
}
fn smoke(o: &mut Out, v: &View, top: Vec3, k: u32, f: &Fire) {
    // no chimney to be seen, no smoke
    let there = left_of(v, top);
    if there < 0.01 {
        return;
    }
    let far = (top - v.eye).length();
    let near = 1.0 - smooth(SMOKE_FAR * 0.6, SMOKE_FAR, far);
    let n = if far > 90.0 { f.puffs / 2 } else { f.puffs };
    let thin = f.puffs as f32 / n as f32;
    let blow = WIND * v.wind * (1.0 + 1.5 * v.rain);
    // soot hides little of a dark roof behind it, so a dark smoke has to lie thicker to be seen at all
    let dense = 1.0 + 1.5 * (1.0 - f.albedo.max_element() / 0.4).max(0.0);
    for i in 0..n {
        let t = v.time / f.life + i as f32 / n as f32 + dice(k, 14);
        let (age, turn) = (t.fract(), (t.floor() as u32).wrapping_mul(PUFFS).wrapping_add(i));
        let r = |j| dice(k ^ turn.wrapping_mul(2654435761), j) - 0.5;
        let secs = age * f.life;
        // the cloud a puff belongs to is set as it leaves the pot, and goes up with it
        let cloud = 1.0 - f.swell * (0.5 + 0.5 * ((v.time - secs) * std::f32::consts::TAU / f.beat + 6.3 * dice(k, 15)).sin());
        let rise = f.lift * secs * (1.0 - 0.35 * age) * (1.0 - 0.45 * v.rain);
        let at = top + Vec3::Y * (rise + 0.05) + blow * (0.16 * secs * secs.min(3.5) / 1.6) + Vec3::new(r(1), r(2) * 0.4, r(3)) * ((0.15 + 1.1 * age) * f.wide);
        let size = (0.24 + 1.05 * age.powf(0.8)) * f.wide * (0.7 + 0.3 * cloud) * thin.sqrt();
        // (fewer puffs in a chimney's list lie thinner over one another: each hides a little more)
        let a = f.thick * cloud * smooth(0.0, 0.04, age) * (1.0 - age) * near * thin * dense * there * left_of(v, at);
        // (lit from all round: it is thin enough for the light to go through)
        o.round(PUFF, at, size, rgba(lit(v, f.albedo) + v.amb * f.albedo, a.min(0.85)), 0.5);
    }
}

// ---- leaves. The ground round the camera is cut into squares; each drops its own, one after the other
fn leaf_fall(day: f32) -> f32 {
    // a few all summer, most of them in autumn, none on bare trees
    let autumn = smooth(245.0, 275.0, day) * (1.0 - smooth(305.0, 335.0, day));
    let green = smooth(110.0, 135.0, day) * (1.0 - smooth(300.0, 320.0, day));
    0.16 * green + autumn
}
fn leaves(o: &mut Out, v: &View, now: &Now) {
    const CELL: f32 = 7.0;
    let much = leaf_fall(v.day) * smooth(150.0, 500.0, now.mm) * (1.0 - 0.5 * v.rain);
    if much <= 0.0 {
        return;
    }
    // counted from the world, so that they stay where they are while the camera moves
    let org = world::org();
    let mid = DVec2::new(v.eye.x as f64, v.eye.z as f64) + org;
    let (cx, cz) = ((mid.x / CELL as f64).floor() as i64, (mid.y / CELL as f64).floor() as i64);
    let reach = (LEAF_FAR / CELL).ceil() as i64;
    let turning = smooth(250.0, 290.0, v.day);
    let ahead = Vec2::new(v.fwd.x, v.fwd.z).normalize_or_zero();
    let round = CELL * 0.71 + DRIFT;
    for j in -reach..=reach {
        for i in -reach..=reach {
            // a square that is out of reach, or behind the camera with all it drops, is not gone through
            let c = DVec2::new((cx + i) as f64 + 0.5, (cz + j) as f64 + 0.5) * CELL as f64 - mid;
            let c = Vec2::new(c.x as f32, c.y as f32);
            if c.length() > LEAF_FAR + round || c.dot(ahead) < -round {
                continue;
            }
            let cell = ((cx + i) as u32).wrapping_mul(73_856_093) ^ ((cz + j) as u32).wrapping_mul(19_349_663);
            for n in 0..9u32 {
                let key = cell ^ n.wrapping_mul(83_492_791);
                if dice(key, 1) > much {
                    continue;
                }
                let life = 6.0 + 5.0 * dice(key, 2);
                let t = v.time / life + dice(key, 3);
                let (age, turn) = (t.fract(), t.floor() as u32);
                let r = |k| dice(key ^ turn.wrapping_mul(2654435761), k);
                let from = DVec2::new((cx + i) as f64 + r(4) as f64, (cz + j) as f64 + r(5) as f64) * CELL as f64 - org;
                let from = Vec2::new(from.x as f32, from.y as f32);
                let by = from - Vec2::new(v.eye.x, v.eye.z);
                if by.length() > LEAF_FAR + DRIFT || by.dot(ahead) < -DRIFT {
                    continue;
                }
                // out of a crown, or not at all
                let top = (v.crown)(from.x, from.y);
                if top < -1.0e8 {
                    continue;
                }
                let crown = top - world::land(from.x, from.y).0;
                if crown < 2.0 {
                    continue;
                }
                let high = crown * (0.45 + 0.45 * r(6));
                // it falls, then lies for a while and goes
                let down = (age / 0.72).min(1.0);
                let secs = down * life * 0.72;
                let sway = Vec2::new((secs * 1.9 + r(7) * 6.3).sin(), (secs * 1.3 + r(8) * 6.3).cos()) * 0.55 * (1.0 - down * down);
                let p = from + sway + Vec2::new(WIND.x, WIND.z) * v.wind * secs * (0.35 + 0.4 * r(9));
                let far = Vec2::new(p.x - v.eye.x, p.y - v.eye.z).length();
                if far > LEAF_FAR || in_a_house(p) {
                    continue;
                }
                let ground = world::land(p.x, p.y).0;
                let at = Vec3::new(p.x, ground + 0.02 + high * (1.0 - down), p.y);
                let spin = secs * (2.0 + 3.0 * r(10)) + r(11) * 6.3;
                let falls = 1.0 - smooth(0.9, 1.0, down);
                let u = Vec3::new(spin.cos(), 0.7 * (spin * 1.7).sin() * falls, spin.sin()).normalize() * (0.05 + 0.03 * r(12));
                let w = u.cross(Vec3::new(0.6 * (spin * 2.3).sin() * falls, 1.0, 0.6 * (spin * 1.1).cos() * falls)).normalize() * u.length() * 0.62;
                let dry = [Vec3::new(0.62, 0.36, 0.04), Vec3::new(0.55, 0.15, 0.02), Vec3::new(0.34, 0.20, 0.06), Vec3::new(0.66, 0.52, 0.05)][(r(13) * 3.99) as usize];
                let albedo = Vec3::new(0.20, 0.34, 0.05).lerp(dry, (turning + 0.35 * r(14)).min(1.0));
                let a = (1.0 - smooth(0.9, 1.0, age)) * (1.0 - smooth(LEAF_FAR * 0.7, LEAF_FAR, far)) * smooth(0.0, 0.05, age);
                // (dull at night: it must not stand out of the dark street)
                let hour = 0.3 + 0.7 * smooth(-0.05, 0.25, v.sun.y);
                o.leaf(at, u, w, rgba(lit(v, albedo) * 1.2 * hour, a));
            }
        }
    }
}
fn in_a_house(p: Vec2) -> bool {
    towns::get().is_some_and(|t| {
        let a = world::to_abs2(p);
        t.at(a).any(|s| s.inner.is_some() && { let q = s.mine(a); q.x.abs() < s.half.x + 0.3 && q.y.abs() < s.half.y + 0.3 })
    })
}

// ---- butterflies by day, midges in the evening, fireflies in the night. One square of ground in a few has its own
fn insects(o: &mut Out, v: &View, now: &Now) {
    const CELL: f32 = 8.0;
    if now.warmth < 9.0 || v.rain > 0.15 || now.mm < 200.0 {
        return;
    }
    let day = smooth(8.0, 10.0, now.hour) * (1.0 - smooth(17.0, 19.0, now.hour));
    let evening = smooth(16.5, 18.5, now.hour) * (1.0 - smooth(20.5, 21.5, now.hour));
    let night = smooth(20.0, 21.5, now.hour) + (1.0 - smooth(2.0, 4.0, now.hour));
    let org = world::org();
    let mid = DVec2::new(v.eye.x as f64, v.eye.z as f64) + org;
    let (cx, cz) = ((mid.x / CELL as f64).floor() as i64, (mid.y / CELL as f64).floor() as i64);
    let reach = (SMALL_FAR / CELL).ceil() as i64;
    let t = v.time;
    for j in -reach..=reach {
        for i in -reach..=reach {
            let key = ((cx + i) as u32).wrapping_mul(73_856_093) ^ ((cz + j) as u32).wrapping_mul(19_349_663);
            let r = |k| dice(key, k);
            let home = DVec2::new((cx + i) as f64 + r(1) as f64, (cz + j) as f64 + r(2) as f64) * CELL as f64 - org;
            let home = Vec2::new(home.x as f32, home.y as f32);
            let far = Vec2::new(home.x - v.eye.x, home.y - v.eye.z).length();
            if far > SMALL_FAR || in_a_house(home) {
                continue;
            }
            let fade = 1.0 - smooth(SMALL_FAR * 0.7, SMALL_FAR, far);
            let (ground, water) = world::land(home.x, home.y);
            if water > ground {
                continue;
            }
            let base = Vec3::new(home.x, ground, home.y);
            if day > 0.0 && r(3) < 0.34 {
                // two wings that beat, on a looping way
                let way = |t: f32| Vec3::new((t * 0.53 + r(4) * 6.3).sin() * 2.4 + (t * 1.9 + r(5) * 6.3).sin() * 0.35, 0.75 + (t * 0.9 + r(6) * 6.3).sin() * 0.35 + (t * 7.0).sin() * 0.05, (t * 0.41 + r(7) * 6.3).cos() * 2.4);
                let at = base + way(t);
                let ahead = (way(t + 0.1) - way(t)).with_y(0.0).normalize_or(Vec3::X);
                let side = ahead.cross(Vec3::Y);
                let beat = 0.25 + 1.05 * (t * (21.0 + 6.0 * r(8)) + r(9) * 6.3).sin().abs();
                let wing = [Vec3::new(0.85, 0.84, 0.76), Vec3::new(0.88, 0.66, 0.04), Vec3::new(0.80, 0.26, 0.02), Vec3::new(0.20, 0.34, 0.80)][(r(10) * 3.99) as usize];
                let c = rgba(lit(v, wing) * 1.4, day * fade);
                for s in [-1.0f32, 1.0] {
                    let out = side * s * beat.cos() + Vec3::Y * beat.sin();
                    o.leaf(at + out * 0.045, out * 0.05, ahead * 0.036, c);
                }
            }
            if evening > 0.0 && r(11) < 0.22 {
                let c = rgba(lit(v, Vec3::splat(0.10)), 0.85 * evening * fade);
                for n in 0..18u32 {
                    let q = |k| dice(key ^ n.wrapping_mul(2654435761), k) * 6.3;
                    let at = base + Vec3::new((t * 1.7 + q(1)).sin() * 0.5 + (t * 4.1 + q(2)).sin() * 0.12, 1.5 + (t * 2.3 + q(3)).sin() * 0.35, (t * 1.3 + q(4)).cos() * 0.5 + (t * 3.7 + q(5)).cos() * 0.12);
                    o.round(DOT, at, 0.014, c, 0.05);
                }
            }
            if night > 0.0 && r(12) < 0.30 {
                for n in 0..3u32 {
                    let q = |k| dice(key ^ n.wrapping_mul(2654435761), k) * 6.3;
                    let at = base + Vec3::new((t * 0.31 + q(1)).sin() * 2.0, 0.7 + (t * 0.47 + q(2)).sin() * 0.45, (t * 0.23 + q(3)).cos() * 2.0);
                    let glow = smooth(0.35, 0.95, (t * 1.6 + q(4)).sin()) * night.min(1.0) * fade;
                    // (it shines by itself: as bright after the eye has opened to the dark)
                    let shine = Vec3::new(0.55, 0.95, 0.18) / v.exposure.max(0.05);
                    o.round(DOT, at, 0.028, rgba(shine * glow * 1.6, 0.0), 0.1);
                    o.round(PUFF, at, 0.22, rgba(shine * glow * 0.10, 0.0), 0.2);
                }
            }
        }
    }
}

// ---- breath: a small cloud before the mouth every few seconds
fn breath(o: &mut Out, v: &View, now: &Now) {
    let cold = 1.0 - smooth(1.0, 8.0, now.warmth);
    if cold <= 0.0 {
        return;
    }
    for (n, (head, way)) in now.heads.iter().enumerate() {
        if (*head - v.eye).length() > SMALL_FAR {
            continue;
        }
        let t = v.time / 3.6 + dice(n as u32, 21);
        let age = t.fract() / 0.42; // out for that part of the time
        if age >= 1.0 {
            continue;
        }
        for i in 0..5u32 {
            let q = |k| dice((n as u32) << 8 | i, k) - 0.5;
            let go = age * (0.5 + 0.15 * i as f32);
            let at = *head + *way * (0.13 + 0.34 * go) + Vec3::new(q(1) * 0.10, -0.03 + 0.12 * go * go + q(2) * 0.05, q(3) * 0.10) * (0.4 + go) + WIND * v.wind * 0.12 * go * go;
            let a = 0.34 * cold * smooth(0.0, 0.15, age) * (1.0 - age);
            o.round(PUFF, at, 0.045 + 0.13 * go, rgba(lit(v, Vec3::splat(0.75)), a), 0.1);
        }
    }
}

// ---- footprints in mud and snow. Lane C draws what wears into the streets; these are for the ground off them
const MARK_FAR: f32 = 30.0;
const MOST_PRINTS: usize = 384;
const STRIDE: f32 = 0.62;
struct Print {
    at: DVec2,
    way: Vec2,
    born: f32,
    snow: bool,
}
// what is remembered of where people went
#[derive(Default)]
pub struct Marks {
    prints: std::collections::VecDeque<Print>,
    last: std::collections::HashMap<u32, (DVec2, bool)>, // where each set a foot last, and whether it was the left
    flushed: std::collections::HashMap<(i64, i64), (f32, Vec2)>, // birds put up: when, and which way
    bursts: std::collections::VecDeque<Burst>, // what was just thrown up
    thrown: u32,
}
fn life(snow: bool) -> f32 {
    if snow { 90.0 } else { 45.0 }
}
impl Marks {
    // open: whether a print shows at a place (not on a street, not indoors)
    fn tread(&mut self, time: f32, walkers: &[(u32, DVec2)], soft: Option<bool>, open: &dyn Fn(DVec2) -> bool) {
        // (a world loaded anew begins its time again)
        while self.prints.front().is_some_and(|p| time - p.born > life(p.snow) || p.born > time) {
            self.prints.pop_front();
        }
        for (who, at) in walkers {
            let last = self.last.entry(*who).or_insert((*at, false));
            let step = towns::off(last.0, *at);
            let far = step.length();
            if far < STRIDE {
                continue;
            }
            let left = !last.1;
            *last = (*at, left);
            // (farther than a step or two: they were put there)
            let Some(snow) = soft.filter(|_| far < 2.5) else { continue };
            let way = step / far;
            let foot = *at + (Vec2::new(way.y, -way.x) * if left { 0.11 } else { -0.11 }).as_dvec2();
            if open(foot) {
                if self.prints.len() >= MOST_PRINTS {
                    self.prints.pop_front();
                }
                self.prints.push_back(Print { at: foot, way, born: time, snow });
            }
        }
    }
}
fn off_the_street(a: DVec2) -> bool {
    towns::get().is_none_or(|t| {
        t.ways().all(|(from, to, wide)| {
            let (d, p) = (towns::off(from, to), towns::off(from, a));
            (p - d * (p.dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0)).length() > wide * 0.5
        })
    })
}
fn footprints(o: &mut Out, v: &View, marks: &Marks) {
    let org = world::org();
    let ground = |p: Vec2| world::land(p.x, p.y).0;
    for print in &marks.prints {
        let p = (print.at - org).as_vec2();
        if Vec2::new(p.x - v.eye.x, p.y - v.eye.z).length() > MARK_FAR {
            continue;
        }
        let half = print.way * 0.15;
        let rise = (ground(p + half) - ground(p - half)) * 0.5;
        let u = Vec3::new(half.x, rise, half.y);
        let w = Vec3::new(-print.way.y, 0.0, print.way.x) * 0.075;
        let at = Vec3::new(p.x, ground(p) + 0.015, p.y);
        let age = (v.time - print.born) / life(print.snow);
        // in snow a blue hollow, in mud a dark wet one
        let c = if print.snow { lit(v, Vec3::new(0.16, 0.22, 0.34)) } else { lit(v, Vec3::new(0.035, 0.022, 0.012)) };
        o.lie(PRINT, at, u, w, rgba(c, (if print.snow { 0.85 } else { 0.8 }) * (1.0 - smooth(0.6, 1.0, age))));
    }
}

// ---- what hits the ground throws something up: dust, sand, snow, water, bits of grass. sound.rs says when, with what it lets be heard
const HEAVY: f32 = 5.0; // kg: a lighter thing raises nothing
pub const FALL: f32 = 1.5;
const BLOW: f32 = 0.75; // from here on it is more than a step
const MOST_BURSTS: usize = 24;
const BITS: usize = 16; // squares of one burst, at most
const BURST_FAR: f32 = 40.0;
// how hard a foot comes down at this pace (metres a second)
pub fn step_hit(pace: f32) -> f32 {
    if pace > 2.8 { 0.5 } else { 0.25 }
}
pub fn heavy_hit(kg: f32) -> f32 {
    if kg < HEAVY { 0.0 } else { (BLOW + kg / 60.0).min(1.3) }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stuff { Dust, Sand, Snow, Water, Grass, Mud }
#[derive(Clone, Copy, Debug)]
pub struct Stir {
    at: Vec3, // counted as the game counts places
    what: Stuff,
    hit: f32,
}
impl Stir {
    // water and snow answer every foot, dry earth and sand a running one, the rest only a blow. wet: the ground, 0..1
    pub fn of(at: Vec3, ground: Ground, hit: f32, wet: f32) -> Option<Stir> {
        let dry = wet < 0.25;
        let (what, least) = match ground {
            Ground::Water => (Stuff::Water, 0.1),
            Ground::Snow => (Stuff::Snow, 0.1),
            Ground::Earth if dry => (Stuff::Dust, 0.4),
            Ground::Sand if dry => (Stuff::Sand, 0.4),
            Ground::Stone if dry => (Stuff::Dust, BLOW),
            Ground::Grass | Ground::Leaves => (Stuff::Grass, BLOW),
            Ground::Mud => (Stuff::Mud, BLOW),
            _ => return None,
        };
        (hit >= least).then_some(Stir { at, what, hit })
    }
}
struct Burst {
    at: DVec2,
    y: f32,
    what: Stuff,
    hit: f32,
    born: Option<f32>, // the first picture it is in
    seed: u32,
}
impl Burst {
    fn life(&self) -> f32 {
        match self.what {
            Stuff::Dust | Stuff::Sand => 0.55 + 0.3 * self.hit,
            _ => 0.45 + 0.15 * self.hit,
        }
    }
}
fn stir(marks: &mut Marks, s: Stir) {
    if marks.bursts.len() >= MOST_BURSTS {
        marks.bursts.pop_front();
    }
    marks.thrown = marks.thrown.wrapping_add(1);
    marks.bursts.push_back(Burst { at: world::to_abs2(Vec2::new(s.at.x, s.at.z)), y: s.at.y, what: s.what, hit: s.hit, born: None, seed: marks.thrown });
}
fn bursts(o: &mut Out, v: &View, marks: &mut Marks) {
    let org = world::org();
    // (a world loaded anew begins its time again)
    marks.bursts.retain(|b| b.born.is_none_or(|t| (0.0..b.life()).contains(&(v.time - t))));
    for b in &mut marks.bursts {
        // it is first seen a moment after it is thrown: there is something of it from the start
        let born = *b.born.get_or_insert(v.time - 0.06);
        let age = ((v.time - born) / b.life()).clamp(0.0, 1.0);
        let p = (b.at - org).as_vec2();
        let at = Vec3::new(p.x, b.y, p.y);
        if (at - v.eye).length() > BURST_FAR {
            continue;
        }
        let q = |i: usize, j| dice(b.seed.wrapping_mul(2654435761) ^ i as u32, j);
        let much = b.hit.clamp(0.2, FALL);
        let n = (5 + (much * 8.0) as usize).min(BITS);
        let albedo = match b.what {
            Stuff::Dust => Vec3::new(0.66, 0.55, 0.40),
            Stuff::Sand => Vec3::new(0.80, 0.68, 0.45),
            Stuff::Snow => Vec3::new(0.85, 0.88, 0.95),
            Stuff::Water => Vec3::new(0.60, 0.72, 0.80),
            Stuff::Grass => Vec3::new(0.22, 0.24, 0.07),
            Stuff::Mud => Vec3::new(0.07, 0.045, 0.025),
        };
        let c = lit(v, albedo) + v.amb * albedo * 0.5;
        let fade = smooth(0.0, 0.08, age + 0.05) * (1.0 - age);
        for i in 0..n {
            let turn = (i as f32 + q(i, 1)) / n as f32 * std::f32::consts::TAU;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin());
            let far = 0.15 + 0.85 * q(i, 2);
            match b.what {
                // a cloud that rolls out low and thins
                Stuff::Dust | Stuff::Sand => {
                    let go = out * (0.10 + 0.55 * much * far * (1.0 - (1.0 - age) * (1.0 - age))) + Vec3::Y * (0.08 + 0.28 * much * age * q(i, 3));
                    let size = (0.12 + 0.24 * age) * (0.6 + 0.5 * much);
                    o.round(PUFF, at + go, size, rgba(c, (0.75 * fade * (0.6 + 0.4 * much)).min(0.7)), 0.25);
                }
                // bits and drops that go up and come down again; every third is a little cloud of them
                _ => {
                    let up = (0.5 + 0.9 * much * q(i, 3)) * if b.what == Stuff::Water { 1.5 } else { 1.0 };
                    let t = age * b.life();
                    let go = out * (0.08 + 1.1 * much * far * t) + Vec3::Y * (0.04 + up * t * 2.2 - 4.9 * t * t).max(0.02);
                    let cloud = i % 3 == 0 && matches!(b.what, Stuff::Snow | Stuff::Water);
                    if cloud {
                        o.round(PUFF, at + go * 0.6, 0.08 + 0.16 * age * much, rgba(c, 0.45 * fade), 0.15);
                    } else {
                        o.round(DOT, at + go, 0.022 + 0.016 * much * q(i, 4), rgba(c, 0.9 * (1.0 - age * age)), 0.05);
                    }
                }
            }
        }
    }
}

// ---- small birds that pick about on the ground, and go up when somebody comes near
const FLUSH: f32 = 6.0; // so near may one come
const AWAY: f32 = 80.0; // seconds until they are back
// land: the ground and the water at a place
fn birds(o: &mut Out, v: &View, now: &Now, marks: &mut Marks, land: &dyn Fn(Vec2) -> (f32, f32)) {
    const CELL: f32 = 13.0;
    if !(6.0..19.0).contains(&now.hour) || v.rain > 0.3 || now.mm < 200.0 {
        return;
    }
    let org = world::org();
    let mid = DVec2::new(v.eye.x as f64, v.eye.z as f64) + org;
    let (cx, cz) = ((mid.x / CELL as f64).floor() as i64, (mid.y / CELL as f64).floor() as i64);
    let reach = (LEAF_FAR / CELL).ceil() as i64;
    marks.flushed.retain(|_, f| (0.0..AWAY).contains(&(v.time - f.0)));
    for j in -reach..=reach {
        for i in -reach..=reach {
            let cell = (cx + i, cz + j);
            let key = (cell.0 as u32).wrapping_mul(73_856_093) ^ (cell.1 as u32).wrapping_mul(19_349_663) ^ 0x51_71;
            let r = |k| dice(key, k);
            if r(0) > 0.4 {
                continue;
            }
            let home = DVec2::new(cell.0 as f64 + 0.15 + 0.7 * r(1) as f64, cell.1 as f64 + 0.15 + 0.7 * r(2) as f64) * CELL as f64 - org;
            let home = Vec2::new(home.x as f32, home.y as f32);
            if Vec2::new(home.x - v.eye.x, home.y - v.eye.z).length() > LEAF_FAR {
                continue;
            }
            let (ground, water) = land(home);
            if water > ground || in_a_house(home) {
                continue;
            }
            let base = Vec3::new(home.x, ground, home.y);
            if !marks.flushed.contains_key(&cell) {
                if let Some(w) = now.walkers.iter().find(|w| Vec2::new(w.1.x - home.x, w.1.z - home.y).length() < FLUSH) {
                    let from = Vec2::new(home.x - w.1.x, home.y - w.1.z).normalize_or(Vec2::X);
                    marks.flushed.insert(cell, (v.time, from));
                }
            }
            let flight = marks.flushed.get(&cell).map(|f| (v.time - f.0, f.1));
            for n in 0..3 + (r(3) * 4.0) as u32 {
                let q = |k| dice(key ^ n.wrapping_mul(2654435761), k);
                let sat = base + Vec3::new((q(1) - 0.5) * 2.2, 0.0, (q(2) - 0.5) * 2.2);
                // pigeons: most slate grey, a few pale
                let brown = lit(v, if q(3) < 0.2 { Vec3::new(0.50, 0.49, 0.46) } else { Vec3::new(0.09, 0.11, 0.17).lerp(Vec3::new(0.20, 0.21, 0.26), q(12)) }) * 1.3;
                let (at, ahead, beat, a) = match flight {
                    None => {
                        // now a few hops, now the head down
                        let t = v.time * (0.25 + 0.2 * q(4)) + q(5) * 9.0;
                        let turn = q(6) * 6.3 + (t.floor() * 2.4) + q(7);
                        let hop = if t.fract() < 0.2 { (t.fract() * 25.0 * std::f32::consts::PI).sin().abs() * 0.05 } else { 0.0 };
                        (sat + Vec3::Y * (0.10 + hop), Vec3::new(turn.sin(), 0.0, turn.cos()), None, 1.0)
                    }
                    Some((secs, from)) => {
                        let s = secs - 0.25 * q(8);
                        if s > 5.0 {
                            continue;
                        }
                        let s = s.max(0.0);
                        let out = Vec2::from_angle((q(9) - 0.5) * 1.6).rotate(from);
                        let way = Vec3::new(out.x, 0.0, out.y);
                        let at = sat + way * (2.6 * s + 0.35 * s * s) * (0.8 + 0.4 * q(10)) + Vec3::Y * (0.10 + 2.4 * s - 0.17 * s * s);
                        (at, way, (s > 0.0).then(|| (s * (38.0 + 12.0 * q(11))).sin()), 1.0 - smooth(3.8, 5.0, s))
                    }
                };
                let side = ahead.cross(Vec3::Y);
                let c = rgba(brown, a);
                o.leaf(at, ahead * 0.17, side * 0.085, c);
                o.leaf(at, ahead * 0.15, Vec3::Y * 0.08, c);
                o.round(DOT, at + ahead * 0.15 + Vec3::Y * 0.06, 0.055, c, 0.02);
                if let Some(beat) = beat {
                    for s in [-1.0f32, 1.0] {
                        let span = side * s * (0.3 + 0.7 * (1.0 - beat.abs())).max(0.3) + Vec3::Y * beat * 0.9;
                        o.leaf(at + span * 0.20, span * 0.22, ahead * 0.08, c);
                    }
                }
            }
        }
    }
}

// ---- how long the grass and ferns stay down behind somebody
#[derive(Default, Clone, Copy)]
pub struct Trample {
    marks: [(Vec3, f32); 6], // where, and the seconds it has left
    next: usize,
    last: Vec2,
}
impl Trample {
    const HELD: f32 = 4.5; // seconds: down for most of them, then it springs back
    const BACK: f32 = 1.6;
    // place, ground: the player's. Call once a frame
    pub fn step(&mut self, dt: f32, place: Vec2, ground: f32) {
        self.marks.iter_mut().for_each(|m| m.1 = (m.1 - dt).max(0.0));
        if place.distance_squared(self.last) > 0.55 * 0.55 {
            self.marks[self.next] = (Vec3::new(place.x, ground + 0.05, place.y), Self::HELD);
            self.next = (self.next + 1) % self.marks.len();
            self.last = place;
        }
    }
    // the origin moved
    pub fn shift(&mut self, by: Vec2) {
        self.last += by;
        self.marks.iter_mut().for_each(|m| m.0 += Vec3::new(by.x, 0.0, by.y));
    }
    fn mark(&self, age: usize) -> [f32; 4] {
        let (p, left) = self.marks[(self.next + self.marks.len() - 1 - age) % self.marks.len()];
        [p.x, p.y, p.z, 0.34 * (left / Self::BACK).min(1.0)]
    }
    // what the card is told (Globals.touch): the player's four, then the trail. npc: somebody near takes two places of the trail for their feet
    pub fn touch(&self, player: [[f32; 4]; 4], npc: Option<[[f32; 4]; 4]>) -> [[f32; 4]; 8] {
        let mut t = [[0.0; 4]; 8];
        t[..4].copy_from_slice(&player);
        for i in 0..4 {
            t[4 + i] = self.mark(i);
        }
        if let Some(n) = npc {
            t[6..].copy_from_slice(&n[..2]);
        }
        t
    }
}

// ---- dust, seen only where the sun falls through a window into the room
fn dust(o: &mut Out, v: &View, now: &Now) {
    let Some(t) = towns::get() else { return };
    let Some(s) = now.inside.and_then(|k| t.solids.get(k as usize)) else { return };
    let Some(inner) = s.inner else { return };
    if v.sun.y < 0.03 || v.rain > 0.3 {
        return;
    }
    let (hx, hz) = (inner.half.x, inner.half.y);
    for (w, win) in build::openings(&inner).iter().filter(|w| w.kind == build::WINDOW).enumerate() {
        // its middle and the way it looks out, as the house counts
        let (q, out) = match win.face {
            0 => (Vec2::new(win.at, -hz), Vec2::new(0.0, -1.0)),
            1 => (Vec2::new(win.at, hz), Vec2::new(0.0, 1.0)),
            2 => (Vec2::new(hx, win.at), Vec2::new(1.0, 0.0)),
            _ => (Vec2::new(-hx, win.at), Vec2::new(-1.0, 0.0)),
        };
        let (mid, out) = (s.place(q), s.turn(out));
        let into = -v.sun; // the way the light goes
        let facing = v.sun.x * out.x + v.sun.z * out.y;
        if facing < 0.1 {
            continue;
        }
        let along = Vec3::new(out.y, 0.0, -out.x);
        let floor = s.floor() + win.storey as f32 * inner.high;
        let mid = Vec3::new(mid.x, s.floor() + win.y, mid.y);
        // the shaft itself: the air glows faintly from the window down the way of the light
        let bright = smooth(0.03, 0.2, v.sun.y) * smooth(0.1, 0.5, facing);
        for n in 0..16 {
            let deep = 0.2 + n as f32 * 0.17;
            let at = mid + into * deep;
            let q = s.mine(world::to_abs2(Vec2::new(at.x, at.z)));
            if at.y < floor + 0.2 || q.x.abs() > hx - 0.05 || q.y.abs() > hz - 0.05 {
                continue;
            }
            let glow = v.sun_rad * Vec3::new(1.0, 0.86, 0.62) * 0.042 * bright * (1.0 - deep / 3.2);
            o.round(PUFF, at, win.half.x.max(win.half.y) * (1.0 + 0.12 * deep), rgba(glow, 0.0), 0.3);
        }
        for n in 0..260u32 {
            let key = now.inside.unwrap_or(0) ^ (w as u32) << 16 ^ n.wrapping_mul(2654435761);
            let r = |k| dice(key, k);
            // drifting slowly up and down the beam
            let drift = |a: f32, speed: f32| (a + v.time * speed).fract();
            let deep = drift(r(1), 0.006 + 0.01 * r(4)) * 2.6;
            let at = mid + along * (win.half.x * 0.95 * (2.0 * drift(r(2), 0.011) - 1.0)) + Vec3::Y * (win.half.y * 0.95 * (2.0 * r(3) - 1.0) + 0.03 * (v.time * 0.7 + r(5) * 6.3).sin()) + into * (0.15 + deep);
            let q = s.mine(world::to_abs2(Vec2::new(at.x, at.z)));
            if at.y < floor + 0.05 || q.x.abs() > hx - 0.15 || q.y.abs() > hz - 0.15 {
                continue;
            }
            let twinkle = 0.55 + 0.45 * (v.time * (1.0 + 2.0 * r(6)) + r(7) * 6.3).sin();
            let a = twinkle * (1.0 - deep / 2.8) * smooth(0.03, 0.2, v.sun.y) * smooth(0.1, 0.5, facing);
            o.round(DOT, at, 0.007 + 0.009 * r(8) * r(9), rgba(v.sun_rad * Vec3::new(0.62, 0.56, 0.44) * a, 0.3 * a), 0.02);
        }
    }
}

// the tops of the chimneys among the pieces of a building, as the house counts places
fn stack_tops(pieces: &[build::Mass]) -> impl Iterator<Item = Vec3> + '_ {
    pieces.iter().filter(|m| m.kind() == build::CHIMNEY).map(|m| Vec3::new((m.lo[0] + m.hi[0]) * 0.5, m.hi[1], (m.lo[2] + m.hi[2]) * 0.5))
}
// the chimneys round a place: top, house, its trade, its household
type Chimneys = Vec<(Vec3, u32, u8, u32)>; // and the number its household's day follows from
fn chimneys(eye: Vec3) -> Chimneys {
    let Some(t) = towns::get() else { return vec![] };
    let mut l = vec![];
    for s in towns::near(world::to_abs2(Vec2::new(eye.x, eye.z)), SMOKE_FAR) {
        let Some(inner) = s.inner else { continue };
        for top in stack_tops(t.masses(s.k)) {
            let mid = s.place(Vec2::new(top.x, top.z));
            // (the pieces count their heights from the foot of the house, not from its floor)
            l.push((Vec3::new(mid.x, s.foot + top.y, mid.y), s.k, inner.trade, inner.seed));
        }
    }
    l
}

// everything that is in the air at this moment. The list has an end: what is bounded goes first
fn gather(v: &View, now: &Now, stacks: &Chimneys, marks: &mut Marks, l: &mut Vec<Mote>) {
    l.clear();
    let o = &mut Out { l, eye: v.eye };
    footprints(o, v, marks);
    bursts(o, v, marks);
    birds(o, v, now, marks, &|p| world::land(p.x, p.y));
    dust(o, v, now);
    breath(o, v, now);
    insects(o, v, now);
    leaves(o, v, now);
    // smoke last, nearest first: in a large town the far chimneys are what goes without
    let mut before = (u32::MAX, 0u32);
    for (top, k, trade, seed) in stacks {
        // (a house with two chimneys: they do not puff in step)
        before = (*k, if before.0 == *k { before.1 + 1 } else { 0 });
        if (*top - v.eye).dot(v.fwd) < -10.0 {
            continue;
        }
        if let Some(f) = fire(*k, *seed, *trade, now.hour, now.warmth) {
            smoke(o, v, *top, *k ^ before.1.wrapping_mul(0x6d2b_79f5), &f);
        }
    }
}

// ---------------------------------------------------------------- on the card
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct U {
    vp: [[f32; 4]; 4],
    right: [f32; 4],
    up: [f32; 4],
    fwd: [f32; 4], // w: the near plane
}
pub struct Motes {
    pipe: wgpu::RenderPipeline,
    ub: wgpu::Buffer,
    buf: wgpu::Buffer,
    bg: std::cell::RefCell<Option<(wgpu::TextureView, wgpu::BindGroup)>>,
    now: std::cell::RefCell<Now>,
    list: std::cell::RefCell<Vec<Mote>>,
    stacks: std::cell::RefCell<Option<(Vec3, DVec2, Chimneys)>>, // where they were looked for, and the origin then
    marks: std::cell::RefCell<Marks>,
}
impl Motes {
    pub fn new(gpu: &crate::Gpu, fmt: wgpu::TextureFormat) -> Motes {
        use crate::pipes::Keeps;
        let d = &gpu.device;
        let m = crate::shader(gpu, "motes", include_str!("motes.wgsl"));
        let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add };
        let pipe = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("motes"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &m,
                entry_point: Some("vs_mote"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Mote>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Uint32, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4] })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some("fs_mote"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: Some(wgpu::BlendState { color: add, alpha: add }), write_mask: wgpu::ColorWrites::COLOR })] }),
            multiview_mask: None,
            cache: None,
        });
        let buf = |label, size: usize, usage| d.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let ub = buf("motes view", std::mem::size_of::<U>(), wgpu::BufferUsages::UNIFORM);
        let buf = buf("motes", MOST * std::mem::size_of::<Mote>(), wgpu::BufferUsages::VERTEX);
        Motes { pipe, ub, buf, bg: Default::default(), now: Default::default(), list: Default::default(), stacks: Default::default(), marks: Default::default() }
    }
    // where everybody is at this time: the ground remembers it when it is wet or under snow
    pub fn walk(&self, time: f32, walkers: &[(u32, Vec3)], wet: f32, warmth: f32) {
        let soft = if warmth < 0.0 { Some(true) } else { (wet > 0.3).then_some(false) };
        let l: Vec<(u32, DVec2)> = walkers.iter().filter(|w| (world::land(w.1.x, w.1.z).0 - w.1.y).abs() < 0.3).map(|w| (w.0, world::to_abs2(Vec2::new(w.1.x, w.1.z)))).collect();
        self.marks.borrow_mut().tread(time, &l, soft, &|a| off_the_street(a) && !in_a_house((a - world::org()).as_vec2()));
    }
    // what has hit the ground since the last picture
    pub fn stir(&self, l: impl Iterator<Item = Stir>) {
        let mut marks = self.marks.borrow_mut();
        l.for_each(|s| stir(&mut marks, s));
    }
    pub fn tell(&self, now: Now) {
        *self.now.borrow_mut() = now;
    }
    // over `to`, hidden where `depth` (four samples, nearer is larger) has something in front
    pub fn draw(&self, gpu: &crate::Gpu, e: &mut wgpu::CommandEncoder, depth: &wgpu::TextureView, to: &wgpu::TextureView, v: &View) {
        let (mut l, mut stacks) = (self.list.borrow_mut(), self.stacks.borrow_mut());
        // the houses round about are looked up again after a few steps
        let org = world::org();
        if stacks.as_ref().is_none_or(|s| s.0.distance_squared(v.eye) > 100.0 || s.1 != org) {
            *stacks = Some((v.eye, org, chimneys(v.eye)));
        }
        let now = self.now.borrow();
        self.walk(v.time, &now.walkers, now.wet, now.warmth);
        gather(v, &now, &stacks.as_ref().unwrap().2, &mut self.marks.borrow_mut(), &mut l);
        if l.is_empty() {
            return;
        }
        let right = v.fwd.cross(Vec3::Y).normalize_or(Vec3::X);
        let u = U { vp: v.vp.to_cols_array_2d(), right: right.extend(0.0).into(), up: right.cross(v.fwd).extend(0.0).into(), fwd: v.fwd.extend(0.1).into() };
        gpu.queue.write_buffer(&self.ub, 0, bytemuck::bytes_of(&u));
        gpu.queue.write_buffer(&self.buf, 0, bytemuck::cast_slice(&l));
        let mut bg = self.bg.borrow_mut();
        if bg.as_ref().is_none_or(|b| b.0 != *depth) {
            let g = crate::landmap::bind(&gpu.device, &wgpu::BindGroupDescriptor { label: Some("motes"), layout: &self.pipe.get_bind_group_layout(0), entries: &[wgpu::BindGroupEntry { binding: 0, resource: self.ub.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) }] });
            *bg = Some((depth.clone(), g));
        }
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("motes"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_pipeline(&self.pipe);
        p.set_bind_group(0, &bg.as_ref().unwrap().1, &[]);
        p.set_vertex_buffer(0, self.buf.slice(..));
        p.draw(0..6, 0..l.len() as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn view(time: f32) -> View<'static> {
        View { crown: &|_, _| 9.0, time, day: 280.0, eye: Vec3::new(0.0, 2.0, 0.0), vp: Mat4::IDENTITY, fwd: Vec3::Z, rain: 0.0, wind: 1.0, sun: Vec3::new(0.3, 0.8, 0.5).normalize(), sun_rad: Vec3::ONE, amb: Vec3::splat(0.2), exposure: 0.4, cut: Default::default() }
    }
    #[test]
    fn a_chimney_that_is_opened_away_takes_its_smoke_with_it() {
        let mut v = view(40.0);
        v.eye = Vec3::new(0.0, 20.0, -20.0);
        let fire = fire(u32::MAX, 3, worldsim::people::trades::SMITH as u8, 10.0, 15.0).unwrap();
        let puffs = |v: &View, top: Vec3| {
            let mut l = vec![];
            smoke(&mut Out { l: &mut l, eye: v.eye }, v, top, 7, &fire);
            l.len()
        };
        let (over, away) = (Vec3::new(0.0, 6.0, 0.0), Vec3::new(40.0, 6.0, 0.0));
        assert!(puffs(&v, over) > 0, "from over the shoulder nothing is opened");
        // the player stands at the middle, on the ground at 0: their hips as the eye sees them, and how wide it is open
        v.cut = [[0.0, 1.2 - 20.0, 20.0, 9.0], [-20.0, 0.0, 0.0, 0.0]];
        assert_eq!(puffs(&v, over), 0);
        assert!(puffs(&v, away) > 0);
    }
    #[test]
    fn smoke_is_the_same_at_the_same_moment_and_thins_as_it_rises() {
        let v = view(40.0);
        let at = |v: &View| {
            let mut l = vec![];
            let f = fire(u32::MAX, 7, worldsim::people::trades::SMITH as u8, 10.0, 15.0).unwrap();
            smoke(&mut Out { l: &mut l, eye: v.eye }, v, Vec3::new(3.0, 6.0, 8.0), 7, &f);
            l
        };
        let a = at(&v);
        assert_eq!(a, at(&v));
        assert_ne!(a, at(&view(41.0)));
        assert!(a.iter().all(|m| m.at[1] + v.eye.y >= 5.7), "smoke does not sink into the roof");
        let high = |m: &&Mote| m.at[1] + v.eye.y > 8.5;
        let low = |m: &&Mote| m.at[1] + v.eye.y < 7.0;
        let mean = |f: &dyn Fn(&&Mote) -> bool| { let l: Vec<f32> = a.iter().filter(f).map(|m| m.colour[3]).collect(); l.iter().sum::<f32>() / l.len().max(1) as f32 };
        assert!(mean(&high) < mean(&low));
    }
    #[test]
    fn a_fire_burns_at_breakfast_and_a_smithy_while_it_works() {
        let lit = |trade: u8, hour: f32, warmth: f32| (0..200).filter(|k| smoking(u32::MAX, *k, trade, hour, warmth) > 0.4).count();
        let home = crate::houses::HOME;
        assert!(lit(home, 7.2, 15.0) > 100 && lit(home, 15.5, 15.0) == 0);
        assert!(lit(home, 2.0, 0.0) < 20, "a sleeping house does not smoke");
        assert!(lit(home, 15.5, 0.0) > 80, "cold days keep the stove going");
        let smith = worldsim::people::trades::SMITH as u8;
        assert!(lit(smith, 10.0, 15.0) == 200 && lit(smith, 22.0, 15.0) == 0);
    }
    #[test]
    fn fires_differ_by_their_use_and_by_how_long_they_have_burned() {
        use worldsim::people::trades::{BAKER, SMITH};
        let home = crate::houses::HOME;
        // a household that is up and cooking at noon
        let seed = (0..100).find(|s| smoking(u32::MAX, *s, home, 12.5, 15.0) > 0.0 && dice(*s, 34) < 0.4).unwrap();
        let (hearth, oven, forge) = (fire(u32::MAX, seed, home, 12.5, 15.0).unwrap(), fire(u32::MAX, seed, BAKER as u8, 10.0, 15.0).unwrap(), fire(u32::MAX, seed, SMITH as u8, 10.0, 15.0).unwrap());
        assert!(forge.albedo.length() < hearth.albedo.length() && hearth.albedo.length() < oven.albedo.length());
        assert!(oven.wide > hearth.wide && forge.beat < hearth.beat);
        assert!([hearth, oven, forge].iter().all(|f| f.puffs <= PUFFS), "no dearer than before");
        // the forge lit at six is brown-black and thick then, thinner when it has drawn for hours
        let (young, old) = (fire(u32::MAX, seed, SMITH as u8, 6.1, 15.0).unwrap(), fire(u32::MAX, seed, SMITH as u8, 11.0, 15.0).unwrap());
        assert!(young.thick > old.thick && young.albedo.x > old.albedo.x);
        assert!(fire(u32::MAX, seed, SMITH as u8, 2.0, 15.0).is_none());
    }
    // (the smoke once stopped without a word when the kit began to say more in `shape`)
    #[test]
    fn the_chimneys_of_a_home_are_found() {
        for seed in 0..40 {
            let i = crate::houses::Inside { half: Vec2::new(4.0, 3.1), storeys: 1, high: 2.65, deep: 1.0, key: 0x4123_4567 + seed, trade: crate::houses::HOME, seed, facts: build::Facts::default() };
            let (far, _) = build::house(&i, [4.0, 3.1, 2.65, 2.2], 0);
            assert!(stack_tops(&far).any(|t| t.y > 2.65), "home {seed} has no chimney to smoke from");
        }
    }
    #[test]
    fn no_leaf_falls_where_no_tree_stands() {
        let mut v = view(40.0);
        v.crown = &|_, _| -1.0e9;
        let mut l = vec![];
        leaves(&mut Out { l: &mut l, eye: v.eye }, &v, &Now { mm: 800.0, ..Default::default() });
        assert!(l.is_empty());
    }
    #[test]
    fn leaves_come_down_in_autumn_and_not_from_bare_trees() {
        assert!(leaf_fall(280.0) > 0.9 && leaf_fall(180.0) > 0.0 && leaf_fall(180.0) < 0.3);
        assert_eq!(leaf_fall(20.0), 0.0);
    }
    #[test]
    fn people_leave_left_and_right_prints_in_soft_ground_only() {
        let mut m = Marks::default();
        let at = |x: f64| [(1u32, DVec2::new(x, 0.0))];
        for i in 0..20 {
            m.tread(i as f32 * 0.5, &at(i as f64 * 0.65), Some(false), &|_| true);
        }
        assert_eq!(m.prints.len(), 19);
        assert!(m.prints[0].at.y * m.prints[1].at.y < 0.0, "one foot each side");
        // put somewhere else: no print for the way
        m.tread(10.0, &at(500.0), Some(false), &|_| true);
        assert_eq!(m.prints.len(), 19);
        // hard ground keeps none, and the old ones go
        m.tread(200.0, &at(500.7), None, &|_| true);
        assert!(m.prints.is_empty());
        for i in 0..1000 {
            m.tread(201.0, &at(600.0 + i as f64 * 0.65), Some(true), &|_| true);
        }
        assert_eq!(m.prints.len(), MOST_PRINTS);
        m.tread(202.0, &at(2000.0), Some(true), &|_| false);
    }
    #[test]
    fn the_ground_answers_what_hits_it() {
        let of = |g, hit, wet| Stir::of(Vec3::ZERO, g, hit, wet).map(|s| s.what);
        let (walk, run) = (step_hit(1.4), step_hit(5.0));
        assert_eq!(of(Ground::Earth, run, 0.0), Some(Stuff::Dust));
        assert_eq!(of(Ground::Sand, run, 0.0), Some(Stuff::Sand));
        assert!(of(Ground::Earth, walk, 0.0).is_none() && of(Ground::Earth, run, 0.6).is_none(), "not walking, not damp");
        assert_eq!(of(Ground::Water, walk, 1.0), Some(Stuff::Water));
        assert_eq!(of(Ground::Snow, walk, 0.0), Some(Stuff::Snow));
        assert!(of(Ground::Grass, run, 0.0).is_none() && of(Ground::Stone, run, 0.0).is_none());
        assert_eq!(of(Ground::Grass, FALL, 0.0), Some(Stuff::Grass));
        assert!((0..3).all(|_| of(Ground::Wood, FALL, 0.0).is_none()));
        assert!(of(Ground::Earth, heavy_hit(1.0), 0.0).is_none() && of(Ground::Earth, heavy_hit(20.0), 0.0).is_some());
    }
    #[test]
    fn what_is_thrown_up_is_bounded_and_settles() {
        let mut marks = Marks::default();
        let v = view(10.0);
        let show = |v: &View, marks: &mut Marks| {
            let mut l = vec![];
            bursts(&mut Out { l: &mut l, eye: v.eye }, v, marks);
            l
        };
        for k in 0..100 {
            let g = [Ground::Earth, Ground::Water, Ground::Snow][k % 3];
            stir(&mut marks, Stir::of(Vec3::new(1.0, 0.0, 3.0), g, FALL, 0.0).unwrap());
        }
        let l = show(&v, &mut marks);
        assert!(!l.is_empty() && l.len() <= MOST_BURSTS * BITS && l.iter().all(|m| m.at[1] + v.eye.y >= 0.0));
        assert!(show(&view(10.3), &mut marks) != l);
        assert!(show(&view(12.0), &mut marks).is_empty() && marks.bursts.is_empty());
    }
    #[test]
    fn birds_go_up_when_somebody_comes_and_are_gone_for_a_while() {
        let mut marks = Marks::default();
        let mut now = Now { hour: 10.0, mm: 800.0, ..Default::default() };
        let count = |v: &View, now: &Now, marks: &mut Marks| {
            let mut l = vec![];
            birds(&mut Out { l: &mut l, eye: v.eye }, v, now, marks, &|_| (0.0, -1.0));
            l
        };
        let v = view(10.0);
        let sat = count(&v, &now, &mut marks);
        assert!(!sat.is_empty() && marks.flushed.is_empty());
        let near = Vec3::from(sat[0].at) + v.eye;
        now.walkers = vec![(0, near)];
        count(&v, &now, &mut marks);
        assert!(!marks.flushed.is_empty());
        let up = count(&view(12.0), &now, &mut marks);
        assert!(up.iter().any(|m| m.at[1] + v.eye.y > near.y + 3.0));
        now.walkers.clear();
        assert!(count(&view(30.0), &now, &mut marks).len() < sat.len());
        assert!(count(&view(100.0), &now, &mut marks).len() == sat.len());
    }
    #[test]
    fn grass_stays_down_and_then_springs_back() {
        let mut t = Trample::default();
        t.step(0.1, Vec2::new(5.0, 0.0), 0.0);
        let r = |t: &Trample| t.touch([[0.0; 4]; 4], None)[4][3];
        assert!(r(&t) > 0.33);
        t.step(2.5, Vec2::new(5.0, 0.0), 0.0);
        assert!(r(&t) > 0.33);
        t.step(3.0, Vec2::new(5.0, 0.0), 0.0);
        assert_eq!(r(&t), 0.0);
    }
    #[test]
    fn the_card_reads_a_mote_as_it_is_written() {
        assert_eq!(std::mem::size_of::<Mote>(), 64);
        let text = include_str!("motes.wgsl");
        for (name, is) in [("PUFF", PUFF), ("DOT", DOT), ("LEAF", LEAF), ("PRINT", PRINT)] {
            assert!(text.contains(&format!("const {name}: u32 = {is}u;")), "{name} is {is} here");
        }
    }
}
