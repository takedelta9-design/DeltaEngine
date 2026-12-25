// 300 years of animals. The big ones live one by one, in steps of half an hour, and whoever has nothing to do in a step is skipped; the small ones
// are a number in every patch of land (256 m). What there is of each kind, and the numbers everything is balanced with: kinds.rs, made by gen_kinds.py.
// The land is cut into tiles of 16 x 16 patches (4 km) that take turns, so that two that touch never run at the same time; once a week everybody is
// counted, and then they look further than their own tile: for a mate, or for a place to live. Whatever is left to chance comes from the
// number of the animal and the time (`Dice`), so the same seed gives the same animals on any number of threads.
// Nothing keeps a kind alive: what is gone is gone.
pub mod farms;
pub mod io;
pub mod kinds;

use crate::look::Watch;
use crate::End;
use kinds::*;
use rayon::prelude::*;
use std::path::Path;
use std::time::Instant;

pub const N: usize = 1024; // patches of 256 m
pub const S: usize = 16; // patches along a tile
pub const T: usize = N / S; // tiles a side
pub const YEARS: i32 = 300;
pub const YEAR: i32 = 365;
pub const STEPS: i32 = 48; // a day
pub const NONE: u32 = u32::MAX;
const WEEK: i32 = 7;
const BLOCK: i32 = 4; // days a tile goes on by itself before the next one has its turn: 4 and then 3, a week. Who walks into a tile that has had its turn waits there
const SMALL_EVERY: i32 = 28; // days between two looks at what is only counted
const FULL: f32 = 0.8; // how much of the room there is for them is taken when it begins
const AREA: f32 = 0.065536; // square kilometres of a patch
const MEAT: f32 = 0.7; // the share of a body that can be eaten
const NIGHT_LOOKS: usize = 90; // how many animals a hunter looks at before it makes up its mind

#[inline]
pub fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
#[derive(Clone, Copy)]
pub struct Dice(u64);
impl Dice {
    #[inline]
    pub fn new(a: u64, b: u64) -> Dice {
        Dice(mix(a ^ b.wrapping_mul(0x9e3779b97f4a7c15)))
    }
    #[inline]
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        mix(self.0)
    }
    #[inline]
    pub fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    #[inline]
    pub fn below(&mut self, n: usize) -> usize {
        (((self.next() >> 32) * n as u64) >> 32) as usize
    }
    #[inline]
    pub fn luck(&mut self, p: f32) -> bool {
        self.f() < p
    }
    #[inline]
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    fn about(&mut self, r: i32) -> i32 {
        self.below(r as usize * 2 + 1) as i32 - r
    }
}

#[derive(Clone, Copy)]
#[repr(C, align(64))]
pub struct Patch {
    pub first: u32, // of the animals in it
    pub biome: u32, // 0: sea
    pub grass: f32, // kg
    pub most: f32,
    pub soil: f32,
    pub wet: f32,
    pub carrion: f32, // kg that can be eaten
    pub dung: f32,
    pub temp: f32, // the mean of a year; `swing` more in summer, as much less in winter
    pub swing: f32,
    pub rain: f32,
    pub wood: f32,
    pub folk: f32,  // people who live here
    pub yards: f32, // farms
    pub small: [f32; NS],
    pub seeds: [f32; 12],
}
#[derive(Clone)]
pub struct Beast {
    pub id: u64,
    pub mother: u64,
    pub father: u64,
    pub herd: u64,
    pub mate: u64, // the father of the young she carries
    pub due: i32,  // the half hour in which it does something again
    pub last: i32,
    pub born: i32,  // day
    pub young: i32, // the day they come
    pub bred: i32,  // the day the last ones came
    pub prev: u32,  // the next ones in its patch
    pub next: u32,
    pub x: u16,
    pub y: u16,
    pub hx: u16, // home
    pub hy: u16,
    pub food: f32, // what it has on its ribs: 1 full, 0 nothing
    pub health: f32, // 0..100
    pub kind: u8,
    pub male: bool,
    pub alive: bool,
    pub orphan: bool,
    pub kin: bool, // she carries young of a father of her own blood
    pub traits: [u8; 6],
    pub his: [u8; 6],
    pub seeds: [u8; 6],
}
pub const SHY: usize = 2;
pub const SPEED: usize = 3;
pub const YIELD: usize = 5;

#[derive(Clone, Copy)]
#[repr(usize)]
pub enum Why { Animals, People, Starved, Old, Other } // illness, accidents and the first weeks are other
pub const BORN: usize = 5;
pub const CAME: usize = 6; // by ship
pub type Counts = [[u64; 7]; NB];

// a grown one, as others see it who look for a mate or a herd
#[derive(Clone, Copy)]
struct Grown { id: u64, mother: u64, father: u64, herd: u64, hx: u16, hy: u16, male: bool, traits: [u8; 6] }

#[derive(Default)]
pub struct Tile {
    pub beasts: Vec<Beast>,
    free: Vec<u32>,
    due: Vec<Vec<u32>>,
    out: Vec<Vec<Beast>>, // on their way to the tiles around it
    grown: Vec<Grown>,    // by kind; those of kind k from firsts[k] on
    firsts: Vec<u32>,
    n: Vec<u32>,
    flights: Vec<(u32, u16, u16)>, // birds that settle somewhere else
    made: u64,
    land: bool,
    temp: f32,
    swing: f32,
    rain: f32,
    lean: f32, // 0 plenty .. 1 and more: snow or drought
    acts: u64,
    moves: u64,
    after_death: u64,
    days: u64,
    counts: Vec<[u64; 7]>, // of each kind, see Why
}

pub struct Shared<T>(*mut T);
unsafe impl<T> Sync for Shared<T> {}
impl<T> Shared<T> {
    #[inline]
    #[allow(clippy::mut_from_ref)]
    unsafe fn at(&self, i: usize) -> &mut T {
        &mut *self.0.add(i)
    }
}
#[inline]
pub fn tile_of(x: usize, y: usize) -> usize {
    (y / S) * T + (x / S)
}
#[inline]
pub fn at(x: usize, y: usize) -> usize {
    tile_of(x, y) * S * S + (y % S) * S + (x % S)
}
#[inline]
pub fn wrap(a: i32) -> usize {
    (a & (N as i32 - 1)) as usize
}
// from a to b the short way
#[inline]
fn away(a: u16, b: i32) -> i32 {
    let d = (b - a as i32) & (N as i32 - 1);
    if d > N as i32 / 2 { d - N as i32 } else { d }
}
// -1 in the middle of winter, 1 in the middle of summer
fn warmth(day: i32) -> f32 {
    -((day as f32 - 20.0) / YEAR as f32 * std::f32::consts::TAU).cos()
}
// birds that go south are not here in winter
pub fn is_away(kind: usize, day: i32) -> bool {
    KINDS[kind].south && !(80..245).contains(&day.rem_euclid(YEAR))
}
pub fn weight(kind: usize, age: i32) -> f32 {
    KINDS[kind].kg * (0.12 + 0.88 * (age as f32 / KINDS[kind].first as f32).clamp(0.0, 1.0))
}
const ROUND: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];

// how bad the winters and droughts of a year are, 0..1: partly the same everywhere, partly by region of 32 km
fn severity(seed: u32, what: u64, year: i32, tile: usize) -> f32 {
    let region = (tile / T / 8 * 8 + tile % T / 8) as u64;
    let all = Dice::new(seed as u64 ^ what, year as u64).f();
    let here = Dice::new(seed as u64 ^ what ^ (region + 1) << 32, year as u64).f();
    0.55 * all + 0.45 * here
}

// what is the same for everybody in this week
pub struct Sim<'a> {
    p: Shared<Patch>,
    t: Shared<Tile>,
    biome: &'a [u16],
    room: &'a [[f32; NB]],  // how many of a kind a tile has room for
    crowd: &'a [[f32; NB]], // how full the land around is of its own kind: 1 as many as there is room for
    round: &'a [[f32; NB]], // how many of a kind there are around
    ills: &'a [(f32, f32)], // of the young and of the grown, as a rate for a day
    press: &'a [f32],       // hunting by people: the share of the game that is shot, as a rate for a year
    seed: u32,
    day: i32,
}

impl Sim<'_> {
    // ---- The lists: every animal is in the list of its patch
    #[inline]
    unsafe fn put(&self, t: &mut Tile, mut b: Beast) -> u32 {
        let p = self.p.at(at(b.x as usize, b.y as usize));
        let s = t.free.pop().unwrap_or(t.beasts.len() as u32);
        (b.prev, b.next) = (NONE, p.first);
        if p.first != NONE {
            t.beasts[p.first as usize].prev = s;
        }
        p.first = s;
        if s as usize == t.beasts.len() {
            t.beasts.push(b);
        } else {
            t.beasts[s as usize] = b;
        }
        s
    }
    #[inline]
    unsafe fn cut(&self, t: &mut Tile, s: u32) {
        let b = &t.beasts[s as usize];
        let (a, c, q) = (b.prev, b.next, at(b.x as usize, b.y as usize));
        if a == NONE {
            self.p.at(q).first = c;
        } else {
            t.beasts[a as usize].next = c;
        }
        if c != NONE {
            t.beasts[c as usize].prev = a;
        }
    }
    // `left`: the kg that lie there afterwards for whoever finds them
    unsafe fn dies(&self, t: &mut Tile, s: u32, why: Why, left: f32) {
        self.cut(t, s);
        let b = &mut t.beasts[s as usize];
        let p = self.p.at(at(b.x as usize, b.y as usize));
        p.carrion += left;
        for (k, n) in b.seeds.iter().enumerate() {
            p.seeds[k * 2] += *n as f32; // what it carried comes up where it lies
        }
        b.alive = false;
        t.counts[b.kind as usize][why as usize] += 1;
        t.free.push(s);
        let (id, kind, x, y, small) = (b.id, b.kind as usize, b.x as i32, b.y as i32, !b.male && b.bred > 0 && self.day - b.bred < KINDS[b.kind as usize].milk);
        if small {
            self.close(t, x, y, 2, |t, o| {
                let c = &mut t.beasts[o as usize];
                c.orphan |= c.kind as usize == kind && c.mother == id;
                true
            });
        }
    }
    // everybody within r patches, as far as the tile goes; until `f` has had enough
    #[inline]
    unsafe fn close(&self, t: &mut Tile, x: i32, y: i32, r: i32, mut f: impl FnMut(&mut Tile, u32) -> bool) {
        let (x0, y0) = (x & !(S as i32 - 1), y & !(S as i32 - 1));
        for j in (y - r).max(y0)..=(y + r).min(y0 + S as i32 - 1) {
            for i in (x - r).max(x0)..=(x + r).min(x0 + S as i32 - 1) {
                let mut o = self.p.at(at(i as usize, j as usize)).first;
                while o != NONE {
                    let next = t.beasts[o as usize].next;
                    if !f(t, o) {
                        return;
                    }
                    o = next;
                }
            }
        }
    }
    // up to 8 patches away, into the next tile as well
    #[inline]
    unsafe fn go(&self, t: &mut Tile, s: u32, d: (i32, i32)) {
        self.cut(t, s);
        t.moves += 1;
        let b = &mut t.beasts[s as usize];
        let (ox, oy) = (b.x as usize, b.y as usize);
        let (x, y) = (wrap(ox as i32 + d.0), wrap(oy as i32 + d.1));
        (b.x, b.y) = (x as u16, y as u16);
        if tile_of(x, y) == tile_of(ox, oy) {
            let p = self.p.at(at(x, y));
            (b.prev, b.next) = (NONE, p.first);
            let f = p.first;
            p.first = s;
            if f != NONE {
                t.beasts[f as usize].prev = s;
            }
            return;
        }
        let dx = if x / S == ox / S { 0 } else { d.0.signum() };
        let dy = if y / S == oy / S { 0 } else { d.1.signum() };
        let k = ROUND.iter().position(|r| *r == (dx, dy)).unwrap();
        let gone = b.clone();
        b.alive = false;
        t.free.push(s);
        t.out[k].push(gone);
    }
    unsafe fn arrive(&self, i: usize) {
        let t = self.t.at(i);
        let (tx, ty) = ((i % T) as i32, (i / T) as i32);
        for (k, d) in ROUND.iter().enumerate() {
            let n = ((ty + d.1) & (T as i32 - 1)) as usize * T + ((tx + d.0) & (T as i32 - 1)) as usize;
            let from = &mut self.t.at(n).out[7 - k];
            for b in from.drain(..) {
                self.put(t, b);
            }
        }
    }
    // ---- A day of a tile
    unsafe fn tile(&self, i: usize, days: i32) {
        let t = self.t.at(i);
        let start = self.day * STEPS;
        let end = start + days * STEPS;
        if self.day % WEEK == 0 {
            self.land(i);
        }
        if self.day % SMALL_EVERY == 0 {
            self.small(i);
        }
        self.arrive(i);
        for s in 0..t.beasts.len() {
            let b = &mut t.beasts[s];
            if b.alive {
                t.days += days as u64;
                if b.due < end {
                    if b.due < start {
                        // it had to wait for this tile: that time does not count, for hunger neither
                        b.last += start - b.due;
                        b.due = start;
                    }
                    t.due[(b.due - start) as usize].push(s as u32);
                }
            }
        }
        for s in 0..end - start {
            let mut l = std::mem::take(&mut t.due[s as usize]);
            for &o in &l {
                let b = &t.beasts[o as usize];
                if !b.alive || b.due != start + s {
                    continue;
                }
                self.act(i, t, o, start + s);
                let b = &t.beasts[o as usize];
                if b.alive && b.due < end {
                    t.due[(b.due - start) as usize].push(o);
                }
            }
            l.clear();
            t.due[s as usize] = l;
        }
    }
    // a week for the land: water, grass, what rots
    unsafe fn land(&self, i: usize) {
        let warm = warmth(self.day);
        let region = (i / T / 8 * 8 + i % T / 8) as u64;
        let mut w = Dice::new(region ^ (self.seed as u64) << 20 ^ 0xabc, self.day as u64);
        let (rains, cool) = (w.f(), w.f() * 4.0 - 2.0);
        let n = WEEK as f32;
        for q in i * S * S..(i + 1) * S * S {
            let p = self.p.at(q);
            if p.biome == 0 {
                continue;
            }
            let temp = p.temp + p.swing * warm + cool;
            let rain = if rains < 0.35 { p.rain / 365.0 / 0.35 } else { 0.0 };
            p.wet = (p.wet + n * rain * 0.02 - (n * (0.02 + temp.max(0.0) * 0.003)).min(0.9) * p.wet).clamp(0.02, 1.5);
            let grow = n * 0.055 * ((temp - 2.0) / 12.0).clamp(0.0, 1.0) * (p.wet * 2.0).min(1.0) * (0.5 + p.soil);
            p.grass = (p.grass + grow * (p.grass + 0.015 * p.most) * (1.0 - p.grass / p.most) - n * 0.0018 * p.grass).clamp(0.0, p.most * 1.1);
            let rot = (n * 0.05 * (temp.max(0.5) / 10.0).min(1.5)).min(0.9);
            p.soil = (p.soil + (p.carrion + p.dung) * rot * 1e-5 - n * 1e-6 * p.grass).clamp(0.05, 1.5);
            p.carrion -= p.carrion * rot;
            p.dung -= p.dung * rot;
        }
    }
    // four weeks for what is only counted, and for the seeds; some of both go a patch further
    unsafe fn small(&self, i: usize) {
        let warm = warmth(self.day);
        let region = (i / T / 8 * 8 + i % T / 8) as u64;
        // some years are good for mice, others for hares
        let good: [f32; NS] = std::array::from_fn(|k| 0.6 + 0.8 * Dice::new(region ^ (self.seed as u64) << 20 ^ (k as u64 + 1) << 8, (self.day / YEAR) as u64).f());
        let n = SMALL_EVERY as f32 / YEAR as f32;
        let t = self.t.at(i);
        let season = (0.75 + warm * (t.swing / 10.0).min(1.0)).max(0.0);
        let cold = (-(t.temp + t.swing * warm) / 20.0).clamp(0.0, 1.0);
        // towards as many as there is room for, fast while they are few; the cold takes some
        let up: [f32; NS] = std::array::from_fn(|k| (-SMALL_KINDS[k].grow * if k == FISH { 1.0 } else { season } * n).exp());
        let left: [f32; NS] = std::array::from_fn(|k| 1.0 - 0.5 * cold * n * SMALL_KINDS[k].grow.min(2.0));
        for q in i * S * S..(i + 1) * S * S {
            let p = self.p.at(q);
            if p.biome == 0 {
                continue;
            }
            let plants = 0.4 + 0.6 * (p.grass / p.most).max(p.wood).min(1.0);
            for k in 0..NS {
                let c = &SMALL_KINDS[k];
                let full = fits(p, k) * plants * good[k] + p.folk * c.person + p.yards * c.yard;
                let m = p.small[k];
                if full < 0.05 || m <= 0.0 {
                    p.small[k] = if m < 0.05 { 0.0 } else { m * 0.6 };
                    continue;
                }
                p.small[k] = full * m / (m + (full - m) * up[k]) * left[k];
            }
            for k in 0..12 {
                p.seeds[k] = p.seeds[k] * 0.95 + p.wood * season * 0.03 * k as f32;
            }
        }
        let (dx, dy) = ROUND[Dice::new(region ^ 0xd1f, self.day as u64).below(8)];
        let (x0, y0) = ((i % T * S) as i32, (i / T * S) as i32);
        for y in 0..S as i32 {
            for x in 0..S as i32 {
                let p = self.p.at(at((x0 + x) as usize, (y0 + y) as usize));
                let o = self.p.at(at(wrap(x0 + x + dx), wrap(y0 + y + dy)));
                if p.biome == 0 || o.biome == 0 {
                    continue;
                }
                for k in 0..12 {
                    let g = p.seeds[k] * 0.1;
                    p.seeds[k] -= g;
                    o.seeds[k] += g;
                }
                for k in 0..NS {
                    let g = p.small[k] * 0.05;
                    p.small[k] -= g;
                    o.small[k] += g;
                }
            }
        }
    }

    // ---- What one animal does when its time has come
    unsafe fn act(&self, i: usize, t: &mut Tile, s: u32, now: i32) {
        if !t.beasts[s as usize].alive {
            t.after_death += 1;
            return;
        }
        t.acts += 1;
        let day = now / STEPS;
        if t.beasts[s as usize].young > 0 && day >= t.beasts[s as usize].young {
            self.birth(t, s, now);
        }
        // (a pointer, so that the lists of the tile can be used meanwhile; nothing in here makes the list longer)
        let b = &mut *t.beasts.as_mut_ptr().add(s as usize);
        let kind = b.kind as usize;
        let k = &KINDS[kind];
        let mut r = Dice::new(b.id, now as u64);
        let days = (now - b.last) as f32 / STEPS as f32;
        b.last = now;
        let age = day - b.born;
        let p = self.p.at(at(b.x as usize, b.y as usize));
        let milk = age < k.milk && !b.orphan;
        let asleep = k.hibernates && warmth(day) < -0.25 && t.temp - t.swing < 2.0;
        let crowd = if k.farm { 0.6 } else { self.crowd[i][kind] };

        // hunger, and what grows
        if k.farm {
            b.food = 0.9;
            if k.grass {
                let e = (k.kg * 0.025 * days).min(p.grass * 0.2);
                p.grass -= e;
                p.dung += e * 0.3;
            }
        } else if !milk {
            let mut f = if asleep { -0.1 } else if age < k.milk { -2.5 } else { -1.0 };
            if k.plant > 0.0 && !asleep {
                // the more there are, the less good food there is for each
                let share = 1.0 / (1.0 + 0.8 * (crowd - 0.6).max(0.0));
                let bare = if p.grass < p.most * 0.05 { 0.7 } else { 1.0 };
                f += 1.6 * k.plant * (1.0 - t.lean * (1.0 - k.hardy)).max(0.05) * share * bare;
                let e = (k.kg * 0.025 * days * k.plant).min(p.grass * 0.2);
                p.grass -= e;
                p.dung += e * 0.3;
            }
            let lasts = if age < YEAR { k.lasts * 0.6 } else { k.lasts };
            b.food = (b.food + days * f / lasts).min(1.0);
            if k.south && days > 60.0 {
                b.food = 0.8; // it did not go hungry where it was
            }
        }
        if b.food <= 0.0 {
            b.food = 0.0;
            b.health -= days * 4.0;
        } else if b.food > 0.35 {
            b.health = (b.health + days * 1.5).min(100.0);
        }
        // what can happen to it
        let ill = if age < YEAR { self.ills[kind].0 * (0.6 + 0.6 * crowd * crowd).min(3.0) } else { self.ills[kind].1 * (1.0 + (crowd - 1.0).max(0.0) * 2.0).min(4.0) };
        let old = if age > k.life { 1.0 / (0.12 * k.life as f32) } else { 0.0 };
        let shot = if k.farm { 0.0 } else { self.press[i] / YEAR as f32 * k.game * (1.4 - 0.8 * b.traits[SHY] as f32 / 255.0) };
        let u = r.f() / days.max(0.02);
        let kg = weight(kind, age);
        if b.health <= 0.0 {
            return self.dies(t, s, Why::Starved, kg * MEAT * 0.6);
        } else if u < ill {
            return self.dies(t, s, Why::Other, kg * MEAT);
        } else if u < ill + old {
            return self.dies(t, s, Why::Old, kg * MEAT);
        } else if u < ill + old + shot {
            return self.dies(t, s, Why::People, kg * 0.1);
        }
        if is_away(kind, day) {
            let spring = (day / YEAR + (day % YEAR >= 245) as i32) * YEAR + 80 + (b.id % 14) as i32;
            b.due = spring * STEPS + 14;
            return;
        }
        if asleep {
            b.due = now + STEPS * 7;
            return;
        }
        if k.farm {
            // out in the morning, never far from the house. Whoever keeps it sees to the rest: farms.rs
            if k.prey_small != 0 {
                self.catch(p, k, 0.5, &mut r); // cats
            }
            let to = (b.hx as i32 + r.about(1), b.hy as i32 + r.about(1));
            b.due = (day + 2) * STEPS + 14 + r.below(16) as i32;
            let d = (away(b.x, to.0), away(b.y, to.1));
            if d != (0, 0) && d.0.abs().max(d.1.abs()) < 8 && self.biome[wrap(to.1) * N + wrap(to.0)] != 0 {
                self.go(t, s, d);
            }
            return;
        }

        // meat
        let eats = k.prey_small != 0 || k.skill > 0.0 || k.carrion;
        let mut wait = if eats && k.plant < 0.5 { if k.skill > 0.0 { 10 } else { 20 } } else { 26 + r.below(20) as i32 };
        let mut hungry = eats && !milk && b.food < 0.75;
        let mut trail = None;
        if hungry {
            let lacks = |b: &Beast| (1.0 - b.food) * k.lasts; // days
            if k.carrion || k.skill > 0.0 {
                // what lies about, a patch further as well
                let (x0, y0) = ((b.x as usize & !(S - 1)) as i32, (b.y as usize & !(S - 1)) as i32);
                for d in std::iter::once((0, 0)).chain(ROUND) {
                    let (x, y) = (b.x as i32 + d.0, b.y as i32 + d.1);
                    if x < x0 || y < y0 || x >= x0 + S as i32 || y >= y0 + S as i32 {
                        continue;
                    }
                    let o = self.p.at(at(x as usize, y as usize));
                    if o.carrion > k.need * 0.5 {
                        let e = o.carrion.min(lacks(b) * k.need);
                        o.carrion -= e;
                        b.food += e / k.need / k.lasts;
                        break;
                    }
                }
            }
            if b.food < 0.75 && k.prey_small != 0 {
                let e = self.catch(p, k, lacks(b).min(3.0) * k.need, &mut r);
                b.food += e / k.need / k.lasts;
            }
            if b.food < 0.7 && k.skill > 0.0 && age > k.milk {
                if self.hunt(t, s, now, &mut r) {
                    return;
                }
                wait = 3;
                // a trail it can follow: the nearest of a few that are somewhere in this tile
                for _ in 0..4 {
                    let c = &t.beasts[r.below(t.beasts.len())];
                    if c.alive && k.prey >> c.kind & 1 == 1 && KINDS[c.kind as usize].kg <= k.big * 4.0 && !is_away(c.kind as usize, day) {
                        let d = (away(b.x, c.x as i32), away(b.y, c.y as i32));
                        if trail.is_none_or(|e: (i32, i32)| d.0.abs().max(d.1.abs()) < e.0.abs().max(e.1.abs())) {
                            trail = Some(d);
                        }
                    }
                }
            }
            hungry = b.food < 0.75;
            if !hungry {
                wait = 20 + r.below(20) as i32;
            } else if k.skill == 0.0 {
                wait = 9;
            }
        } else if k.skill > 0.0 && k.plant < 0.5 {
            wait = 20 + r.below(20) as i32;
        }
        // seeds in the fur and in the stomach
        if k.plant > 0.0 && r.next() & 3 == 0 {
            let x = r.below(6);
            let g = p.seeds[x * 2].min(3.0) as u8;
            p.seeds[x * 2] += b.seeds[x] as f32 - g as f32;
            b.seeds[x] = g;
        }
        // where to: the whole herd goes the same way around its home, every few days another; who is hungry looks further every day
        let hunts = eats && k.plant < 0.5;
        let mut h = Dice::new(if k.group <= 2 { b.id } else { b.herd }, (now / if hunts && hungry { 8 } else { STEPS * 3 }) as u64);
        let mut to = (b.hx as i32, b.hy as i32);
        for _ in 0..3 {
            let q = (b.hx as i32 + h.about(k.range), b.hy as i32 + h.about(k.range));
            if self.biome[wrap(q.1) * N + wrap(q.0)] as u32 & k.biome != 0 {
                to = q;
                break;
            }
        }
        let far = trail.unwrap_or((away(b.x, to.0), away(b.y, to.1)));
        let wide = far.0.abs().max(far.1.abs());
        let mut step = if trail.is_some() { k.step + 2 } else { k.step };
        if wide > k.range * 2 + 4 {
            // on its way to a new home
            step = (step * 2).min(7);
            wait = wait.min(5);
        }
        let next = now + wait + (r.next() & 1) as i32;
        b.due = next + sleep(k.awake, next % STEPS, &mut r);
        if wide == 0 {
            return;
        }
        let d = (far.0.clamp(-step, step), far.1.clamp(-step, step));
        let dry = |d: (i32, i32)| self.biome[wrap(b.y as i32 + d.1) * N + wrap(b.x as i32 + d.0)];
        if dry(d) != 0 {
            return self.go(t, s, d);
        }
        // the sea is in the way: along the shore
        let mut best = (-9.0f32, (0, 0));
        for e in ROUND {
            if dry(e) != 0 {
                let v = (e.0 * far.0.signum() + e.1 * far.1.signum()) as f32 + r.f() * 1.5;
                if v > best.0 {
                    best = (v, e);
                }
            }
        }
        if best.1 != (0, 0) {
            self.go(t, s, best.1);
        }
    }
    // small prey of the patch, up to so many kg
    #[inline]
    fn catch(&self, p: &mut Patch, k: &Kind, want: f32, r: &mut Dice) -> f32 {
        let (mut got, from) = (0.0, r.below(NS));
        for q in 0..NS {
            let q = (from + q) % NS;
            if k.prey_small >> q & 1 == 1 && p.small[q] > 0.5 {
                let c = &SMALL_KINDS[q];
                let one = c.kg * c.each as f32;
                let n = ((want - got) / one).min(p.small[q] * 0.1);
                p.small[q] -= n;
                got += n * one;
                if got >= want * 0.99 {
                    break;
                }
            }
        }
        got
    }
    // looks around for something big; true if there is nothing more to do now
    unsafe fn hunt(&self, t: &mut Tile, s: u32, now: i32, r: &mut Dice) -> bool {
        let b = &mut *t.beasts.as_mut_ptr().add(s as usize);
        let k = &KINDS[b.kind as usize];
        let day = now / STEPS;
        let (mut best, mut looks) = ((0.0f32, NONE), 0);
        let sight = 2;
        self.close(t, b.x as i32, b.y as i32, sight, |t, o| {
            let c = &t.beasts[o as usize];
            looks += 1;
            if k.prey >> c.kind & 1 == 1 {
                let (ck, age) = (&KINDS[c.kind as usize], day - c.born);
                let kg = weight(c.kind as usize, age);
                if kg <= k.big && !is_away(c.kind as usize, day) {
                    // the young, the old and the sick are the easy ones
                    let easy = easy(c, ck, age) * if kg > 5.0 * k.kg { 0.25 } else { 1.0 };
                    let v = easy * (0.4 + r.f()) * (kg / k.kg * 2.0).min(1.0);
                    if v > best.0 {
                        best = (v, o);
                    }
                }
            }
            looks < NIGHT_LOOKS
        });
        if best.1 == NONE {
            return false;
        }
        let c = &t.beasts[best.1 as usize];
        let (ck, age) = (&KINDS[c.kind as usize], day - c.born);
        let easy = easy(c, ck, age) * if weight(c.kind as usize, age) > 5.0 * k.kg { 0.25 } else { 1.0 };
        if r.f() > k.skill * easy * (1.35 - 0.7 * c.traits[SPEED] as f32 / 255.0) {
            return false;
        }
        let (x, y, farm) = (c.x, c.y, ck.farm);
        let kg = weight(c.kind as usize, age) * MEAT;
        self.dies(t, best.1, Why::Animals, 0.0);
        let e = kg.min((1.0 - b.food) * k.lasts * k.need);
        b.food += e / k.need / k.lasts;
        let mut rest = kg - e;
        if k.group > 2 && rest > k.need {
            // the pack eats with it
            let (kind, herd) = (b.kind, b.herd);
            self.close(t, x as i32, y as i32, 6, |t, o| {
                let c = &mut t.beasts[o as usize];
                if c.herd == herd && c.kind == kind && o != s && c.food < 0.9 {
                    let e = rest.min((1.0 - c.food) * k.lasts * k.need);
                    c.food += e / k.need / k.lasts;
                    rest -= e;
                }
                rest > k.need
            });
        }
        self.p.at(at(x as usize, y as usize)).carrion += rest; // for the foxes and ravens
        if farm && r.f() < 0.15 {
            // whoever takes cattle is waited for
            self.dies(t, s, Why::People, 0.0);
            return true;
        }
        let next = now + if b.food > 0.75 { 20 + r.below(20) as i32 } else { 6 };
        b.due = next + sleep(k.awake, next % STEPS, r);
        let d = (away(b.x, x as i32), away(b.y, y as i32));
        if d != (0, 0) {
            self.go(t, s, d);
        }
        true
    }
    unsafe fn birth(&self, t: &mut Tile, s: u32, now: i32) {
        let day = now / STEPS;
        let m = &mut t.beasts[s as usize];
        let k = &KINDS[m.kind as usize];
        let mut r = Dice::new(m.id ^ 0xb1b1, now as u64);
        (m.young, m.bred) = (0, day);
        let m = m.clone();
        let mut n = (k.litter + r.f() * 0.999) as usize;
        if m.food < 0.15 {
            n /= 2; // she has nothing to give
        }
        for _ in 0..n.min(12) {
            t.made += 1;
            let id = mix((m.id ^ t.made << 40).wrapping_add(now as u64));
            let traits = std::array::from_fn(|x| ((m.traits[x] as i32 + m.his[x] as i32) / 2 + r.about(14)).clamp(0, 255) as u8);
            t.counts[m.kind as usize][BORN] += 1;
            let next = now + STEPS * BLOCK + (id % 9) as i32;
            self.put(t, Beast { id, mother: m.id, father: m.mate, mate: 0, born: day, young: 0, bred: 0, food: 0.8, health: if m.kin { 50.0 } else { 90.0 }, male: id >> 20 & 1 == 1, orphan: false, kin: false, traits, his: [0; 6], seeds: [0; 6], due: next, last: now, ..m.clone() });
        }
    }

    // ---- Once a week: everybody is counted
    unsafe fn count(&self, i: usize) {
        let t = self.t.at(i);
        t.n.iter_mut().for_each(|n| *n = 0);
        let mut grown = [0u32; NB + 1];
        let is = |b: &Beast| b.alive && !KINDS[b.kind as usize].farm && self.day - b.born >= KINDS[b.kind as usize].first;
        for b in t.beasts.iter().filter(|b| b.alive) {
            t.n[b.kind as usize] += 1;
            grown[b.kind as usize + 1] += is(b) as u32;
        }
        (0..NB).for_each(|k| grown[k + 1] += grown[k]);
        t.firsts.copy_from_slice(&grown);
        t.grown.clear();
        t.grown.resize(grown[NB] as usize, Grown { id: 0, mother: 0, father: 0, herd: 0, hx: 0, hy: 0, male: false, traits: [0; 6] });
        for b in t.beasts.iter().filter(|b| is(b)) {
            let q = &mut grown[b.kind as usize];
            t.grown[*q as usize] = Grown { id: b.id, mother: b.mother, father: b.father, herd: b.herd, hx: b.hx, hy: b.hy, male: b.male, traits: b.traits };
            *q += 1;
        }
        // how lean the time is: snow where it is cold, drought where it is dry
        let region = (i / T / 8 * 8 + i % T / 8) as u64;
        let week = Dice::new(self.seed as u64 ^ (region + 77) << 24, self.day as u64).f() * 4.0 - 2.0;
        let temp = t.temp + t.swing * warmth(self.day) + week;
        let year = self.day / YEAR;
        let winter = severity(self.seed, 0x5e0e, (self.day + YEAR / 2) / YEAR, i);
        let snow = ((1.0 - temp) / 11.0).clamp(0.0, 1.15) * (0.72 + 0.65 * winter.powi(3));
        let dry = if t.temp > 12.0 { ((1100.0 - t.rain) / 900.0).clamp(0.0, 1.0) * (0.35 - 0.9 * warmth(self.day)).clamp(0.0, 1.0) * (0.55 + 0.95 * severity(self.seed, 0xd2e7, year, i).powi(3)) } else { 0.0 };
        t.lean = snow.max(dry);
    }
    fn tiles_at(i: usize, ring: i32) -> impl Iterator<Item = usize> {
        let (x, y) = ((i % T) as i32, (i / T) as i32);
        (-ring..=ring).flat_map(move |b| (-ring..=ring).filter(move |a| a.abs().max(b.abs()) == ring).map(move |a| ((y + b) & (T as i32 - 1)) as usize * T + ((x + a) & (T as i32 - 1)) as usize))
    }
    unsafe fn those(&self, i: usize, kind: usize) -> &[Grown] {
        let t = &*self.t.0.add(i);
        &t.grown[t.firsts[kind] as usize..t.firsts[kind + 1] as usize]
    }
    // mates, and new homes. Reads what `count` found out about the other tiles, changes only its own animals
    unsafe fn week(&self, i: usize) {
        let t = self.t.at(i);
        for s in 0..t.beasts.len() {
            let b = &mut *t.beasts.as_mut_ptr().add(s);
            let kind = b.kind as usize;
            let k = &KINDS[kind];
            if !b.alive || k.farm {
                continue;
            }
            let age = self.day - b.born;
            let crowd = self.crowd[i][kind];
            let mut r = Dice::new(b.id ^ 0x3eee, self.day as u64);
            // is it her time? Once a year, or more often; for a second try three weeks later
            if !b.male && b.young == 0 && age >= k.first && b.food > 0.4 && b.health > 50.0 {
                let tries = k.per_year.ceil() as i32;
                let turn = YEAR / tries;
                let date = if k.birth >= 0 { k.birth - k.carry + (b.id % 28) as i32 } else { (b.id % YEAR as u64) as i32 };
                let since = (self.day - date).rem_euclid(turn);
                // those that carry for a year or longer have no season: every three weeks, until as many years lie between two births as should
                let slow = k.carry > 340;
                let try_ = if slow { ((self.day / WEEK + (b.id % 3) as i32) % 3 != 0) as i32 * 2 + (b.id & 1) as i32 } else if since < WEEK { 0 } else if (21..21 + WEEK).contains(&since) { 1 } else { 2 };
                if try_ < 2 && self.day - b.bred > if slow { 10 } else { 40 } {
                    // whether she has young at all this year; where it is full, fewer do
                    let often = if slow { 21.0 / (YEAR as f32 / k.per_year - k.carry as f32) * 1.2 } else { k.per_year / tries as f32 * 1.1 };
                    let will = often.min(0.97) * (1.6 - 1.3 * crowd).clamp(0.02, 1.0) * (b.food * 1.6).min(1.0);
                    if Dice::new(b.id ^ 0x4a4a, if slow { self.day } else { (self.day - date).div_euclid(turn) } as u64).f() < will {
                        match self.mate(i, b, k, &mut r) {
                            Some((he, kin)) => {
                                (b.young, b.mate, b.his, b.kin) = (self.day + k.carry, he.id, he.traits, kin);
                                if k.group > 1 && b.herd == b.id && he.herd != b.herd {
                                    (b.herd, b.hx, b.hy) = (he.herd, he.hx, he.hy); // she moves in with him
                                }
                            }
                            None if try_ == 1 => self.leave(i, t, s as u32, k.km, true, &mut r), // nobody here: she goes to where others are
                            None => {}
                        }
                    }
                }
            }
            let hunger = b.food < if k.skill > 0.0 { 0.5 } else { 0.35 } && k.plant < 0.5 && age > k.milk * 2;
            let grown_up = (0..WEEK).contains(&(age - k.leave - (b.id % 60) as i32));
            if grown_up && (b.male || r.f() < k.fem) || hunger && r.f() < 0.35 || crowd > 1.1 && age > k.leave && b.young == 0 && r.f() < 0.02 * (crowd - 1.0) {
                self.leave(i, t, s as u32, k.km, false, &mut r);
            }
            // it does not get there: then it stays where it is
            let b = &mut *t.beasts.as_mut_ptr().add(s);
            let far = away(b.x, b.hx as i32).abs().max(away(b.y, b.hy as i32).abs());
            if far > k.range + 10 && r.f() < 0.1 && self.biome[b.y as usize * N + b.x as usize] as u32 & k.biome != 0 {
                (b.hx, b.hy, b.herd) = (b.x, b.y, b.id);
            }
        }
    }
    // the nearest males, best not of her own blood
    unsafe fn mate(&self, i: usize, b: &Beast, k: &Kind, r: &mut Dice) -> Option<(Grown, bool)> {
        let reach = if k.reach >= 3 { 7 } else if k.group <= 2 { k.reach + 2 } else { k.reach + 1 }; // the males of those that need much land walk for days
        let mut kin = None;
        for ring in 0..=reach {
            let mut best: Option<(f32, Grown)> = None;
            for j in Self::tiles_at(i, ring) {
                let l = self.those(j, b.kind as usize);
                let from = if l.is_empty() { 0 } else { r.below(l.len()) };
                for q in 0..l.len().min(24) {
                    let he = l[(from + q) % l.len()];
                    if !he.male {
                        continue;
                    }
                    let blood = he.id == b.father || he.mother != 0 && (he.mother == b.mother || he.mother == b.id) || he.father != 0 && he.father == b.father;
                    if blood {
                        kin = kin.or(Some(he));
                        continue;
                    }
                    let v = r.f() + he.traits[1] as f32 / 128.0 + if he.herd == b.herd { 1.0 } else { 0.0 };
                    if best.is_none_or(|b| v > b.0) {
                        best = Some((v, he));
                    }
                }
            }
            if let Some(b) = best {
                return Some((b.1, false));
            }
        }
        kin.filter(|_| r.f() < 0.7).map(|h| (h, true))
    }
    // looks for somewhere else to live, about so many km away: room, food, others of its kind, no people
    unsafe fn leave(&self, i: usize, t: &mut Tile, s: u32, km: f32, alone: bool, r: &mut Dice) {
        let b = &mut *t.beasts.as_mut_ptr().add(s as usize);
        let kind = b.kind as usize;
        let k = &KINDS[kind];
        let good = |j: usize| {
            let mut v = (1.0 - self.crowd[j][kind]).clamp(-1.0, 1.0) + if self.round[j][kind] > alone as u8 as f32 { if alone { 1.5 } else { 0.35 } } else { 0.0 } - 0.5 * self.press[j] * k.game;
            if k.skill > 0.0 && k.plant < 0.5 {
                let prey: f32 = (0..NB).filter(|q| k.prey >> q & 1 == 1).map(|q| self.round[j][q] * KINDS[q].kg.min(k.big) * MEAT / (KINDS[q].reach * 2 + 1).pow(2) as f32).sum::<f32>() * 9.0;
                v += 0.7 * (prey / (k.need * YEAR as f32) / 30.0).min(1.0);
            }
            v
        };
        let mut best = (good(i) - 0.2 + 0.3 * r.f(), NONE as usize);
        for _ in 0..8 {
            let (a, d) = (r.f() * std::f32::consts::TAU, km * 1000.0 / 256.0 * (0.2 + 1.3 * r.f()));
            let j = tile_of(wrap(b.x as i32 + (a.cos() * d) as i32), wrap(b.y as i32 + (a.sin() * d) as i32));
            if self.room[j][kind] <= 0.0 || j == i {
                continue;
            }
            let v = good(j) + 0.3 * r.f() - 0.2 * d / (km * 4.0);
            if v > best.0 {
                best = (v, j);
            }
        }
        let j = best.1;
        if j == NONE as usize {
            return;
        }
        // with others, or on its own
        let l = self.those(j, kind);
        let joins = if k.group >= 10 { 0.8 } else if k.group > 2 { 0.35 } else { 0.0 };
        let home = if !l.is_empty() && r.f() < joins {
            let o = &l[r.below(l.len())];
            Some((o.herd, o.hx, o.hy))
        } else {
            let (x0, y0) = (j % T * S, j / T * S);
            (0..16).map(|_| (x0 + r.below(S), y0 + r.below(S))).find(|q| self.biome[q.1 * N + q.0] as u32 & k.biome != 0).map(|q| (b.id, q.0 as u16, q.1 as u16))
        };
        let Some(home) = home else { return };
        (b.herd, b.hx, b.hy) = home;
        if k.bird {
            t.flights.push((s, home.1, home.2));
        }
    }
    // from one tile into any other; only while nothing else runs. Where it is then
    unsafe fn carry(&self, i: usize, s: u32, x: u16, y: u16) -> (usize, u32) {
        let t = self.t.at(i);
        if !t.beasts[s as usize].alive {
            return (i, s);
        }
        self.cut(t, s);
        let mut b = t.beasts[s as usize].clone();
        t.beasts[s as usize].alive = false;
        t.free.push(s);
        (b.x, b.y) = (x, y);
        let to = tile_of(x as usize, y as usize);
        (to, self.put(self.t.at(to), b))
    }
}
fn easy(c: &Beast, k: &Kind, age: i32) -> f32 {
    let v = if age < YEAR { 1.6 } else if age * 5 > k.life * 4 { 1.5 } else { 0.5 };
    v * if c.health < 70.0 || c.food < 0.25 { 1.7 } else { 1.0 } * if k.farm { 0.8 } else { 1.0 }
}
// how long until it is awake again
#[inline]
fn sleep(awake: u64, hour: i32, r: &mut Dice) -> i32 {
    if awake >> hour & 1 == 1 {
        return 0;
    }
    let all = (1u64 << STEPS) - 1;
    let m = (awake >> hour | awake << (STEPS - hour)) & all;
    if m == 0 { 0 } else { m.trailing_zeros() as i32 + (r.next() & 3) as i32 }
}

// how many of a counted kind a patch has room for in a usual year. The fish of a shore are those of the sea before it
#[inline]
fn fits(p: &Patch, k: usize) -> f32 {
    let c = &SMALL_KINDS[k];
    if p.biome & c.biome == 0 {
        return 0.0;
    }
    c.room * ((p.temp - c.cold) / 3.0).clamp(0.0, 1.0) * ((c.hot - p.temp) / 3.0).clamp(0.0, 1.0) * if k == FISH && p.biome & BIOME_COAST != 0 { 30.0 } else { 1.0 }
}

// the share of a kind that can be taken every year without it becoming fewer, about
fn spare(k: usize) -> f32 {
    let g = &KINDS[k];
    (0.4 * g.litter * g.per_year * (1.0 - g.yloss) - g.aloss - YEAR as f32 / g.life as f32).max(0.0)
}

// sums over the tiles around each, `r` in every direction
fn around(v: &[f32], r: i32) -> Vec<f32> {
    let w = |a: i32| (a & (T as i32 - 1)) as usize;
    let row: Vec<f32> = (0..T * T).map(|i| (-r..=r).map(|d| v[i / T * T + w((i % T) as i32 + d)]).sum()).collect();
    (0..T * T).map(|i| (-r..=r).map(|d| row[w((i / T) as i32 + d) * T + i % T]).sum()).collect()
}

pub struct Report {
    pub summary: String,
    pub hash: u64,
    pub ok: bool,
}
// the 300 years for a world that has its land and its people
pub fn make(dir: &Path, watch: &dyn Watch) -> Result<Report, End> {
    run(dir, YEARS, FULL, watch)
}
// `full`: how much of the room there is for them is taken when it begins
pub fn run(dir: &Path, years: i32, full: f32, watch: &dyn Watch) -> Result<Report, End> {
    let t0 = Instant::now();
    let io::WorldData { seed, mut patches, places, ago } = io::load_world(dir)?;
    let mut biome = vec![0u16; N * N];
    (0..N * N).for_each(|i| biome[i] = patches[at(i % N, i / N)].biome as u16);
    let mut tiles: Vec<Tile> = (0..T * T).map(|_| Tile { due: vec![vec![]; (STEPS * BLOCK) as usize], out: vec![vec![]; 8], firsts: vec![0; NB + 1], n: vec![0; NB], counts: vec![[0; 7]; NB], ..Default::default() }).collect();
    // how many of each kind every tile has room for
    let mut room = vec![[0.0f32; NB]; T * T];
    for (i, t) in tiles.iter_mut().enumerate() {
        let l: Vec<&Patch> = patches[i * S * S..(i + 1) * S * S].iter().filter(|p| p.biome != 0).collect();
        if l.is_empty() {
            continue;
        }
        t.land = true;
        let mean = |f: fn(&Patch) -> f32| l.iter().map(|p| f(p)).sum::<f32>() / l.len() as f32;
        (t.temp, t.swing, t.rain) = (mean(|p| p.temp), mean(|p| p.swing), mean(|p| p.rain));
        let mut meat = [0.0f32; NB]; // kg of it in the tile
        // (those that live on big prey come last: what they find has to be known)
        for hunts in [false, true] {
            for (k, c) in KINDS.iter().enumerate().filter(|(_, c)| (c.skill > 0.0 && c.big > 50.0 && c.plant < 0.5) == hunts) {
                room[i][k] = l.iter().filter(|p| p.biome & c.biome != 0).map(|p| {
                    let rich = if c.plant > 0.5 {
                        0.35 + 0.65 * (p.rain / 500.0).min(1.0)
                    } else if !hunts && c.prey_small != 0 {
                        // where there is something for it to catch: enough for forty days in every patch is plenty
                        ((0..NS).filter(|q| c.prey_small >> q & 1 == 1).map(|q| fits(p, q) * SMALL_KINDS[q].kg * SMALL_KINDS[q].each as f32).sum::<f32>() / (c.need * 40.0)).min(1.0)
                    } else {
                        1.0
                    };
                    ((p.temp - c.cold) / 3.0).clamp(0.0, 1.0) * ((c.hot - p.temp) / 3.0).clamp(0.0, 1.0) * rich
                }).sum::<f32>() * AREA * c.dens;
                meat[k] = room[i][k] * c.kg.min(c.big.max(c.kg)) * MEAT;
                if hunts {
                    // not more of them than can live on what the game can spare in a year: not half of what it would grow by
                    let game: f32 = (0..NB).filter(|q| c.prey >> q & 1 == 1 && !KINDS[*q].farm).map(|q| {
                        meat[q] * (c.big / KINDS[q].kg).min(1.0) * spare(q) * 0.4
                    }).sum();
                    let small: f32 = (0..NS).filter(|q| c.prey_small >> q & 1 == 1).map(|q| l.iter().map(|p| fits(p, q)).sum::<f32>() * SMALL_KINDS[q].kg * SMALL_KINDS[q].each as f32).sum();
                    room[i][k] = room[i][k].min((game + small * 0.3) / (c.need * YEAR as f32));
                }
            }
        }
    }
    let boxed = |v: &[[f32; NB]]| -> Vec<[f32; NB]> {
        let l: Vec<Vec<f32>> = (0..NB).into_par_iter().map(|k| around(&v.iter().map(|t| t[k]).collect::<Vec<_>>(), KINDS[k].reach)).collect();
        (0..T * T).map(|i| std::array::from_fn(|k| l[k][i])).collect()
    };
    let room_round = boxed(&room);
    // what each kind of big game is worth to the hunters that live on it
    let worth: Vec<(usize, Vec<(usize, f32)>)> = KINDS.iter().enumerate().filter(|(_, c)| c.skill > 0.0 && c.big > 50.0 && c.plant < 0.5 && c.prey_small == 0).map(|(k, c)| {
        (k, (0..NB).filter(|q| c.prey >> q & 1 == 1 && !KINDS[*q].farm).map(|q| (q, KINDS[q].kg.min(c.big) * (c.big / KINDS[q].kg).min(1.0) * spare(q) / (KINDS[q].reach * 2 + 1).pow(2) as f32)).collect())
    }).collect();
    let turns: Vec<Vec<usize>> = (0..4).map(|c| (0..T * T).filter(|i| i % T % 2 + i / T % 2 * 2 == c && tiles[*i].land).collect()).collect();
    let land: Vec<usize> = (0..T * T).filter(|i| tiles[*i].land).collect();
    let mut round = vec![[0.0f32; NB]; T * T];
    let mut crowd = vec![[0.0f32; NB]; T * T];
    let mut press = vec![0.0f32; T * T];
    let per_day = |share: f32| -(1.0 - share).ln() / YEAR as f32;
    let ills: Vec<(f32, f32)> = KINDS.iter().map(|k| (per_day(k.yloss), per_day(k.aloss))).collect();
    let mut farms = farms::Farms::new(places, seed, ago);
    macro_rules! sim {
        ($day:expr) => {
            Sim { p: Shared(patches.as_mut_ptr()), t: Shared(tiles.as_mut_ptr()), biome: &biome, room: &room, crowd: &crowd, round: &round, ills: &ills, press: &press, seed, day: $day }
        };
    }
    // the small ones: as many as there is room for. The big ones: herd by herd
    unsafe {
        let sim = sim!(0);
        for i in &land {
            for q in i * S * S..(i + 1) * S * S {
                let p = sim.p.at(q);
                for k in 0..NS {
                    if p.biome & SMALL_KINDS[k].biome != 0 {
                        p.small[k] = fits(p, k) * 0.6;
                    }
                }
            }
        }
        let mut r = Dice::new(seed as u64, 0xBEEF_1234);
        for (kind, k) in KINDS.iter().enumerate() {
            let mut upto = Vec::with_capacity(T * T);
            let all = room.iter().fold(0.0f64, |s, t| { upto.push(s + t[kind] as f64); s + t[kind] as f64 });
            // hunters begin with fewer: it is easier for them to become more than for their prey
            let mut left = (all * full as f64 * if k.skill > 0.0 && k.plant < 0.5 { 0.7 } else { 1.0 }).round() as i32;
            let mut tries = 0;
            while left > 0 && tries < 1_000_000 {
                tries += 1;
                let u = r.f() as f64 * all;
                let i = upto.partition_point(|v| *v <= u).min(T * T - 1);
                let (x, y) = (i % T * S + r.below(S), i / T * S + r.below(S));
                let p = sim.p.at(at(x, y));
                if p.biome & k.biome == 0 || p.temp < k.cold || p.temp > k.hot {
                    continue;
                }
                let herd = r.next();
                for _ in 0..(1 + r.below(k.group as usize * 2)).min(left as usize) {
                    let id = r.next();
                    let age = (r.f().powf(1.5) * k.life as f32) as i32;
                    let traits = std::array::from_fn(|_| (128 + r.about(30) + r.about(30)) as u8);
                    sim.put(sim.t.at(i), Beast { id, mother: 0, father: 0, herd, mate: 0, due: r.below(STEPS as usize) as i32, last: 0, born: -age, young: 0, bred: 0, prev: NONE, next: NONE, x: x as u16, y: y as u16, hx: x as u16, hy: y as u16, food: 0.6 + r.f() * 0.4, health: 100.0, kind: kind as u8, male: id >> 21 & 1 == 1, alive: true, orphan: false, kin: false, traits, his: [0; 6], seeds: [0; 6] });
                    left -= 1;
                }
            }
        }
    }
    let alive = |tiles: &[Tile]| {
        let mut c = [0u64; NB];
        tiles.iter().flat_map(|t| t.beasts.iter().filter(|b| b.alive).chain(t.out.iter().flatten())).for_each(|b| c[b.kind as usize] += 1);
        c
    };
    let start = alive(&tiles);
    let mut died_out: [i32; NB] = std::array::from_fn(|k| if start[k] > 0 { -1 } else { 0 });
    let mut table = String::from("year,kind,alive,born,killed by animals,killed by people,starved,old age,other,came by ship\n");
    let line = |table: &mut String, year: i32, k: usize, n: u64, c: &[u64; 7]| table.push_str(&format!("{year},{},{n},{},{},{},{},{},{},{}\n", KINDS[k].name, c[BORN], c[0], c[1], c[2], c[3], c[4], c[CAME]));
    (0..NB).for_each(|k| line(&mut table, 0, k, start[k], &[0; 7]));
    let mut told: Box<Counts> = Box::new([[0; 7]; NB]); // up to the last line of the table
    let mut ever = start;
    let sums = |tiles: &[Tile]| { let mut c: Box<Counts> = Box::new([[0; 7]; NB]); tiles.iter().for_each(|t| (0..NB).for_each(|k| (0..7).for_each(|j| c[k][j] += t.counts[k][j]))); c };

    let (mut day, mut year) = (0, 0);
    let mut spent = [0.0f64; 3];
    while day < years * YEAR {
        let c0 = Instant::now();
        if day / YEAR + 1 != year {
            year = day / YEAR + 1;
            farms.year(year, &mut patches, &tiles, &mut press);
        }
        if day % WEEK == 0 {
            let sim = sim!(day);
            for c in &turns {
                c.par_iter().with_min_len(8).for_each(|i| unsafe { sim.arrive(*i) });
            }
            if day % farms::MONTH == 0 {
                unsafe { farms.month(&sim) };
            }
            let c1 = Instant::now();
            land.par_iter().with_min_len(8).for_each(|i| unsafe { sim.count(*i) });
            round = boxed(&tiles.iter().map(|t| std::array::from_fn(|k| t.n[k] as f32)).collect::<Vec<_>>());
            crowd.iter_mut().zip(&round).zip(&room_round).for_each(|((c, n), r)| (0..NB).for_each(|k| c[k] = (n[k] / r[k].max(0.5)).min(4.0)));
            // where the game has become rare a pack needs more land: then there is room for fewer of them
            for i in &land {
                for (k, prey) in &worth {
                    let (now, full) = prey.iter().fold((0.0, 0.0), |s, (q, w)| (s.0 + round[*i][*q] * w, s.1 + room_round[*i][*q] * w));
                    crowd[*i][*k] = (crowd[*i][*k] / (now / (0.7 * full).max(0.01)).clamp(0.2, 1.0)).min(4.0);
                }
            }
            let sim = sim!(day);
            land.par_iter().with_min_len(8).for_each(|i| unsafe { sim.week(*i) });
            for i in &land {
                let mut l = std::mem::take(&mut tiles[*i].flights);
                let sim = sim!(day);
                l.drain(..).for_each(|f| unsafe { sim.carry(*i, f.0, f.1, f.2); });
                tiles[*i].flights = l;
            }
            spent[0] += (c1 - c0).as_secs_f64();
            spent[1] += c1.elapsed().as_secs_f64();
            if watch.stop() {
                return Err(End::Stopped);
            }
            watch.part(day as f32 / (years * YEAR) as f32);
        }
        let c0 = Instant::now();
        let days = if day % WEEK == 0 { BLOCK } else { WEEK - BLOCK }.min(years * YEAR - day);
        let sim = sim!(day);
        for c in &turns {
            c.par_iter().with_min_len(4).for_each(|i| unsafe { sim.tile(*i, days) });
        }
        spent[2] += c0.elapsed().as_secs_f64();
        day += days;
        if day / YEAR + 1 != year {
            // the year is over
            let n = alive(&tiles);
            watch.say(format!("Year {year}"), format!("{} animals. They graze and hunt, have young, wander off, starve and die.", crate::people::thousands(n.iter().sum::<u64>() as usize)));
            for k in 0..NB {
                ever[k] = ever[k].max(n[k]);
                if ever[k] > 0 && n[k] == 0 && died_out[k] <= 0 {
                    died_out[k] = year;
                } else if n[k] > 0 && died_out[k] >= 0 {
                    died_out[k] = -1; // came by ship
                }
            }
            if year % 10 == 0 || day >= years * YEAR {
                let c = sums(&tiles);
                (0..NB).for_each(|k| line(&mut table, year, k, n[k], &std::array::from_fn(|j| c[k][j] - told[k][j])));
                told = c;
                let _ = std::fs::write(dir.join("animals_years.csv"), &table);
            }
        }
    }
    // whoever is on the way between two tiles arrives
    {
        let sim = sim!(years * YEAR);
        turns.iter().for_each(|c| c.par_iter().with_min_len(4).for_each(|i| unsafe { sim.arrive(*i) }));
    }

    // ---- Does it all fit together?
    let today = years * YEAR;
    let (c, end) = (sums(&tiles), alive(&tiles));
    let mut wrong = vec![];
    let mut bad = |what: &str, n: usize| if n > 0 { wrong.push(format!("{what}: {n}")) };
    bad("kinds whose books do not add up", (0..NB).filter(|k| start[*k] + c[*k][BORN] + c[*k][CAME] != end[*k] + c[*k][..5].iter().sum::<u64>()).count());
    bad("did something after death", tiles.iter().map(|t| t.after_death as usize).sum());
    let mut seen: Vec<Vec<bool>> = tiles.iter().map(|t| vec![false; t.beasts.len()]).collect();
    let (mut lists, mut in_sea) = (0, 0);
    for (q, p) in patches.iter().enumerate() {
        let (i, mut o, mut prev) = (q / (S * S), p.first, NONE);
        while o != NONE {
            let b = &tiles[i].beasts[o as usize];
            if seen[i][o as usize] || !b.alive || b.prev != prev || at(b.x as usize, b.y as usize) != q {
                lists += 1;
                break;
            }
            seen[i][o as usize] = true;
            in_sea += (p.biome == 0) as usize;
            (prev, o) = (o, b.next);
        }
    }
    bad("lists of patches that are broken", lists);
    bad("animals in the sea", in_sea);
    bad("animals in no patch", tiles.iter().zip(&seen).map(|(t, s)| t.beasts.iter().zip(s).filter(|(b, s)| b.alive && !**s).count()).sum());
    bad("animals on their way to nowhere", tiles.iter().flat_map(|t| &t.out).map(|v| v.len()).sum());
    bad("patches with less than nothing in them", patches.iter().filter(|p| [p.grass, p.soil, p.wet, p.carrion, p.dung].iter().chain(&p.small).chain(&p.seeds).any(|v| !v.is_finite() || *v < 0.0)).count());
    let all: Vec<&Beast> = tiles.iter().flat_map(|t| t.beasts.iter().filter(|b| b.alive)).collect();
    let ids: std::collections::HashMap<u64, &Beast> = all.iter().map(|b| (b.id, *b)).collect();
    bad("numbers that two animals have", all.len() - ids.len());
    bad("mothers too young, male or of another kind", all.iter().filter(|b| ids.get(&b.mother).is_some_and(|m| m.male || m.kind != b.kind || b.born - m.born < KINDS[b.kind as usize].first)).count());
    bad("fathers too young, female or of another kind", all.iter().filter(|b| ids.get(&b.father).is_some_and(|m| !m.male || m.kind != b.kind || b.born - m.born < KINDS[b.kind as usize].first)).count());
    bad("born after the end", all.iter().filter(|b| b.born > today).count());
    bad("farm animals nobody keeps", farms.strays(&all));

    let mut hash = 0u64;
    for b in &all {
        hash = mix(hash ^ b.id ^ (b.x as u64) << 48 ^ (b.y as u64) << 32 ^ b.due as u64 ^ (b.food.to_bits() as u64) << 8);
        hash = mix(hash ^ b.herd ^ b.father ^ (b.hx as u64) << 48 ^ (b.hy as u64) << 32 ^ b.young as u64);
    }
    for p in patches.iter().filter(|p| p.biome != 0) {
        hash = mix(hash ^ p.grass.to_bits() as u64 ^ (p.small[3].to_bits() as u64) << 32);
        hash = mix(hash ^ p.carrion.to_bits() as u64 ^ (p.seeds[4].to_bits() as u64) << 32);
    }

    let mut small = vec![[0u16; NS]; N * N];
    (0..N * N).for_each(|i| { let p = &patches[at(i % N, i / N)]; if p.biome != 0 { small[i] = std::array::from_fn(|k| p.small[k].round().clamp(0.0, 65535.0) as u16) } });
    let beasts = all.iter().map(|b| io::Live { id: b.id, mother: b.mother, father: b.father, herd: b.herd, born: b.born, young: b.young, kind: b.kind, male: b.male, health: b.health.clamp(1.0, 100.0) as u8, food: (b.food.clamp(0.0, 1.0) * 255.0) as u8, x: b.x, y: b.y, hx: b.hx, hy: b.hy, traits: b.traits }).collect();
    let found = io::Found { seed, years, beasts, small, died_out };
    io::save(dir, &found, hash)?;
    std::fs::write(dir.join("animals_years.csv"), &table)?;
    bad("animals.bin does not read back as it was written", !io::read(dir).is_some_and(|f| f.beasts == found.beasts && f.small == found.small && f.died_out == died_out && f.years == years) as usize);

    // in words
    let sum = |j: usize| c.iter().map(|k| k[j]).sum::<u64>();
    let (acts, days, moves) = tiles.iter().fold((0, 0, 0), |s, t| (s.0 + t.acts, s.1 + t.days, s.2 + t.moves));
    let mut o = format!("seconds: farms {:.1}, weekly {:.1}, tiles {:.1}\n", spent[0], spent[1], spent[2]);
    o += &format!("{} animals in the first year, {} after {years} years, {:.0} on average; {:.1} s on {} threads; each did something {:.1} times a day, {:.1} times it was a step to another patch\n", start.iter().sum::<u64>(), all.len(), days as f64 / today.max(1) as f64, t0.elapsed().as_secs_f64(), rayon::current_num_threads(), acts as f64 / days.max(1) as f64, moves as f64 / days.max(1) as f64);
    o += &format!("{} born, {} came by ship; killed by animals {}, by people {}, starved {}, of old age {}, of something else {}\n", sum(BORN), sum(CAME), sum(0), sum(1), sum(2), sum(3), sum(4));
    for k in 0..NB {
        let d: u64 = c[k][..5].iter().sum();
        let share = |j: usize| c[k][j] as f64 / d.max(1) as f64 * 100.0;
        o += &format!("{:14} {:6} {:6} | {:7} born | of those that died {:3.0} % by animals, {:3.0} % by people, {:3.0} % hunger, {:3.0} % age, {:3.0} % other{}\n", KINDS[k].name, start[k], end[k], c[k][BORN], share(0), share(1), share(2), share(3), share(4), if died_out[k] > 0 { format!(" | died out in year {}", died_out[k]) } else { String::new() });
    }
    o += &format!("counted: {}\n", (0..NS).map(|k| format!("{} {}", SMALL_KINDS[k].name, found.small.iter().map(|p| p[k] as u64).sum::<u64>() * SMALL_KINDS[k].each as u64)).collect::<Vec<_>>().join(", "));
    o += &format!("hash {hash:016x}\n");
    let ok = wrong.is_empty();
    o += &if ok { "everything fits together".into() } else { format!("WRONG: {}", wrong.join("; ")) };
    Ok(Report { summary: o, hash, ok })
}
