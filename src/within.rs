// The inside of the buildings of a city: how each storey is divided, where its doors, its stairs and the lift are, and what one bumps into. A storey is worked out
// when somebody comes near, always the same one, and let go of again (indoors.rs). It follows from the outside (facades.rs): no wall ends behind a window, and a
// room lies behind the windows that shine when its people are at home. furnish.rs puts in what stands there in that year.
//   Places count from the middle of the building: x along the front, z out to the street, y from the floor of the storey.
use crate::facades::{mix32, share, Hole, House, What};
use glam::{Vec2, Vec3};
use worldsim::city::Build;

pub const T: f32 = 0.12; // how thick a wall between two rooms is
pub const OUT: f32 = 0.30; // and the one to the street
pub const SLAB: f32 = 0.20; // a floor

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Use { Way, Stair, Lift, Hall, One, Living, Kitchen, Bed, Bath, Store, Shop, Lobby, Office, Class, Ward, Work, Nave }
use Use::*;

#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub what: Use,
    pub lo: Vec2,
    pub hi: Vec2,
    pub of: u8, // which home or business of the storey, as `Unit::slot` counts them; ALL: nobody's own
}
pub const ALL: u8 = 255;
impl Room {
    pub fn size(&self) -> Vec2 {
        self.hi - self.lo
    }
    pub fn has(&self, p: Vec2) -> bool {
        p.cmpge(self.lo).all() && p.cmple(self.hi).all()
    }
}
// an opening from room to room, or into the street (b = STREET)
#[derive(Clone, Copy, Debug)]
pub struct Door {
    pub a: u8,
    pub b: u8,
    pub at: Vec2,    // its middle, in the wall
    pub over: bool,  // one goes through along x, else along z
    pub half: f32,
    pub high: f32,
    pub leaf: bool,  // there is a door in it
}
pub const STREET: u8 = 255;
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub room: u8,
    pub face: u8, // 0: the front, 1: the back, 2: x = more, 3: x = less
    pub at: f32,  // its middle along the wall
    pub half: f32,
    pub lo: f32,
    pub hi: f32,
    pub what: What,
}
// what one bumps into and stands on. door: while that door is shut
#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub lo: Vec3,
    pub hi: Vec3,
    pub door: u8,
}
pub const NO: u8 = 255;
// what has to be known of a building to divide one of its storeys
#[derive(Clone)]
pub struct Shape {
    pub h: House,
    pub build: Build,
    pub j: u32,
    pub of: [Vec2; 2],    // this storey, from outside
    pub small: [Vec2; 2], // what all storeys have in common: there the stairs go
    pub blind: [bool; 4],
    pub units: u32, // on this storey
    pub now: u16,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Steps { None, Round, Straight }
pub struct Plan {
    pub rooms: Vec<Room>,
    pub doors: Vec<Door>,
    pub windows: Vec<Window>,
    pub steps: Steps,       // what sort of stairs there are, in the room that is a `Stair`
    pub up: bool,           // do they go on from here
    pub high: f32,          // from floor to floor
    pub lo: Vec2,           // the inner side of its outer walls
    pub hi: Vec2,
    pub first: bool,        // the ground floor
}

impl Shape {
    fn storeys(&self) -> u32 {
        self.h.half[3] as u32
    }
    fn high(&self) -> f32 {
        self.h.half[2]
    }
    // the openings in one of its walls: the middle along it, how wide the bay is, what is in it
    fn holes(&self, face: usize) -> Vec<(f32, f32, Hole)> {
        let [lo, hi] = self.of;
        let wide = if face < 2 { hi.x - lo.x } else { hi.y - lo.y };
        let (n, bay) = self.h.bays(face, wide);
        let m = self.h.more[0];
        (0..n).map(|i| {
            let u = m + (i as f32 + 0.5) * bay;
            let at = match face { 0 => lo.x + u, 1 => hi.x - u, 2 => hi.y - u, _ => lo.y + u };
            (at, bay, if self.blind[face] { Hole { half: 0.0, lo: 0.0, hi: 0.0, what: What::None } } else { self.h.hole(face, i, n, self.j, bay) })
        }).collect()
    }
    // where a wall may meet that side without ending in a window
    fn piers(&self, face: usize) -> Vec<f32> {
        let l = self.holes(face);
        let mut o: Vec<f32> = l.iter().flat_map(|(at, bay, _)| [at - bay * 0.5, at + bay * 0.5]).collect();
        o.sort_by(f32::total_cmp);
        o.dedup_by(|a, b| (*a - *b).abs() < 0.05);
        o
    }
    fn die(&self, n: u32) -> f32 {
        share(mix32(self.h.id[0], n))
    }
    fn storey_die(&self, n: u32) -> f32 {
        share(mix32(self.h.id[0] ^ (self.j + 1).wrapping_mul(0x5bd1_e995), n))
    }
}
// how many steps go up a storey, how high each is, how long
pub fn rise(high: f32, steep: bool) -> (u32, f32, f32) {
    let n = (high / if steep { 0.198 } else { 0.176 }).ceil();
    (n as u32, high / n, if steep { 0.215 } else { 0.26 })
}
// a stretch in pieces of about `want`, cut only where a wall may stand
fn split(a: f32, b: f32, piers: &[f32], want: f32, least: f32) -> Vec<(f32, f32)> {
    let mut o = vec![];
    let mut from = a;
    loop {
        let next = piers.iter().copied().filter(|p| *p - T * 0.5 - from >= least && b - *p - T * 0.5 >= least).min_by(|x, y| (x - from - want).abs().total_cmp(&(y - from - want).abs()));
        match next {
            Some(p) if b - from > want * 1.4 => {
                o.push((from, p - T * 0.5));
                from = p + T * 0.5;
            }
            _ => break,
        }
    }
    o.push((from, b));
    o
}

struct Maker<'a> {
    s: &'a Shape,
    p: Plan,
}
impl Maker<'_> {
    fn room(&mut self, what: Use, x: (f32, f32), z: (f32, f32), of: u8) -> usize {
        self.p.rooms.push(Room { what, lo: Vec2::new(x.0.min(x.1), z.0.min(z.1)), hi: Vec2::new(x.0.max(x.1), z.0.max(z.1)), of });
        self.p.rooms.len() - 1
    }
    // a way from one room into the one beside it. t: where along the piece of wall they share, 0..1
    fn door(&mut self, a: usize, b: usize, t: f32, half: f32, leaf: bool) -> bool {
        let (p, q) = (self.p.rooms[a], self.p.rooms[b]);
        let gap = |a: f32, b: f32| (a - b).abs() < T + 0.03;
        let over = gap(p.hi.x, q.lo.x) || gap(q.hi.x, p.lo.x);
        let along = gap(p.hi.y, q.lo.y) || gap(q.hi.y, p.lo.y);
        for over in [over.then_some(true), along.then_some(false)].into_iter().flatten() {
            let (lo, hi) = if over { (p.lo.y.max(q.lo.y), p.hi.y.min(q.hi.y)) } else { (p.lo.x.max(q.lo.x), p.hi.x.min(q.hi.x)) };
            let half = half.min((hi - lo) * 0.5 - 0.10);
            if half < 0.36 {
                continue;
            }
            // (doors of one wall do not stand in one another)
            let wall = if over { if p.hi.x < q.lo.x + 0.01 { (p.hi.x + q.lo.x) * 0.5 } else { (q.hi.x + p.lo.x) * 0.5 } } else if p.hi.y < q.lo.y + 0.01 { (p.hi.y + q.lo.y) * 0.5 } else { (q.hi.y + p.lo.y) * 0.5 };
            let u = (lo + half + 0.10).max(lo + (hi - lo) * t).min(hi - half - 0.10);
            let at = if over { Vec2::new(wall, u) } else { Vec2::new(u, wall) };
            let high = (self.p.high - SLAB - 0.25).min(if half > 0.7 { 2.4 } else if self.s.h.built() < 1850 { 1.95 } else { 2.05 });
            self.p.doors.push(Door { a: a as u8, b: b as u8, at, over, half, high, leaf });
            return true;
        }
        false
    }
    // what a room of a home is called in that year
    fn home(&self, what: Use) -> Use {
        // (water comes to the poor late: before, there is a stand with a jug, and a hut in the yard)
        if what == Bath && self.s.now < 1908 { Store } else { what }
    }

    // ---- one household in the whole house, or a shop under it. The front door opens into the front room, in a wide house into a hall
    fn dwelling(&mut self, big: bool) {
        let s = self.s;
        let (lo, hi) = (self.p.lo, self.p.hi);
        let w = hi.x - lo.x;
        let stairs = s.storeys() > 1;
        let (n, _, tread) = rise(s.high(), true);
        // the back part is as deep as the stairs are long
        let back = if stairs { ((n - 1) as f32 * tread + 1.12).min(hi.y - lo.y - 2.7) } else { ((hi.y - lo.y) * 0.40).clamp(2.0, 3.4) };
        let zc = lo.y + back;
        let (zb, zf) = ((lo.y, zc), (zc + T, hi.y));
        let ground = s.j == 0;
        let bp = s.piers(1);
        let fp = s.piers(0);
        let aged = s.h.built() < 1850 && s.now < 1900;
        if big && w >= 7.4 && stairs {
            // ---- a hall through the middle, rooms on both sides
            let (xl, xr) = (-0.96f32, 0.96f32);
            let st = self.room(Stair, (xl, xr), zb, 0);
            let front = self.room(if ground { Hall } else { self.home(Bath) }, (xl, xr), zf, 0);
            self.door(st, front, 0.80, 0.42, !ground);
            let z = (zc - 1.25).max(lo.y + 2.3);
            for (k, x) in [(lo.x, xl - T), (xr + T, hi.x)].into_iter().enumerate() {
                let (f, b) = if ground { ([Living, if s.now < 1880 { Living } else { Office }][k], [Kitchen, if s.now < 1960 { Kitchen } else { Living }][k]) } else { (Bed, if k == 0 { Bed } else { self.home(Bath) }) };
                let b = if ground && k == 1 && b == Kitchen { Store } else { b };
                let f = self.room(f, x, (z + T, hi.y), 0);
                let b = self.room(b, x, (lo.y, z), 0);
                self.door(st, b, 0.5, 0.42, true);
                if !(ground && self.door(front, f, 0.6, 0.42, true)) {
                    self.door(st, f, 0.9, 0.42, true);
                }
            }
            return;
        }
        // ---- the front room takes all of the width
        let shop = matches!(s.build, Build::Shop | Build::Mixed) && ground;
        let main = if shop { Shop } else if !ground { Bed } else if aged { One } else { Living };
        // the stairs on one side, to where a wall may stand
        let left = s.die(501) < 0.5;
        let want = if w < 4.4 { 1.62 } else { 1.80 };
        let cut = |from: f32, sign: f32| bp.iter().map(|p| p - T * 0.5 * sign).filter(|p| ((p - from) * sign - want).abs() < 0.55).min_by(|a, b| ((a - from) * sign - want).abs().total_cmp(&((b - from) * sign - want).abs())).unwrap_or(from + want * sign);
        let (sx, rx) = if left { let c = cut(lo.x, 1.0).max(lo.x + 1.6); ((lo.x, c), (c + T, hi.x)) } else { let c = cut(hi.x, -1.0).min(hi.x - 1.6); ((c, hi.x), (lo.x, c - T)) };
        if !stairs {
            let front = self.room(main, (lo.x, hi.x), zf, 0);
            let l = split(lo.x, hi.x, &bp, 3.4, 2.2);
            for (k, x) in l.into_iter().enumerate() {
                let b = self.room(if shop { Store } else if k == 0 { if aged { Bed } else { Kitchen } } else if k == 1 && !aged { self.home(Bath) } else { Bed }, x, zb, 0);
                self.door(front, b, 0.35, 0.42, true);
            }
            return;
        }
        let st = self.room(Stair, sx, zb, 0);
        let deep = hi.y - zc - T;
        if ground || deep < 3.7 || w < 5.0 {
            let front = self.room(main, (lo.x, hi.x), zf, 0);
            self.door(st, front, if left { 0.78 } else { 0.22 }, 0.42, true);
            let b = self.room(if shop { Store } else if ground { Kitchen } else if s.now >= 1908 { Bath } else { Bed }, rx, zb, 0);
            self.door(st, b, 0.35, 0.42, true);
            return;
        }
        // upstairs a passage along the front rooms, so that nobody walks through another's
        let way = self.room(Way, rx, (zc + T, zc + T + 0.95), 0);
        let beside = self.room(Bed, sx, zf, 0);
        self.door(st, beside, if left { 0.80 } else { 0.20 }, 0.42, true);
        for x in split(rx.0, rx.1, &fp, 3.0, 2.3) {
            let b = self.room(Bed, x, (zc + T + 0.95 + T, hi.y), 0);
            self.door(way, b, 0.5, 0.42, true);
        }
        let l = if rx.1 - rx.0 > 4.4 { split(rx.0, rx.1, &bp, if left { 1.9 } else { 2.6 }, 1.6) } else { vec![rx] };
        for (k, x) in l.into_iter().enumerate() {
            let b = self.room(if k == 0 { self.home(Bath) } else { Bed }, x, zb, 0);
            self.door(way, b, 0.6, 0.42, true);
        }
        // from the head of the stairs into the passage
        let (a, w2) = (self.p.rooms[st], self.p.rooms[way]);
        // (they meet only at a corner: the passage begins a step inside the stairs' room)
        let x = if left { a.hi.x - 0.80 } else { a.lo.x + 0.80 };
        let r = &mut self.p.rooms[way];
        if left { r.lo.x = x - 0.02 } else { r.hi.x = x + 0.02 }
        let b = &mut self.p.rooms[beside];
        if left { b.hi.x = x - 0.02 - T } else { b.lo.x = x + 0.02 + T }
        let _ = w2;
        self.p.doors.retain(|d| (d.a as usize, d.b as usize) != (st, beside));
        self.door(st, way, 0.5, 0.36, false);
        if !self.door(way, beside, 0.5, 0.42, true) {
            self.door(st, beside, 0.5, 0.40, true);
        }
    }

    // ---- a home on a storey: x from .. to, z from the side one comes in to the windows
    fn flat(&mut self, x: (f32, f32), z: (f32, f32), piers: &[f32], of: u8, way: usize) {
        let s = self.s;
        let deep = (z.1 - z.0).abs();
        let sign = (z.1 - z.0).signum();
        let at = |a: f32, b: f32| (z.0 + a * sign, z.0 + b * sign);
        let cols = split(x.0, x.1, piers, 2.9, 2.3);
        let k = cols.len();
        let old = s.now < 1908;
        let hotel = s.build == Build::Hotel;
        if deep >= 4.45 && x.1 - x.0 >= 2.9 {
            // a strip without windows for hall and bath, the rooms along the windows
            let di = 1.62;
            // (the hall has to touch every room)
            let bw = (cols[0].1 - cols[0].0 - 1.12).clamp(1.15, 2.0);
            let bath = self.room(self.home(Bath), (x.0, x.0 + bw), at(0.0, di), of);
            let hall = self.room(Hall, (x.0 + bw + T, x.1), at(0.0, di), of);
            self.door(way, hall, 0.5, 0.44, true);
            self.door(hall, bath, 0.4, 0.38, true);
            let out = at(di + T, deep);
            // who has room enough sits in the largest, cooks beside it and sleeps on the other side
            let l: Vec<((f32, f32), Use)> = match k {
                1 => vec![(cols[0], One)],
                2 => vec![(cols[0], if old { Kitchen } else { Living }), (cols[1], Bed)],
                3 => vec![(cols[0], Kitchen), (cols[1], Living), (cols[2], Bed)],
                _ => [((cols[0].0, cols[0].1), Kitchen), ((cols[1].0, cols[2].1), Living)].into_iter().chain(cols[3..].iter().map(|c| (*c, Bed))).collect(),
            };
            for (c, what) in l {
                let r = self.room(if hotel { Bed } else { what }, c, out, of);
                self.door(hall, r, 0.5, 0.42, true);
            }
            return;
        }
        if k == 1 {
            let r = self.room(if hotel { Bed } else { One }, x, z, of);
            self.door(way, r, 0.5, 0.42, true);
            return;
        }
        // too shallow for that: the hall and what lies behind it stand between the rooms
        let c = 1.min(k - 1);
        let hall = if deep >= 3.3 {
            let h = self.room(Hall, cols[c], at(0.0, 1.35), of);
            let b = self.room(if k > 2 || !old { self.home(Bath) } else { Kitchen }, cols[c], at(1.35 + T, deep), of);
            self.door(h, b, 0.5, 0.40, true);
            h
        } else {
            self.room(Kitchen, cols[c], z, of)
        };
        self.door(way, hall, 0.5, 0.44, true);
        let first = self.room(Living, cols[0], z, of);
        self.door(hall, first, 0.5, 0.42, true);
        let mut from = hall;
        for (i, x) in cols.iter().enumerate().skip(c + 1) {
            let r = self.room(if i == c + 1 && k > 3 { Kitchen } else { Bed }, *x, z, of);
            self.door(from, r, if from == hall { 0.5 } else if sign > 0.0 { 0.12 } else { 0.88 }, 0.42, true);
            from = r;
        }
    }
    // ---- rooms for work in a strip beside the passage
    fn rooms(&mut self, x: (f32, f32), z: (f32, f32), piers: &[f32], way: usize, of: u8) {
        let (what, want) = match self.s.build { Build::School => (Class, 8.0), Build::Hospital => (Ward, 6.0), Build::Tower => (Office, 11.0), _ => (Office, 5.6) };
        for (k, x) in split(x.0, x.1, piers, want, 2.4).into_iter().enumerate() {
            let small = x.1 - x.0 < 3.0 && what != Office;
            let r = self.room(if small { Store } else { what }, x, z, if of == ALL { k as u8 } else { of });
            self.door(way, r, 0.3, 0.46, true);
        }
    }

    // ---- many households or businesses: a stairwell and a lift at the back, a passage, homes to the front and to the back
    fn block(&mut self) {
        let s = self.s;
        let (lo, hi) = (self.p.lo, self.p.hi);
        let (a, b) = (s.small[0] + OUT, s.small[1] - OUT);
        let w = b.x - a.x;
        let deep = b.y - a.y;
        let (n, _, tread) = rise(s.high(), false);
        let need = (n.div_ceil(2) - 1) as f32 * tread + 2.24;
        let lift = has_lift(s.now, s.storeys(), w);
        let stair = if w < 8.6 { 2.15 } else { 2.5 };
        let core = stair + if lift { T + 1.72 } else { 0.0 };
        let strip = need.max(if deep > 17.0 { (deep - 1.5) * 0.44 } else { 0.0 });
        let zc = a.y + strip;
        let (bp, fp) = (s.piers(1), s.piers(0));
        let x0 = (a.x + b.x - core) * 0.5;
        // its left side stands where a wall may stand, its right one as well if that is near
        let x0 = bp.iter().map(|p| p + T * 0.5).filter(|p| (p - x0).abs() < 1.0).min_by(|p, q| (p - x0).abs().total_cmp(&(q - x0).abs())).unwrap_or(x0);
        let x1 = bp.iter().map(|p| p - T * 0.5).filter(|p| (0.0..1.3).contains(&(p - x0 - core))).min_by(f32::total_cmp).unwrap_or(x0 + core);
        let xs = if lift { x0 + stair } else { x1 };
        let st = self.room(Stair, (x0, xs), (zc - need, zc), ALL);
        let mut behind = zc - need - T;
        if lift {
            self.room(Lift, (xs + T, xs + T + 1.72), (zc - 1.72, zc), ALL);
            if behind - lo.y < 1.2 {
                behind = 0.0;
                self.room(Store, (xs + T, x1), (lo.y, zc - 1.72 - T), ALL);
            }
        }
        if behind != 0.0 && behind - lo.y >= 1.2 {
            self.room(Store, (x0, x1), (lo.y, behind), ALL);
        }
        let (pz, zb) = ((zc + T, zc + T + 1.35), (zc, lo.y));
        let zf = (pz.1 + T, hi.y);
        let (bl, br) = ((lo.x, x0 - T), (x1 + T, hi.x));
        let homes = matches!(s.build, Build::Flats | Build::Mixed | Build::Hotel | Build::Shop | Build::Terrace | Build::Villa);
        let units = s.units.max(1);
        let one = homes && units == 1 && s.j > 0 && s.build != Build::Hotel;
        let way = self.room(if s.j == 0 && !homes { Lobby } else { Way }, if one { (x0, x1) } else { (lo.x, hi.x) }, pz, ALL);
        self.door(way, st, 0.5, 0.80, false);
        if lift {
            self.door(way, 1, 0.5, 0.46, true);
        }
        // (whatever is behind the stairs is got at from beside them)
        if s.j == 0 {
            // ---- from the street: a passage through the middle, or a hall
            let mid = s.holes(0).get(s.holes(0).len() / 2).map_or((-1.3, 1.3), |h| ((h.0 - h.1 * 0.5 + T * 0.5).max(lo.x), (h.0 + h.1 * 0.5 - T * 0.5).min(hi.x)));
            let shops = matches!(s.build, Build::Mixed | Build::Shop);
            let hall = if homes { mid } else { let l: Vec<f32> = fp.iter().copied().filter(|p| p.abs() < w * 0.34).collect(); (l.first().map_or(mid.0, |p| p + T * 0.5).min(mid.0), l.last().map_or(mid.1, |p| p - T * 0.5).max(mid.1)) };
            let e = self.room(if homes { Hall } else { Lobby }, hall, zf, ALL);
            self.door(way, e, 0.5, 1.2, false);
            for (k, x) in [(lo.x, hall.0 - T), (hall.1 + T, hi.x)].into_iter().enumerate() {
                if x.1 - x.0 < 1.4 {
                    continue;
                }
                if shops {
                    let r = self.room(Shop, x, zf, k as u8);
                    self.door(e, r, 0.7, 0.48, true);
                } else if homes && s.build != Build::Hotel {
                    self.flat(x, zf, &fp, k as u8, way);
                } else {
                    self.rooms(x, zf, &fp, way, ALL);
                }
            }
            for (k, x) in [bl, br].into_iter().enumerate().filter(|x| x.1 .1 - x.1 .0 > 1.3) {
                if homes {
                    let r = self.room(Store, x, zb, if shops { k as u8 } else { ALL });
                    self.door(way, r, 0.5, 0.42, true);
                } else {
                    self.rooms(x, zb, &bp, way, ALL);
                }
            }
            return;
        }
        if !homes {
            self.rooms((lo.x, hi.x), zf, &fp, way, ALL);
            for x in [bl, br].into_iter().filter(|x| x.1 - x.0 > 1.3) {
                self.rooms(x, zb, &bp, way, ALL);
            }
            return;
        }
        if one {
            // ---- one home round the stairs: its own passage goes on at both ends of the common one
            let cols = split(lo.x, hi.x, &fp, 3.2, 2.4);
            let (mut l, mut r) = (0, cols.len() - 1);
            // the sitting room reaches past the stairs on both sides
            while l + 1 < cols.len() && cols[l].1 < x0 - 1.05 { l += 1 }
            while r > l && cols[r].0 > x1 + 1.05 { r -= 1 }
            let old = s.now < 1908;
            let living = self.room(Living, (cols[l].0, cols[r].1), zf, 0);
            let halls: Vec<usize> = [(lo.x, x0 - T), (x1 + T, hi.x)].into_iter().filter(|x| x.1 - x.0 >= 1.15).map(|x| self.room(Hall, x, pz, 0)).collect();
            if halls.is_empty() {
                self.door(way, living, 0.5, 0.44, true);
            }
            for (k, h) in halls.iter().enumerate() {
                let x = if self.p.rooms[*h].lo.x < x0 { bl } else { br };
                self.door(if k == 0 { way } else { living }, *h, 0.5, 0.42, true);
                if k == 0 {
                    self.door(*h, living, 0.8, 0.42, true);
                }
                let near = split(x.0, x.1, &bp, 2.8, 1.5);
                for (i, c) in near.iter().enumerate() {
                    let b = self.room(match (k + i) % 3 { 0 => Kitchen, 1 => self.home(Bath), _ => Bed }, *c, zb, 0);
                    self.door(*h, b, 0.5, 0.42, true);
                }
            }
            for (i, c) in cols.iter().enumerate().filter(|c| c.0 < l || c.0 > r) {
                let b = self.room(Bed, *c, zf, 0);
                let hall = halls.iter().copied().find(|h| self.p.rooms[*h].lo.x < c.1 - 1.1 && self.p.rooms[*h].hi.x > c.0 + 1.1);
                if !hall.is_some_and(|h| self.door(h, b, 0.5, 0.42, true)) {
                    self.door(if i < l { living } else { living }, b, 0.2, 0.42, true);
                }
            }
            let _ = old;
            return;
        }
        // ---- half of them have the front, the others the back, as their windows have it (facade.wgsl, slot_at)
        let front = units.div_ceil(2);
        let cut = |i: u32, n: u32, p: &[f32], l: (f32, f32)| { let t = lo.x + (hi.x - lo.x) * i as f32 / n as f32; if i == 0 { l.0 } else if i == n { l.1 } else { p.iter().copied().min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs())).unwrap_or(t) } };
        for i in 0..front {
            let x = (cut(i, front, &fp, (lo.x, hi.x)) + if i > 0 { T * 0.5 } else { 0.0 }, cut(i + 1, front, &fp, (lo.x, hi.x)) - if i + 1 < front { T * 0.5 } else { 0.0 });
            if x.1 - x.0 > 1.5 {
                self.flat(x, zf, &fp, i as u8, way);
            }
        }
        // (the stairs stand in the middle: the homes behind lie left and right of them, what is left over is for everybody's trunks)
        let rest = units - front;
        let sides: Vec<(f32, f32)> = [bl, br].into_iter().filter(|x| x.1 - x.0 > 1.4).collect();
        for (k, x) in sides.iter().enumerate() {
            let n = if rest < sides.len() as u32 { (rest > k as u32) as u32 } else if k == 0 { rest.div_ceil(2) } else { rest / 2 };
            let first = front + if k == 0 { 0 } else { rest.div_ceil(2) };
            let parts = split(x.0, x.1, &bp, ((x.1 - x.0) / n.max(1) as f32).max(2.6), 2.3);
            for (i, c) in parts.iter().enumerate() {
                if (i as u32) < n && c.1 - c.0 > 2.2 {
                    self.flat(*c, zb, &bp, (first + i as u32) as u8, way);
                } else {
                    let r = self.room(Store, *c, zb, ALL);
                    self.door(way, r, 0.5, 0.42, true);
                }
            }
        }
    }

    // ---- one large room: a workshop, a church, a market
    fn hall(&mut self) {
        let s = self.s;
        let (lo, hi) = (self.p.lo, self.p.hi);
        let what = match s.build { Build::Worship | Build::Leisure => Nave, Build::Market | Build::Mall => Shop, Build::Station => Lobby, _ => Work };
        if s.storeys() < 2 || hi.y - lo.y < 8.0 {
            self.room(what, (lo.x, hi.x), (lo.y, hi.y), 0);
            return;
        }
        let (n, _, tread) = rise(s.high(), false);
        let need = (n.div_ceil(2) - 1) as f32 * tread + 2.24;
        let zc = (s.small[0].y + OUT + need).min(hi.y - 3.0);
        let x0 = s.small[0].x + OUT;
        let st = self.room(Stair, (x0, x0 + 2.5), (zc - need, zc), ALL);
        let main = self.room(what, (lo.x, hi.x), (zc + T, hi.y), 0);
        let side = self.room(if what == Work { Store } else { what }, (x0 + 2.5 + T, hi.x), (lo.y, zc), 0);
        self.door(st, main, 0.5, 0.80, false);
        self.door(main, side, 0.5, 1.6, false);
    }
}
pub fn has_lift(now: u16, storeys: u32, w: f32) -> bool {
    now >= 1898 && storeys >= 5 && w >= 9.6
}
// is there anything to be seen in it: a car park has no rooms
pub fn has_rooms(b: Build) -> bool {
    b != Build::CarPark
}
pub fn plan(s: &Shape) -> Plan {
    let (lo, hi) = (s.of[0] + OUT, s.of[1] - OUT);
    let p = Plan { rooms: vec![], doors: vec![], windows: vec![], steps: Steps::None, up: s.j + 1 < s.storeys(), high: s.high(), lo, hi, first: s.j == 0 };
    let mut m = Maker { s, p };
    let (w, deep) = (s.small[1].x - s.small[0].x - 2.0 * OUT, s.small[1].y - s.small[0].y - 2.0 * OUT);
    let (n, _, tread) = rise(s.high(), false);
    let fits = w >= 7.2 && deep >= (n.div_ceil(2) - 1) as f32 * tread + 2.24 + 1.35 + 2.0 * T + 2.4;
    use Build::*;
    match s.build {
        Works | Storage | Market | Mall | Worship | Leisure | Station => m.hall(),
        Terrace | Villa => m.dwelling(s.build == Villa || s.h.half[0] > 4.3 && s.h.built() > 1810 || s.h.half[0] > 4.9),
        Shop if s.storeys() < 4 && s.h.half[0] < 8.0 => m.dwelling(false),
        _ if fits => m.block(),
        _ => m.dwelling(true),
    }
    let mut p = m.p;
    if s.storeys() > 1 && p.rooms.iter().any(|r| r.what == Stair) {
        p.steps = if matches!(s.build, Works | Storage | Market | Mall | Worship | Leisure | Station) || !matches!(s.build, Terrace | Villa) && !(s.build == Shop && s.storeys() < 4 && s.h.half[0] < 8.0) && fits { Steps::Round } else { Steps::Straight };
    }
    // ---- the windows, each in its room
    for f in 0..4usize {
        for (at, _, h) in s.holes(f).into_iter().filter(|h| h.2.what != What::None) {
            let c = match f { 0 => Vec2::new(at, hi.y - 0.1), 1 => Vec2::new(at, lo.y + 0.1), 2 => Vec2::new(hi.x - 0.1, at), _ => Vec2::new(lo.x + 0.1, at) };
            let Some(k) = p.rooms.iter().position(|r| r.has(c)) else { continue };
            let r = p.rooms[k];
            let (a, b) = if f < 2 { (r.lo.x, r.hi.x) } else { (r.lo.y, r.hi.y) };
            if s.j == 0 && f == 0 && (h.what == What::Door || h.what == What::Lobby && h.lo == 0.0) {
                // the way in
                p.doors.push(Door { a: k as u8, b: STREET, at: Vec2::new(at, hi.y + OUT * 0.5), over: false, half: h.half.min(1.1), high: h.hi.min(2.45), leaf: true });
                if h.half <= 1.1 && h.hi <= 2.5 {
                    continue;
                }
            }
            let (u0, u1) = ((at - h.half).max(a + 0.04), (at + h.half).min(b - 0.04));
            let top = h.hi.min(p.high - SLAB - 0.03);
            if u1 - u0 > 0.3 && top - h.lo > 0.2 {
                p.windows.push(Window { room: k as u8, face: f as u8, at: (u0 + u1) * 0.5, half: (u1 - u0) * 0.5, lo: h.lo.max(0.0), hi: top, what: h.what });
            }
        }
    }
    p
}

// ---- stairs, as steps and landings: boxes from the storey's floor up to the next one. What one stands on is their upper side
pub fn steps(p: &Plan) -> (Vec<Solid>, Vec<(Vec2, Vec2)>) {
    // (and the pieces of floor there are in the room of the stairs on this storey)
    let Some(r) = p.rooms.iter().find(|r| r.what == Stair) else { return Default::default() };
    let bx = |x: (f32, f32), z: (f32, f32), y: f32, t: f32| Solid { lo: Vec3::new(x.0.min(x.1), y - t, z.0.min(z.1)), hi: Vec3::new(x.0.max(x.1), y, z.0.max(z.1)), door: NO };
    let mut o = vec![];
    if p.steps == Steps::Round {
        let (n, h, tread) = rise(p.high, false);
        let first = n.div_ceil(2);
        let mid = (r.lo.x + r.hi.x) * 0.5;
        let z1 = r.hi.y - 1.18;
        let half = z1 - (first - 1) as f32 * tread;
        if p.up {
            for k in 1..first {
                o.push(bx((mid + 0.04, r.hi.x), (z1 - (k - 1) as f32 * tread, z1 - k as f32 * tread), k as f32 * h, 0.30));
            }
            o.push(bx((r.lo.x, r.hi.x), (half, r.lo.y), first as f32 * h, SLAB));
            for k in first + 1..n {
                let z = half + (k - first - 1) as f32 * tread;
                o.push(bx((r.lo.x, mid - 0.04), (z, z + tread), k as f32 * h, 0.30));
            }
        }
        let far = half + (n - first - 1) as f32 * tread;
        let floor = if p.first { vec![(r.lo, r.hi)] } else { vec![(Vec2::new(r.lo.x, z1), r.hi), (Vec2::new(r.lo.x, far.min(z1)), Vec2::new(mid - 0.04, z1))] };
        return (o, floor.into_iter().filter(|f| (f.1 - f.0).min_element() > 0.01).collect());
    }
    if p.steps == Steps::Straight {
        let (n, h, tread) = rise(p.high, true);
        let left = straight_left(p, r);
        let run = (n - 1) as f32 * tread;
        let tread = if run > r.size().y - 1.0 { (r.size().y - 1.0) / (n - 1) as f32 } else { tread };
        let w = 0.80;
        let x = if left { (r.lo.x, r.lo.x + w) } else { (r.hi.x - w, r.hi.x) };
        let z1 = r.hi.y - 0.52;
        if p.up {
            for k in 1..n {
                o.push(bx(x, (z1 - (k - 1) as f32 * tread, z1 - k as f32 * tread), k as f32 * h, if k < 5 { k as f32 * h } else { 0.45 }));
            }
        }
        let (top, low) = (z1 - (n - 1) as f32 * tread, z1 - 2.0 * tread);
        let rest = if left { (r.lo.x + w, r.hi.x) } else { (r.lo.x, r.hi.x - w) };
        let floor = if p.first { vec![(r.lo, r.hi)] } else { vec![(Vec2::new(rest.0, r.lo.y), Vec2::new(rest.1, r.hi.y)), (Vec2::new(x.0, r.lo.y), Vec2::new(x.1, top)), (Vec2::new(x.0, low), Vec2::new(x.1, r.hi.y))] };
        return (o, floor.into_iter().filter(|f| (f.1 - f.0).min_element() > 0.01).collect());
    }
    (o, vec![(r.lo, r.hi)])
}
// the flight goes along the side where no door is
pub fn straight_left(p: &Plan, r: &Room) -> bool {
    (r.lo.x - p.lo.x).abs() < 0.05 || (r.hi.x - p.hi.x).abs() >= 0.05
}

// ---- all walls, floors and stairs as boxes to bump into
pub fn solids(p: &Plan) -> Vec<Solid> {
    let (mut o, floors) = steps(p);
    let high = p.high - SLAB;
    let floor = |lo: Vec2, hi: Vec2| Solid { lo: Vec3::new(lo.x, -SLAB, lo.y), hi: Vec3::new(hi.x, 0.0, hi.y), door: NO };
    for (k, r) in p.rooms.iter().enumerate() {
        match r.what {
            Stair => o.extend(floors.iter().map(|f| floor(f.0, f.1))),
            // (its floor is the car)
            Lift => {}
            _ => o.push(floor(r.lo - T * 0.5, r.hi + T * 0.5)),
        }
        for f in 0..4u8 {
            let s = side(p, k, f);
            let thick = if s.outer { OUT } else { T * 0.5 };
            let mut put = |u0: f32, u1: f32, y0: f32, y1: f32, door: u8, thick: f32| {
                if u1 - u0 > 0.004 && y1 - y0 > 0.004 {
                    let (a, b) = if s.to > 0.0 { (s.at, s.at + thick) } else { (s.at - thick, s.at) };
                    let (lo, hi) = if f < 2 { (Vec3::new(u0, y0, a), Vec3::new(u1, y1, b)) } else { (Vec3::new(a, y0, u0), Vec3::new(b, y1, u1)) };
                    o.push(Solid { lo, hi, door });
                }
            };
            let mut u = s.from;
            for h in &s.holes {
                put(u, h.u0, 0.0, high, NO, thick);
                put(h.u0, h.u1, 0.0, h.y0, NO, thick);
                put(h.u0, h.u1, h.y1, high, NO, thick);
                // (a pane keeps people in as well as a wall does; a door leaf stops them while it is shut)
                if h.door == NO {
                    put(h.u0, h.u1, h.y0, h.y1, NO, 0.06);
                } else if p.doors[h.door as usize].leaf && p.doors[h.door as usize].a as usize == k {
                    put(h.u0, h.u1, h.y0, h.y1, h.door, 0.05);
                }
                u = h.u1;
            }
            put(u, s.till, 0.0, high, NO, thick);
        }
    }
    o
}
// one wall of a room as it is seen from inside: where it stands, from .. till along it, which way out is, and the openings in it one after the other
pub struct Side {
    pub at: f32,
    pub to: f32,
    pub from: f32,
    pub till: f32,
    pub outer: bool,
    pub holes: Vec<Gap>,
}
pub struct Gap {
    pub u0: f32,
    pub u1: f32,
    pub y0: f32,
    pub y1: f32,
    pub door: u8,
    pub window: u8,
}
pub fn side(p: &Plan, k: usize, f: u8) -> Side {
    let r = &p.rooms[k];
    let (at, to, from, till, edge) = match f { 0 => (r.hi.y, 1.0, r.lo.x, r.hi.x, p.hi.y), 1 => (r.lo.y, -1.0, r.lo.x, r.hi.x, p.lo.y), 2 => (r.hi.x, 1.0, r.lo.y, r.hi.y, p.hi.x), _ => (r.lo.x, -1.0, r.lo.y, r.hi.y, p.lo.x) };
    let outer = (at - edge).abs() < 0.02;
    let mut holes: Vec<Gap> = vec![];
    for (n, d) in p.doors.iter().enumerate().filter(|d| d.1.a as usize == k || d.1.b as usize == k && d.1.b != STREET) {
        let (across, u) = if d.over { (d.at.x, d.at.y) } else { (d.at.y, d.at.x) };
        if d.over == (f >= 2) && (across - at) * to > -0.03 && (across - at) * to < T.max(if d.b == STREET { OUT } else { 0.0 }) {
            holes.push(Gap { u0: u - d.half, u1: u + d.half, y0: 0.0, y1: d.high, door: n as u8, window: NO });
        }
    }
    for (n, w) in p.windows.iter().enumerate().filter(|w| w.1.room as usize == k && w.1.face == f) {
        let door = holes.iter().position(|h| h.u0 < w.at && h.u1 > w.at);
        match door {
            // a door in a wall of glass: panes on both sides of it, and over it
            Some(d) => {
                let (a, b, top) = (holes[d].u0, holes[d].u1, holes[d].y1);
                if a - (w.at - w.half) > 0.1 { holes.push(Gap { u0: w.at - w.half, u1: a, y0: w.lo, y1: w.hi, door: NO, window: n as u8 }) }
                if w.at + w.half - b > 0.1 { holes.push(Gap { u0: b, u1: w.at + w.half, y0: w.lo, y1: w.hi, door: NO, window: n as u8 }) }
                let _ = top;
            }
            None => holes.push(Gap { u0: w.at - w.half, u1: w.at + w.half, y0: w.lo, y1: w.hi, door: NO, window: n as u8 }),
        }
    }
    holes.sort_by(|a, b| a.u0.total_cmp(&b.u0));
    Side { at, to, from, till, outer, holes }
}

// what divides a building of the city, for whoever has the façade of it
pub fn shape(l: &worldsim::city::Lot, h: &House, main: &[crate::facades::Piece], units: u32, j: u32, now: u16) -> Shape {
    let walls = crate::facades::storeys(h, main);
    let small = walls.iter().fold([Vec2::MIN, Vec2::MAX], |a, w| [a[0].max(w.0[0]), a[1].min(w.0[1])]);
    let (of, blind) = walls[(j as usize).min(walls.len() - 1)];
    Shape { h: *h, build: l.build, j, of, small, blind, units, now }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::streets::Level;
    // everybody gets everywhere: from the front door into every room of the ground floor, from the stairs into every room above, with shoulders of 24 cm
    pub fn walked(p: &Plan, from: Vec2, step: f32) -> Vec<Vec2> {
        let l: Vec<Solid> = solids(p).into_iter().filter(|s| s.door == NO && s.hi.y > 0.40 && s.lo.y < 1.8).collect();
        let free = |q: Vec2| l.iter().all(|s| { let c = q.clamp(Vec2::new(s.lo.x, s.lo.z), Vec2::new(s.hi.x, s.hi.z)); c.distance(q) >= 0.24 });
        let key = |q: Vec2| ((q.x / step).round() as i32, (q.y / step).round() as i32);
        let mut seen = std::collections::HashSet::from([key(from)]);
        let mut todo = vec![key(from)];
        let mut o = vec![];
        while let Some(k) = todo.pop() {
            let q = Vec2::new(k.0 as f32, k.1 as f32) * step;
            o.push(q);
            for (i, j) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let n = (k.0 + i, k.1 + j);
                let q = Vec2::new(n.0 as f32, n.1 as f32) * step;
                if q.abs().max_element() < 60.0 && q.y < p.hi.y + 0.6 && !seen.contains(&n) && free(q) {
                    seen.insert(n);
                    todo.push(n);
                }
            }
        }
        o
    }
    #[test]
    fn every_room_can_be_reached() {
        let mut faults = std::collections::BTreeMap::<String, u32>::new();
        let mut count = std::collections::BTreeMap::<Use, u32>::new();
        let (mut storeys, mut rooms) = (0, 0);
        for year in [1800, 1890, 1960, 2026] {
            let c = if year == 2026 { worldsim::city::City::sample() } else { crate::plans::town_of(year) };
            let f = crate::facades::facades(&c, &Level::flat(), 0);
            for (n, l) in c.lots.iter().enumerate().filter(|l| has_rooms(l.1.build)).step_by(if year == 2026 { 1 } else { 3 }) {
                let h = f.houses[n];
                for j in 0..(l.storeys as u32).min(4) {
                    let units = c.units.iter().filter(|u| u.lot == n as u32 && u.storey as u32 == j).map(|u| u.of as u32).max().unwrap_or(0);
                    let s = shape(l, &h, &f.main[f.of[n][0].start as usize..f.of[n][0].end as usize], units, j, c.year);
                    let p = plan(&s);
                    storeys += 1;
                    rooms += p.rooms.len();
                    let mut fault = |what: String| *faults.entry(format!("{:?} {what}", l.build)).or_insert(0) += 1;
                    p.rooms.iter().for_each(|r| *count.entry(r.what).or_insert(0) += 1);
                    // no two rooms in one another, none so small that nobody can stand in it
                    for (i, a) in p.rooms.iter().enumerate() {
                        if a.size().min_element() < 0.85 {
                            fault(format!("a {:?} of {:.1} x {:.1}", a.what, a.size().x, a.size().y));
                        }
                        for b in &p.rooms[i + 1..] {
                            if a.hi.min(b.hi).cmpgt(a.lo.max(b.lo) + 0.01).all() {
                                fault(format!("{:?} in {:?}", a.what, b.what));
                            }
                        }
                    }
                    let from = match (j, p.doors.iter().find(|d| d.b == STREET), p.rooms.iter().find(|r| r.what == Stair)) {
                        (0, Some(d), _) => d.at - Vec2::Y * 0.6,
                        (0, None, _) => { fault("no front door".into()); continue }
                        (_, _, Some(r)) if p.steps == Steps::Round => Vec2::new((r.lo.x + r.hi.x) * 0.5, r.hi.y - 0.6),
                        (_, _, Some(r)) => Vec2::new(if straight_left(&p, r) { r.hi.x - 0.4 } else { r.lo.x + 0.4 }, r.lo.y + 0.5),
                        _ => { fault("no stairs".into()); continue }
                    };
                    let been = walked(&p, from, 0.08);
                    for r in p.rooms.iter().filter(|r| r.what != Lift && !(r.what == Store && r.of == ALL)) {
                        if !been.iter().any(|q| r.has(*q)) {
                            fault(format!("storey {} no way into {:?} ({})", j.min(1), r.what, if s.units == 1 { "one home" } else { "homes" }));
                        }
                    }
                }
            }
        }
        println!("{storeys} storeys, {rooms} rooms: {count:?}");
        faults.iter().for_each(|f| println!("  {} times: {}", f.1, f.0));
        assert!(faults.is_empty(), "{} kinds of faults", faults.len());
    }
}
