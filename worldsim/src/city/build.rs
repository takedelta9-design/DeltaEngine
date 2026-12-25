// What is put up, where, and what comes down for it. Every time builds in its own forms; each stands in the parts of the city it belongs to, on the
// first free ground along a street that is large enough for it. Where there is none, the next fields are laid out (quarter.rs); and where the
// ground has become dear, what is old and low goes for what is needed now.
use super::grown::*;
use super::lay::*;
use super::net::*;
use super::{Build, Zone};
use crate::beasts::Dice;
use crate::grid::{hash, unit as chance};
use crate::people::town::Plot;
use crate::people::{Land, FIRST};
use std::f32::consts::PI;

// the forms there are to build in
pub const COTTAGE: u8 = 0;
pub const TOWN: u8 = 1; // a narrow house, a shop below and flats above
pub const CORNER: u8 = 2; // a wide one of the same kind
pub const BLOCK: u8 = 3; // flats, wall to wall along the street
pub const ROW: u8 = 4;
pub const ROW_NEW: u8 = 5;
pub const VILLA: u8 = 6;
pub const VILLA_NEW: u8 = 7;
pub const SLAB: u8 = 8;
pub const HIGH: u8 = 9;
pub const MODERN: u8 = 10;
pub const MODERN_SHOPS: u8 = 11;
pub const SHOP: u8 = 12; // small, for one
pub const STORE: u8 = 13;
pub const MALL: u8 = 14;
pub const MARKET: u8 = 15;
pub const HOTEL: u8 = 16;
pub const WORKSHOP: u8 = 17;
pub const MILL: u8 = 18;
pub const WORKS: u8 = 19;
pub const UNITS: u8 = 20;
pub const STORAGE: u8 = 21;
pub const OFFICE: u8 = 22;
pub const OFFICES: u8 = 23;
pub const TOWER: u8 = 24;
pub const SCHOOL: u8 = 25;
pub const CAMPUS: u8 = 26;
pub const HOSPITAL: u8 = 27;
pub const CIVIC: u8 = 28;
pub const CHURCH: u8 = 29;
pub const STATION: u8 = 30;
pub const CAR_PARK: u8 = 31;
pub const LEISURE: u8 = 32;
pub const FORMS: usize = 33;

// how wide and deep, how far from the street and from what stands beside it, how many storeys and how high one is, how many square metres a home
// has and a place to work, whether there are shops on the ground floor, how many go up at once, how many rows of them there can be behind each other
#[derive(Clone, Copy)]
pub struct Size { pub build: Build, pub w: P, pub d: P, pub front: f32, pub side: f32, pub st: (f32, f32), pub high: f32, pub home: f32, pub work: f32, pub shops: bool, pub row: usize, pub deep: usize }
pub fn size(form: u8, ad: i32) -> Size {
    use Build::*;
    let s = |build, w, d, front, side, st, high| Size { build, w, d, front, side, st, high, home: 0.0, work: 0.0, shops: false, row: 1, deep: 1 };
    match form {
        COTTAGE => Size { home: 90.0, ..s(Terrace, (7.5, 10.5), (7.6, 9.0), 0.4, 1.0, (1.0, 2.0), 2.7) },
        TOWN => Size { home: 95.0, work: 95.0, shops: true, ..s(Mixed, (8.0, 11.5), (10.5, 13.0), 0.0, 0.0, (2.0, 4.0), 3.0) },
        CORNER => Size { home: 78.0, work: 95.0, shops: true, ..s(Mixed, (15.0, 21.0), (12.5, 14.0), 0.0, 0.0, (4.0, 5.0), 3.3) },
        BLOCK => Size { home: 74.0, ..s(Flats, (15.0, 22.0), (12.5, 14.0), 1.6, 0.0, (4.0, 5.0), 3.1) },
        ROW => Size { home: 85.0, row: 9, ..s(Terrace, (5.2, 6.4), (9.0, 10.5), 2.0, 0.0, (2.0, 3.0), 2.9) },
        ROW_NEW => Size { home: 100.0, row: 6, ..s(Terrace, (6.0, 7.2), (9.0, 10.2), 4.0, 0.0, (2.0, 2.4), 2.7) },
        VILLA => Size { home: 200.0, ..s(Villa, (11.0, 14.5), (10.5, 12.5), 6.5, 9.0, (2.0, 3.0), 3.2) },
        VILLA_NEW => Size { home: 140.0, ..s(Villa, (9.0, 12.5), (8.5, 10.5), 5.0, 6.5, (1.0, 2.0), 2.7) },
        SLAB => Size { home: 70.0, deep: 3, ..s(Flats, (40.0, 68.0), (11.2, 12.0), 8.0, 9.0, (4.0, 10.0), 2.8) },
        HIGH => Size { home: 72.0, deep: 3, ..s(Flats, (21.0, 25.0), (19.0, 22.0), 10.0, 16.0, (11.0, 17.0), 2.8) },
        MODERN => Size { home: 82.0, ..s(Flats, (20.0, 34.0), (13.0, 15.0), 2.6, 1.6, (4.0, 7.0), 2.9) },
        MODERN_SHOPS => Size { home: 80.0, work: 130.0, shops: true, ..s(Mixed, (22.0, 34.0), (14.0, 16.0), 0.4, 0.0, (5.0, 8.0), 3.1) },
        SHOP => Size { work: 80.0, ..s(Shop, (7.0, 10.0), (9.0, 11.0), 0.0, 0.0, (1.0, 2.0), 3.2) },
        STORE => Size { work: 260.0, ..s(Shop, (22.0, 40.0), (18.0, 27.0), if ad > 1960 { 6.0 } else { 0.0 }, if ad > 1960 { 6.0 } else { 0.0 }, if ad > 1960 { (1.0, 2.0) } else { (2.0, 4.0) }, 4.2) },
        MALL => Size { work: 170.0, ..s(Mall, (74.0, 104.0), (50.0, 66.0), 4.0, 6.0, (2.0, 3.0), 5.0) },
        MARKET => Size { work: 70.0, ..s(Market, (34.0, 44.0), (20.0, 26.0), 1.0, 1.0, (1.0, 1.0), 8.0) },
        HOTEL => Size { work: 900.0, ..s(Hotel, (20.0, 32.0), (14.0, 18.0), 0.5, 0.5, if ad < 1950 { (3.0, 5.0) } else { (5.0, 13.0) }, 3.2) },
        WORKSHOP => Size { work: 150.0, ..s(Works, (10.0, 16.0), (10.0, 13.0), 0.6, 1.0, (1.0, 1.0), 4.4) },
        MILL => Size { work: 800.0, deep: 2, ..s(Works, (26.0, 60.0), (14.0, 19.0), 2.0, 5.0, (3.0, 5.0), 4.2) },
        WORKS => Size { work: 5000.0, deep: 2, ..s(Works, (22.0, 100.0), (18.0, 60.0), 5.0, 6.0, (1.0, 1.0), 8.0) },
        UNITS => Size { work: 260.0, deep: 2, ..s(Works, (45.0, 72.0), (17.0, 23.0), 6.0, 7.0, (1.0, 1.0), 6.0) },
        STORAGE => if ad < 1945 { Size { work: 400.0, ..s(Storage, (18.0, 30.0), (14.0, 18.0), 1.0, 2.0, (3.0, 5.0), 3.6) } } else { Size { work: 4000.0, deep: 2, ..s(Storage, (26.0, 90.0), (20.0, 50.0), 5.0, 6.0, (1.0, 1.0), 9.0) } },
        OFFICE => Size { work: 210.0, ..s(Office, (18.0, 30.0), (14.0, 18.0), 0.0, 0.0, (4.0, 6.0), 3.7) },
        OFFICES => Size { work: 330.0, ..s(Office, (30.0, 52.0), (15.0, 20.0), 1.5, 2.5, (6.0, 13.0), 3.5) },
        TOWER => Size { work: 300.0, ..s(Tower, (26.0, 36.0), (26.0, 34.0), 4.0, 6.0, (15.0, 36.0), 3.6) },
        // (in small towns they were houses like others)
        SCHOOL if ad < 1838 => Size { work: 120.0, ..s(School, (13.0, 20.0), (9.5, 12.5), 0.6, 0.8, (2.0, 2.0), 3.3) },
        HOSPITAL if ad < 1858 => Size { work: 260.0, ..s(Hospital, (16.0, 26.0), (10.0, 13.0), 0.6, 0.8, (2.0, 3.0), 3.4) },
        SCHOOL => Size { work: 700.0, ..s(School, (42.0, 66.0), (14.0, 20.0), 8.0, 8.0, (2.0, 4.0), 4.0) },
        CAMPUS => Size { work: 900.0, deep: 3, ..s(School, (38.0, 68.0), (16.0, 24.0), 9.0, 11.0, (3.0, 6.0), 4.0) },
        HOSPITAL => Size { work: 2200.0, deep: 2, ..s(Hospital, (55.0, 88.0), (22.0, 38.0), 9.0, 9.0, if ad < 1950 { (2.0, 4.0) } else { (4.0, 8.0) }, 3.7) },
        CIVIC => Size { work: 500.0, ..s(Civic, (20.0, 34.0), (14.0, 21.0), 2.0, 3.0, (2.0, 4.0), 4.2) },
        CHURCH => s(Worship, (13.0, 18.0), (26.0, 38.0), 3.0, 6.0, (1.0, 1.0), 12.0),
        STATION => s(Station, (52.0, 84.0), (14.0, 19.0), 6.0, 4.0, (2.0, 2.0), 5.0),
        CAR_PARK => s(CarPark, (38.0, 54.0), (30.0, 34.0), 1.5, 3.0, (4.0, 6.0), 2.9),
        _ => s(Leisure, (28.0, 46.0), (22.0, 34.0), 3.0, 5.0, (1.0, 2.0), 8.0),
    }
}
// does it belong there, and how much, 0: not at all
fn belongs(form: u8, z: Zone) -> f32 {
    use Zone::*;
    match form {
        COTTAGE => match z { OldTown => 1.0, Harbour => 0.2, Terraces => 0.1, _ => 0.0 },
        TOWN => match z { OldTown => 1.0, Shops | Core => 0.8, Harbour | Flats => 0.4, _ => 0.0 },
        CORNER | BLOCK => match z { Shops | Core => 1.0, Flats => 1.0, OldTown => 0.5, Terraces => 0.25, Offices => 0.5, _ => 0.0 },
        ROW | ROW_NEW => match z { Terraces => 1.0, Flats => 0.12, _ => 0.0 },
        VILLA | VILLA_NEW => (z == Villas) as u32 as f32,
        SLAB | HIGH => match z { Flats => 1.0, _ => 0.0 },
        MODERN => match z { Flats => 1.0, Shops | Core | Offices => 0.5, Harbour => 0.7, Terraces => 0.3, _ => 0.0 },
        MODERN_SHOPS => match z { Flats | Shops | Core | Offices => 1.0, OldTown => 0.3, Harbour => 0.5, _ => 0.0 },
        SHOP => match z { OldTown | Shops | Core => 1.0, Flats | Terraces | Harbour => 0.5, _ => 0.2 },
        STORE => match z { Shops | Core => 1.0, Offices => 0.8, Flats | Terraces => 0.7, Works | Harbour => 0.5, OldTown => 0.3, _ => 0.1 },
        MALL => match z { Works => 1.0, Shops | Core | Flats => 0.8, Harbour => 0.7, _ => 0.0 },
        MARKET | HOTEL => match z { Core | Shops => 1.0, OldTown => 0.8, Offices | Flats => 0.6, Harbour => 0.5, _ => 0.0 },
        WORKSHOP => match z { Works | Harbour => 1.0, OldTown => 0.6, Terraces => 0.35, Flats | Shops => 0.2, _ => 0.0 },
        MILL | WORKS | UNITS | STORAGE => match z { Works | Harbour => 1.0, _ => 0.0 },
        OFFICE => match z { Core | Shops | Offices => 1.0, OldTown => 0.45, Flats => 0.4, _ => 0.0 },
        OFFICES | TOWER => match z { Core | Offices => 1.0, Shops => 0.9, Flats => 0.45, Harbour => 0.3, _ => 0.0 },
        SCHOOL => match z { Flats | Terraces | Villas => 1.0, Shops => 0.6, OldTown => 0.3, Campus => 0.3, _ => 0.1 },
        CAMPUS => (z == Campus) as u32 as f32,
        HOSPITAL => match z { Campus => 1.0, Flats | Villas => 0.8, Terraces => 0.7, _ => 0.2 },
        CIVIC | CHURCH => match z { OldTown | Shops | Core => 1.0, Flats | Terraces | Villas => 0.7, Offices => 0.7, _ => 0.1 },
        STATION | CAR_PARK => match z { Works | Harbour => 0.5, Villas | Campus => 0.1, _ => 1.0 },
        _ => match z { Shops | Core | Offices | Flats => 1.0, Terraces | Works | Harbour => 0.6, OldTown => 0.2, _ => 0.1 },
    }
}
// for what kind of quarter the fields are laid out if there is no room for it
fn wants(form: u8, ad: i32) -> Zone {
    match form {
        COTTAGE | TOWN if ad < 1800 => Zone::OldTown,
        TOWN | CORNER | SHOP | OFFICE | HOTEL | MARKET | CIVIC | CHURCH | SCHOOL | HOSPITAL => if ad < 1800 { Zone::OldTown } else if ad < 1920 { Zone::Shops } else { Zone::Flats },
        ROW | ROW_NEW | COTTAGE => Zone::Terraces,
        VILLA | VILLA_NEW => Zone::Villas,
        WORKSHOP => if ad < 1820 { Zone::OldTown } else { Zone::Works },
        MILL | WORKS | UNITS | STORAGE => Zone::Works,
        CAMPUS => Zone::Campus,
        _ => Zone::Flats,
    }
}
// it has to stand where people pass
fn seen(form: u8) -> bool {
    matches!(form, CORNER | MODERN_SHOPS | SHOP | STORE | MARKET | HOTEL | OFFICE | OFFICES | TOWER | CIVIC | MALL)
}

#[derive(Clone, Copy, Debug)]
pub struct Rect { pub at: P, pub u: P, pub half: P }
impl Rect {
    fn mine(&self, p: P) -> P {
        let d = sub(p, self.at);
        (dot(d, self.u), turn(self.u, d))
    }
    pub fn point(&self, a: f32, b: f32) -> P {
        let v = (-self.u.1, self.u.0);
        plus(plus(self.at, self.u, a * self.half.0), v, b * self.half.1)
    }
    // do they come closer than that
    pub fn meets(&self, o: &Rect, gap: f32) -> bool {
        let d = sub(o.at, self.at);
        if long(d) > long(self.half) + long(o.half) + gap.max(0.0) {
            return false;
        }
        let wide = |h: &Rect, n: P| h.half.0 * dot(h.u, n).abs() + h.half.1 * turn(h.u, n).abs();
        [self.u, (-self.u.1, self.u.0), o.u, (-o.u.1, o.u.0)].into_iter().all(|n| dot(d, n).abs() < wide(self, n) + wide(o, n) + gap)
    }
    // from its walls to a line
    pub fn off(&self, p: P, q: P) -> f32 {
        let (a, b) = (self.mine(p), self.mine(q));
        let (hx, hy) = self.half;
        let (d, mut t0, mut t1) = (sub(b, a), 0.0f32, 1.0f32);
        for (a, d, h) in [(a.0, d.0, hx), (a.1, d.1, hy)] {
            if d.abs() < 1e-5 {
                if a.abs() > h {
                    t0 = 2.0;
                }
            } else {
                let (u, v) = ((-h - a) / d, (h - a) / d);
                (t0, t1) = (t0.max(u.min(v)), t1.min(u.max(v)));
            }
        }
        if t0 <= t1 {
            return 0.0;
        }
        let end = |p: P| (p.0.abs() - hx).max(0.0).hypot((p.1.abs() - hy).max(0.0));
        [(hx, hy), (-hx, hy), (hx, -hy), (-hx, -hy)].into_iter().map(|c| beside(c, a, b)).fold(end(a).min(end(b)), f32::min)
    }
}
impl House {
    pub fn ground(&self) -> Rect {
        Rect { at: self.at, u: (self.way.cos(), self.way.sin()), half: self.yard }
    }
}
// where something can stand: the middle of its front, the way along the street, how far back, and which street
#[derive(Clone, Copy)]
pub struct Site { pub piece: usize, pub at: P, pub u: P, pub road: u32, pub way: Way }
// one side of a block: its places in order, how far each is along it, and what runs there
struct Side { l: Vec<P>, s: Vec<f32>, way: Way, road: u32 }

impl Town {
    fn sides(&self, f: usize) -> Vec<Side> {
        let r = &self.net.rings[f];
        let n = r.len();
        let p = |i: usize| self.net.at[r[i % n] as usize];
        let e = |i: usize| self.net.edge(r[i % n], r[(i + 1) % n]);
        // a new side where the street changes or bends
        let bends = |i: usize| { let (a, b) = (e(i + n - 1), e(i)); a.way != b.way || a.road != b.road || dot(unit(sub(p(i), p(i + n - 1))), unit(sub(p(i + 1), p(i)))) < 0.94 };
        let first = (0..n).find(|i| bends(*i)).unwrap_or(0);
        let mut o: Vec<Side> = vec![];
        for k in 0..n {
            let i = first + k;
            if k == 0 || bends(i) {
                o.push(Side { l: vec![p(i)], s: vec![0.0], way: e(i).way, road: e(i).road });
            }
            let x = o.last_mut().unwrap();
            let d = off(*x.l.last().unwrap(), p(i + 1));
            x.s.push(x.s.last().unwrap() + d);
            x.l.push(p(i + 1));
        }
        o
    }
    // the lines round a block, and those that end at its corners: from where to where, and how far a building stays from each
    pub fn walls(&self, f: usize) -> Vec<(P, P, f32)> {
        let r = &self.net.rings[f];
        let n = r.len();
        let at = |i: u32| self.net.at[i as usize];
        let mut o = vec![];
        for i in 0..n {
            let (a, b, last) = (r[i], r[(i + 1) % n], r[(i + n - 1) % n]);
            o.push((at(a), at(b), room_beside(self.net.edge(a, b).way)));
            o.extend(self.net.next_to(a).iter().filter(|j| **j != b && **j != last).map(|j| (at(a), at(*j), room_beside(self.net.edge(a, *j).way))));
        }
        // the lines that go through everything, wherever they are
        let l = self.net.line(f);
        let m = middle(&l);
        let far = l.iter().map(|p| off(*p, m)).fold(0.0, f32::max) + 40.0;
        for (long_, way) in [(&self.fast, Way::Motorway), (&self.rail, Way::Rail)] {
            o.extend(long_.windows(2).filter(|w| beside(m, w[0], w[1]) < far).map(|w| (w[0], w[1], room_beside(way) - 1.0)));
        }
        o
    }
    // Is there room for something as wide and as deep in this block, along a street? `gone`: what would be pulled down for it
    fn fit(&self, land: &Land, f: usize, w: f32, z: &Size, d: f32, main: bool, gone: &[u32]) -> Option<Site> {
        let ring = self.net.line(f);
        let walls = self.walls(f);
        let there: Vec<Rect> = self.pieces[f].houses.iter().filter(|h| !gone.contains(h)).map(|h| self.houses[*h as usize].ground()).collect();
        let mut sides = self.sides(f);
        // (the station stands at the tracks)
        sides.retain(|s| if z.build == Build::Station { s.way == Way::Rail } else { matches!(s.way, Way::Avenue | Way::Street | Way::Lane) });
        // the best street first, and there from the end that is nearer to the middle
        let rank = |s: &Side| (match s.way { Way::Avenue => 0.0, Way::Street => 1.0, _ => 1.6 }) * if main { 3.0 } else { 0.6 } + long(plus(s.l[0], sub(s.l[s.l.len() - 1], s.l[0]), 0.5)) / 400.0;
        sides.sort_by(|a, b| rank(a).total_cmp(&rank(b)));
        let half = (w * 0.5 + z.side * 0.5, d * 0.5 + z.front);
        let better = sides.iter().any(|s| s.way != Way::Lane);
        for s in &sides {
            if main && better && s.way == Way::Lane && self.quarters[self.pieces[f].quarter as usize].far > OLD * 1.3 {
                continue;
            }
            let all = *s.s.last().unwrap();
            let need = half.0 * 2.0;
            if all < need * 0.7 {
                continue;
            }
            let at = |x: f32| { let k = s.s.partition_point(|y| *y <= x).clamp(1, s.l.len() - 1); plus(s.l[k - 1], unit(sub(s.l[k], s.l[k - 1])), x - s.s[k - 1]) };
            let out = room_beside(s.way);
            let back = long(s.l[0]) > long(s.l[s.l.len() - 1]);
            let ok = |x: f32, k: usize| -> Option<Rect> {
                let (a, b) = (at(x), at(x + need));
                let u = unit(sub(b, a));
                let v = (-u.1, u.0);
                let m = plus(a, sub(b, a), 0.5);
                for push in [0.0, 0.5, 1.3, 2.6] {
                    let q = Rect { at: plus(m, v, out + push + half.1 + k as f32 * half.1 * 2.0), u, half };
                    if there.iter().any(|h| q.meets(h, -0.015)) {
                        return None;
                    }
                    if walls.iter().all(|w| q.off(w.0, w.1) > w.2 - 0.02) && inside(&ring, q.at) {
                        let dry = [(0.0, 0.0), (0.9, 0.9), (-0.9, 0.9), (0.9, -0.9), (-0.9, -0.9)].iter().all(|p| self.ground.kind(q.point(p.0, p.1)) == GOOD);
                        let own = Rect { half: (w * 0.5, d * 0.5), ..q };
                        let p = Plot { at: plus(self.at, own.at, 1.0), way: u.1.atan2(u.0), half: own.half };
                        return (dry && land.bears(&p)).then_some(q);
                    }
                }
                None
            };
            for k in 0..z.deep {
                let step = if need > 30.0 { 3.0 } else { 1.5 };
                let many = ((all - need).max(0.0) / step) as usize + 1;
                let mut last = false;
                for i in 0..many {
                    let x = i as f32 * step;
                    let x = if back { (all - need - x).max(0.0) } else { x };
                    let Some(mut q) = ok(x, k) else { last = true; continue };
                    // close to its neighbour
                    if last && i > 0 {
                        let (mut good, mut bad) = (x, if back { x + step } else { x - step });
                        for _ in 0..8 {
                            let m = (good + bad) * 0.5;
                            match ok(m, k) { Some(r) => { q = r; good = m } None => bad = m }
                        }
                    }
                    let road = if s.road != NONE { s.road } else { self.road_near(f, q.at) };
                    return Some(Site { piece: f, at: q.at, u: q.u, road, way: s.way });
                }
            }
        }
        None
    }
    fn road_near(&self, f: usize, p: P) -> u32 {
        let r = &self.net.rings[f];
        let e = |i: usize| (r[i], r[(i + 1) % r.len()]);
        let l = |i: usize| beside(p, self.net.at[e(i).0 as usize], self.net.at[e(i).1 as usize]);
        (0..r.len()).filter(|i| self.net.edge(e(*i).0, e(*i).1).road != NONE).min_by(|a, b| l(*a).total_cmp(&l(*b))).map_or(0, |i| self.net.edge(e(i).0, e(i).1).road)
    }
    pub fn middling(&self, far: f32) -> f32 {
        (-far / 700.0).exp()
    }
    // the storeys it gets: more where the ground is dear
    fn storeys(z: &Size, c: f32, d: &mut Dice) -> u8 {
        (z.st.0 + (z.st.1 - z.st.0) * (c * 0.9 + d.f() * 0.5).min(1.0)).round().max(1.0) as u8
    }
    // Something of this form is put up: which houses, if there was room. `wide`: so many square metres are wanted
    pub fn put_up(&mut self, land: &Land, form: u8, day: i32, year: i32, wide: f32, why: Why) -> Vec<u32> {
        for turn_ in 0..3 {
            let o = self.put_where(land, form, day, year, wide, why);
            if !o.is_empty() {
                return o;
            }
            let zone = wants(form, year + FIRST - 1);
            let Some(q) = self.next_quarter(zone, year).filter(|_| turn_ < 2) else { break };
            self.open_quarter(q, zone, year);
        }
        vec![]
    }
    pub fn put_where(&mut self, land: &Land, form: u8, day: i32, year: i32, wide: f32, why: Why) -> Vec<u32> {
        let ad = year + FIRST - 1;
        let z = size(form, ad);
        let mut d = self.dice_of(0xb00 + form as u64, day ^ (self.houses.len() as i32) << 4);
        let bit = 1u64 << form;
        // one block after the other, not here and there
        let begun: Vec<bool> = self.pieces.iter().map(|p| !p.houses.is_empty()).collect();
        let by = |f: usize| { let r = &self.net.rings[f]; begun[f] || (0..r.len()).any(|i| self.net.over(r[i], r[(i + 1) % r.len()]).is_some_and(|g| begun[g as usize])) };
        // some of those who have fields build where the fields are
        let out = matches!(form, COTTAGE | TOWN) && ad < 1880 && d.f() < 0.22;
        let mut l: Vec<(f32, usize)> = (0..self.pieces.len()).filter(|f| { let p = &self.pieces[*f]; p.is == Use::Block && p.quarter != NONE && p.full & bit == 0 && self.quarters[p.quarter as usize].opened > 0 }).filter_map(|f| {
            let q = &self.quarters[self.pieces[f].quarter as usize];
            let b = belongs(form, q.zone);
            (b > 0.0).then(|| {
                let ring = &self.net.rings[f];
                let far = long(self.net.at[ring[0] as usize]);
                // beside others of its kind, and where building has begun
                let like = self.pieces[f].houses.iter().take(12).filter(|h| self.houses[**h as usize].form == form).count() as f32;
                let pull = match form { WORKS | UNITS | MILL | STORAGE | VILLA | VILLA_NEW => 0.1, TOWER => 2.4, OFFICES | OFFICE | STORE | HOTEL => 1.6, SLAB | HIGH | ROW_NEW => 0.45, _ => 1.0 };
                (b * 1.6 - far / 500.0 * pull + (like * 0.12).min(0.6) + if by(f) { 0.0 } else { -0.35 } + if out && q.by & 32 != 0 { 4.0 } else { 0.0 } + chance(hash(f as u32 ^ (form as u32) << 20 ^ self.seed)) * 0.5, f)
            })
        }).collect();
        l.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for (_, f) in l {
            let o = self.put_in(land, f, form, &z, day, wide, why, &mut d, &[]);
            if !o.is_empty() {
                return o;
            }
            self.pieces[f].full |= bit;
        }
        vec![]
    }
    #[allow(clippy::too_many_arguments)]
    pub fn put_in(&mut self, land: &Land, f: usize, form: u8, z: &Size, day: i32, wide: f32, why: Why, d: &mut Dice, gone: &[u32]) -> Vec<u32> {
        let q = &self.quarters[self.pieces[f].quarter as usize];
        let c = self.middling(q.far);
        let st = Self::storeys(z, c, d);
        let pick = |r: P, t: f32| r.0 + (r.1 - r.0) * t;
        // as large as it has to be
        let (mut w, mut dd) = (pick(z.w, d.f()), pick(z.d, d.f()));
        if wide > 0.0 && z.row == 1 {
            let ground = wide / st as f32 / 0.82;
            let k = ground / (w * dd);
            if k > 1.0 {
                w = (w * k).min(z.w.1);
                dd = (dd * (ground / (w * dd)).max(1.0)).min(z.d.1);
            } else {
                w = (w * k).max(z.w.0);
                dd = (dd * (ground / (w * dd)).min(1.0)).max(z.d.0);
            }
        }
        // slabs stand with their gable to the street in every second block
        let across = form == SLAB && hash(f as u32 ^ self.seed) % 5 < 2;
        if across {
            (w, dd) = (dd, w);
        }
        let main = seen(form);
        let tries: Vec<usize> = if z.row > 1 { let n = 3 + d.below(z.row - 2); vec![n, n.div_ceil(2), 2, 1] } else { vec![1] };
        for n in tries {
            for (kw, kd) in [(1.0, 1.0), (0.84, 0.92)] {
                let (w1, d1) = ((w * kw).max(if across { 11.0 } else { z.w.0 }), (dd * kd).max(if across { 30.0 } else { z.d.0 }));
                let Some(s) = self.fit(land, f, w1 * n as f32 + if n > 1 { 2.4 } else { 0.0 }, z, d1, main, gone) else { continue };
                let own = |i: usize| plus(s.at, s.u, (i as f32 - (n as f32 - 1.0) * 0.5) * w1);
                if n > 1 && !(0..n).all(|i| land.bears(&Plot { at: plus(self.at, own(i), 1.0), way: s.u.1.atan2(s.u.0), half: (w1 * 0.5, d1 * 0.5) })) {
                    continue;
                }
                return (0..n).map(|i| {
                    let side = if n > 1 { 0.0 } else { z.side * 0.5 };
                    self.stand(&Site { at: own(i), ..s }, form, z, (w1, d1), side, st, day, why)
                }).collect();
            }
        }
        vec![]
    }
    #[allow(clippy::too_many_arguments)]
    pub fn stand(&mut self, s: &Site, form: u8, z: &Size, (w, d): P, side: f32, storeys: u8, day: i32, why: Why) -> u32 {
        let half = (w * 0.5, d * 0.5);
        // (the numbers count from where the street begins, and the first house on it says where that is)
        self.build_round(s.piece, day.div_euclid(365) + 1);
        let number = self.number(s.road, s.at, s.u);
        let key = hash(self.houses.len() as u32 ^ self.seed.rotate_left(9));
        let id = self.houses.len() as u32;
        // it looks to the street: that lies at the other side than the block
        let way = wrapped(s.u.1.atan2(s.u.0) + if form == STATION { 0.0 } else { PI });
        // what stood there last
        let g = Rect { at: s.at, u: s.u, half };
        let after = self.pieces[s.piece].gone.iter().rev().copied().find(|h| self.houses[*h as usize].ground().meets(&g, 0.0)).unwrap_or(NONE);
        self.houses.push(House { build: z.build, piece: s.piece as u32, road: s.road, number, at: s.at, way, half, yard: (half.0 + side, half.1 + z.front), storeys, high: z.high, from: day, to: STANDS, key, form, rooms: vec![], after, why });
        self.pieces[s.piece].houses.push(id);
        self.divide_up(id, z);
        id
    }
    fn number(&mut self, road: u32, at: P, u: P) -> u16 {
        let r = &mut self.roads[road as usize];
        // (`u` runs round the block, so the other way on the other side of the street)
        let over = dot(u, sub(at, r.from)) > 0.0;
        let mut n = 1 + 2 * (off(r.from, at) / 7.0) as u16 + over as u16;
        while !r.taken.insert(n) {
            n += 2;
        }
        n
    }
    // homes and places to work, storey by storey
    fn divide_up(&mut self, h: u32, z: &Size) {
        let x = &self.houses[h as usize];
        let floor = x.half.0 * x.half.1 * 4.0 * 0.82;
        let st = x.storeys;
        let mut l: Vec<Room> = vec![];
        let day = x.from;
        let mut add = |storey: u8, home: bool, each: f32, whole: bool| {
            let of = if whole { 1 } else { (floor / each).round().clamp(1.0, 40.0) as u8 };
            let space = floor / of as f32 * if whole { st as f32 } else { 1.0 };
            (0..of).for_each(|slot| l.push(Room { house: h, storey, slot, of, home, space, who: NONE, since: day, free: day - 400, was: NONE }));
        };
        if matches!(z.build, Build::Terrace | Build::Villa) {
            add(0, true, 1.0, true);
        } else if z.home > 0.0 {
            for s in 0..st {
                if s == 0 && z.shops { add(s, false, z.work, false) } else { add(s, true, z.home, false) }
            }
        } else if z.work > 0.0 {
            (0..st).for_each(|s| add(s, false, z.work, false));
        }
        let first = self.rooms.len() as u32;
        self.houses[h as usize].rooms = (first..first + l.len() as u32).collect();
        self.rooms.extend(l);
    }
    // it is gone: the ground is free for something else
    pub fn pulled_down(&mut self, h: u32, day: i32) {
        let x = &mut self.houses[h as usize];
        x.to = day;
        let (p, rooms, road, number) = (x.piece as usize, x.rooms.clone(), x.road, x.number);
        self.pieces[p].houses.retain(|q| *q != h);
        self.pieces[p].gone.push(h);
        self.pieces[p].full = 0;
        self.roads[road as usize].taken.remove(&number);
        for r in rooms {
            self.leaves_room(r, day);
        }
    }
    pub fn leaves_room(&mut self, r: u32, day: i32) {
        let r = &mut self.rooms[r as usize];
        if r.who != NONE {
            (r.was, r.who, r.free) = (r.who, NONE, day);
        }
    }

    // ---- What is wanted
    // In what form people would live who need a home now: what their time builds, a little of everything, and larger for those who can
    pub fn dwelling(&mut self, year: i32, pop: usize, rich: f32, many: usize, d: &mut Dice) -> Vec<u8> {
        let ad = year + FIRST - 1;
        let l: &[(u8, f32)] = match ad {
            ..=1789 => if pop > 600 { &[(COTTAGE, 0.62), (TOWN, 0.38)] } else { &[(COTTAGE, 1.0)] },
            1790..=1844 => &[(TOWN, 0.50), (ROW, 0.30), (COTTAGE, 0.12), (VILLA, 0.08)],
            1845..=1874 => &[(CORNER, 0.30), (BLOCK, 0.12), (ROW, 0.46), (VILLA, 0.12)],
            1875..=1918 => &[(CORNER, 0.25), (BLOCK, 0.29), (ROW, 0.35), (VILLA, 0.11)],
            1919..=1945 => &[(BLOCK, 0.42), (ROW_NEW, 0.36), (VILLA_NEW, 0.22)],
            1946..=1959 => &[(SLAB, 0.58), (ROW_NEW, 0.23), (VILLA_NEW, 0.19)],
            1960..=1978 => &[(SLAB, 0.46), (HIGH, 0.17), (ROW_NEW, 0.18), (VILLA_NEW, 0.19)],
            1979..=2001 => &[(MODERN, 0.49), (MODERN_SHOPS, 0.12), (ROW_NEW, 0.21), (VILLA_NEW, 0.18)],
            _ => &[(MODERN, 0.63), (MODERN_SHOPS, 0.17), (ROW_NEW, 0.12), (VILLA_NEW, 0.08)],
        };
        self.made.resize(FORMS, 0.0);
        let all: f32 = self.made.iter().sum::<f32>() + 30.0;
        let taste = |f: u8| match f { VILLA | VILLA_NEW => if rich > 4.0 { 0.12 } else if rich < 0.8 || many < 3 { -0.06 } else { 0.0 }, ROW | ROW_NEW => if many > 3 { 0.03 } else { -0.01 }, _ => if many < 3 { 0.03 } else { 0.0 } };
        let mut o: Vec<(f32, u8)> = l.iter().map(|(f, s)| (s - self.made[*f as usize] / all + taste(*f) + d.f() * 0.05, *f)).collect();
        o.sort_by(|a, b| b.0.total_cmp(&a.0));
        o.into_iter().map(|x| x.1).collect()
    }
    // A shop under flats that nobody has wanted for years is made into a flat: in the quiet streets first, for on the main roads one may still come
    fn shop_to_flat(&mut self, day: i32) -> Option<u32> {
        let old = day - 6 * 365;
        let quiet = |h: &House| (self.roads[h.road as usize].way != Way::Avenue as u8, long(h.at));
        let empty = |r: &u32| { let r = &self.rooms[*r as usize]; !r.home && r.who == NONE && r.free < old };
        let l = self.standing().filter(|h| matches!(h.1.form, TOWN | CORNER | MODERN_SHOPS) && h.1.from < day).filter_map(|(i, h)| h.rooms.iter().copied().find(empty).map(|r| (quiet(h), i as u32, r)));
        let (_, h, r) = l.max_by(|a, b| a.0.0.cmp(&b.0.0).then(a.0.1.total_cmp(&b.0.1)).then(b.1.cmp(&a.1)))?;
        self.rooms[r as usize].home = true;
        Some(h)
    }
    // Somebody needs a roof, and nothing stands empty: a shop nobody wants, or what their time builds, or whatever there is still room for, or another
    // storey on what is there
    #[allow(clippy::too_many_arguments)]
    pub fn new_homes(&mut self, land: &Land, day: i32, year: i32, pop: usize, rich: f32, many: usize, d: &mut Dice) -> Vec<u32> {
        if let Some(h) = self.shop_to_flat(day) {
            return vec![h];
        }
        let ad = year + FIRST - 1;
        let mut l = self.dwelling(year, pop, rich, many, d);
        l.extend(if ad < 1800 { &[COTTAGE, TOWN][..] } else if ad < 1919 { &[TOWN, ROW, BLOCK] } else { &[MODERN, SLAB, ROW_NEW] });
        for f in l {
            let o = self.put_up(land, f, day, year, 0.0, Why::Home);
            if !o.is_empty() {
                self.count_made(&o);
                return o;
            }
        }
        self.another_storey(day).into_iter().collect()
    }
    // the house that bears it best gets one more; it has new rooms then
    fn another_storey(&mut self, day: i32) -> Option<u32> {
        let h = self.standing().filter(|h| h.1.from < day && matches!(h.1.form, TOWN | CORNER | BLOCK | SLAB | MODERN | MODERN_SHOPS) && h.1.storeys < 9).min_by_key(|h| (h.1.storeys, h.1.key))?.0;
        let (st, had) = (self.houses[h].storeys, self.houses[h].rooms.clone());
        let like = had.iter().rev().map(|r| self.rooms[*r as usize].clone()).find(|r| r.home)?;
        self.houses[h].storeys = st + 1;
        for slot in 0..like.of {
            self.houses[h].rooms.push(self.rooms.len() as u32);
            self.rooms.push(Room { storey: st, slot, who: NONE, since: day, free: day - 400, was: NONE, ..like.clone() });
        }
        Some(h as u32)
    }
    pub fn count_made(&mut self, houses: &[u32]) {
        self.made.resize(FORMS, 0.0);
        for h in houses {
            let h = &self.houses[*h as usize];
            self.made[h.form as usize] += h.rooms.iter().filter(|r| self.rooms[**r as usize].home).count() as f32;
        }
    }
}
