// How land becomes a part of the city: which fields are next, and how they are cut into blocks. Every time has its own way to do that: lanes where
// people walked anyway, straight streets while a surveyor laid them out, bent ones for houses with a garden, wide pieces for works and for slabs.
use super::grown::*;
use super::lay::*;
use super::net::*;
use super::Zone;
use crate::beasts::Dice;
use crate::grid::{hash, unit as chance};
use crate::people::{FIRST, YEARS};

// how large the pieces are, how much longer than deep, how bent the streets, how crooked, how far out of the right angle, and what streets they are
#[derive(Clone, Copy)]
struct Cut { area: f32, long: f32, bend: f32, kink: f32, skew: f32, near: f32, way: Way, lanes: f32 }
fn cut_of(zone: Zone, ad: i32) -> Cut {
    let c = |area, long, bend, kink, skew, near, way, lanes| Cut { area, long, bend, kink, skew, near, way, lanes };
    use Way::*;
    match zone {
        Zone::OldTown => c(3_300.0, 1.5, 0.05, 3.2, 0.34, 9.0, Lane, 1.0),
        Zone::Works | Zone::Harbour => if ad < 1915 { c(15_000.0, 1.5, 0.0, 0.0, 0.05, 16.0, Street, 0.0) } else { c(26_000.0, 1.7, 0.02, 0.0, 0.04, 20.0, Street, 0.0) },
        Zone::Campus => c(26_000.0, 1.5, 0.05, 0.0, 0.10, 18.0, Street, 0.3),
        Zone::Villas => if ad < 1919 { c(13_500.0, 1.7, 0.02, 0.0, 0.06, 15.0, Street, 0.0) } else { c(10_500.0, 2.1, 0.13, 0.0, 0.16, 15.0, Street, 0.45) },
        Zone::Terraces => if ad < 1919 { c(7_600.0, 2.0, 0.0, 0.0, 0.03, 13.0, Street, 0.0) } else { c(9_000.0, 2.0, 0.09, 0.0, 0.10, 14.0, Street, 0.3) },
        _ => if ad < 1870 { c(6_800.0, 1.5, 0.01, 0.8, 0.10, 12.0, Street, 0.25) } else if ad < 1946 { c(9_800.0, 1.6, 0.0, 0.0, 0.02, 14.0, Street, 0.0) } else if ad < 1979 { c(24_000.0, 1.4, 0.05, 0.0, 0.08, 18.0, Street, 0.0) } else { c(11_000.0, 1.4, 0.02, 0.0, 0.05, 15.0, Street, 0.15) },
    }
}
const GREENS: [&str; 26] = ["Mill", "Church", "Castle", "Abbey", "Orchard", "Meadow", "Willow", "Garden", "Chapel", "Tanner", "Fuller", "Rope", "Cooper", "Potter", "Linden", "Chestnut", "Elm", "Ash", "Rose", "Swan", "Fox", "Hare", "Heron", "Lark", "Well", "Barley"];
const LATER: [&str; 30] = ["Station", "Victoria", "Union", "Park", "College", "Museum", "Foundry", "Factory", "Canal", "Signal", "Gas Works", "Harbour", "Exchange", "Bank", "Theatre", "Concert", "Library", "Observatory", "Poplar", "Birch", "Maple", "Hazel", "Juniper", "Sunset", "Hillside", "Lakeview", "Airfield", "Commerce", "Science", "Europe"];
const SIDES: [&str; 8] = ["East", "Southeast", "South", "Southwest", "West", "Northwest", "North", "Northeast"];
fn side(p: P) -> &'static str {
    SIDES[(p.1.atan2(p.0) / std::f32::consts::FRAC_PI_4).round().rem_euclid(8.0) as usize % 8]
}

impl Town {
    // everything between the great lines, in pieces that are laid out at one time each. The ground says which can be
    pub fn quarters(&mut self, lines: &[(f32, Vec<P>)]) {
        let mut d = self.dice_of(3, 0);
        let first = self.net.rings.len();
        for f in 0..first {
            if self.pieces[f].is != Use::Field {
                continue;
            }
            let p = middle(&self.net.line(f));
            // small ones in the middle, where the old town grows slowly
            let c = Cut { area: if long(p) < OLD * 1.15 { 26_000.0 } else { 105_000.0 }, long: 1.3, bend: 0.05, kink: 0.0, skew: 0.12, near: 22.0, way: Way::Street, lanes: 0.0 };
            self.divide(f, &c, 0, &mut d);
        }
        // and small ones where a village lies
        let beside_ = |t: &Town, f: usize, v: P| { let l = t.net.line(f); inside(&l, v) || (0..l.len()).any(|i| beside(v, l[i], l[(i + 1) % l.len()]) < 25.0) };
        for v in self.villages.clone() {
            for f in 0..self.net.rings.len() {
                if self.pieces[f].is == Use::Field && beside_(self, f, v) {
                    self.divide(f, &Cut { area: 24_000.0, long: 1.3, bend: 0.06, kink: 0.0, skew: 0.2, near: 20.0, way: Way::Street, lanes: 0.0 }, 0, &mut d);
                }
            }
        }
        for f in 0..self.net.rings.len() {
            if self.pieces[f].is != Use::Field {
                continue;
            }
            let l = self.net.line(f);
            let ([good, brook, ..], tilt) = self.ground.share(&l);
            let r = &self.net.rings[f];
            // (a bridge has cut the river in two)
            if brook > 0.4 && good < 0.6 && (0..r.len()).filter(|i| self.net.edge(r[*i], r[(*i + 1) % r.len()]).way == Way::River).count() > 1 {
                self.pieces[f].is = Use::Water;
                continue;
            }
            let mut by = 0;
            for i in 0..r.len() {
                let (a, b) = (r[i], r[(i + 1) % r.len()]);
                by |= match self.net.edge(a, b).way { Way::River => 1, Way::Shore => 2, Way::Rail => 4, Way::Motorway => 8, Way::Avenue => 16, _ => 0 };
            }
            let at = middle(&l);
            if self.villages.iter().any(|v| off(at, *v) < 210.0 && beside_(self, f, *v)) {
                by |= 32;
            }
            // from the market along a road, and from there over the fields
            let road = lines.iter().flat_map(|(k, l)| l.windows(2).scan(0.0, |s, w| { *s += off(w[0], w[1]); Some((*s, w[0], w[1])) }).map(|(s, a, b)| s * *k + beside(at, a, b) * 1.25).collect::<Vec<_>>()).fold(long(at) * 1.5, f32::min);
            // (the land of an old family, of the church, of an army: not for sale for a long time)
            let x = chance(hash(self.quarters.len() as u32 ^ self.seed.rotate_left(5)));
            let sold = if x < 0.17 && long(at) > 900.0 && by & 32 == 0 { -1.8 } else { x - 0.45 };
            self.pieces[f].quarter = self.quarters.len() as u32;
            self.quarters.push(Quarter { zone: Zone::Green, name: String::new(), opened: 0, at, far: long(at), road, sold, good, tilt, by, near: vec![] });
        }
        // a bridge joins what lies at its two ends
        let mut at: Vec<Vec<u32>> = vec![vec![]; self.net.at.len()];
        for (f, r) in self.net.rings.iter().enumerate().filter(|f| self.pieces[f.0].quarter != NONE) {
            r.iter().for_each(|i| at[*i as usize].push(self.pieces[f].quarter));
        }
        let wet = |a: u32, b: u32| self.net.over(a, b).is_some_and(|f| self.pieces[f as usize].is == Use::Water);
        let bridges: Vec<(u32, u32)> = self.net.all().into_iter().filter(|e| matches!(e.1.way, Way::Avenue | Way::Street) && wet(e.0.0, e.0.1) && wet(e.0.1, e.0.0)).map(|e| e.0).collect();
        let over: Vec<(u32, u32)> = bridges.iter().flat_map(|(a, b)| at[*a as usize].iter().flat_map(|x| at[*b as usize].iter().map(|y| (*x, *y)))).filter(|x| x.0 != x.1).collect();
        for f in 0..self.net.rings.len() {
            let q = self.pieces[f].quarter;
            let r = &self.net.rings[f];
            let mut l: Vec<u32> = (0..r.len()).filter_map(|i| self.net.over(r[i], r[(i + 1) % r.len()])).map(|g| self.pieces[g as usize].quarter).filter(|g| *g != NONE && *g != q).collect();
            l.extend(over.iter().filter_map(|(x, y)| if *x == q { Some(*y) } else if *y == q { Some(*x) } else { None }));
            l.sort_unstable();
            l.dedup();
            if q != NONE {
                self.quarters[q as usize].near = l;
            }
        }
    }
    // cut a piece as long as it is too large. All the pieces it has become
    fn divide(&mut self, f: usize, c: &Cut, year: i32, d: &mut Dice) -> Vec<usize> {
        let mut todo = vec![f];
        let mut o = vec![];
        while let Some(f) = todo.pop() {
            let l = self.net.line(f);
            let (a, h) = (area(&l), hull(&l));
            let (wide, deep) = (h.2.0, h.2.1.max(1.0));
            // not into strips nobody can build on
            if a < c.area * 1.45 && wide / deep < c.long * 1.9 || a < c.area * 0.75 || deep * 2.0 < 30.0 && wide < 60.0 {
                o.push(f);
                continue;
            }
            match self.halve(f, &l, a, h, c, year, d) {
                Some(g) => { todo.push(f); todo.push(g); }
                None => o.push(f),
            }
        }
        o.sort_unstable();
        o
    }
    fn halve(&mut self, f: usize, l: &[P], a: f32, (m, u, half): (P, P, P), c: &Cut, year: i32, d: &mut Dice) -> Option<usize> {
        let v = (-u.1, u.0);
        // across, until it is as long as it should be; else along
        let (axis, dir, reach) = if half.0 / half.1.max(1.0) > c.long * 0.8 { (u, v, half.0) } else { (v, u, half.1) };
        let ring = self.net.rings[f].clone();
        let n = ring.len();
        let mut found: Vec<(f32, Stop, Stop, P, P)> = vec![];
        let start = d.f() - 0.5;
        for k in 0..15 {
            let o = (start * 0.10 + (k as f32 - 7.0) * 0.048) * 2.0 * reach;
            for t in 0..3 {
                let turn_ = if t == 0 { 0.0 } else { (d.f() - 0.5) * 2.0 * c.skew.max(0.02) };
                let w = (dir.0 * turn_.cos() - dir.1 * turn_.sin(), dir.0 * turn_.sin() + dir.1 * turn_.cos());
                let p = plus(m, axis, o);
                if !inside(l, p) {
                    continue;
                }
                let (Some(x), Some(y)) = (self.net.hits(f, p, plus(p, w, 4000.0), &[]), self.net.hits(f, p, plus(p, w, -4000.0), &[])) else { continue };
                let (sx, sy) = (self.net.snap(f, x.1, c.near), self.net.snap(f, y.1, c.near));
                if sx == sy {
                    continue;
                }
                let (px, py) = (self.net.stop(f, sx), self.net.stop(f, sy));
                let e = unit(sub(px, py));
                // how evenly it divides
                let of = |s: Stop| match s { Stop::At(i) => (i, true), Stop::On(i, _) => (i, false) };
                let ((i, _), (j, there)) = (of(sx), of(sy));
                let mut part = vec![px];
                for k in 1..=n {
                    let k = (i + k) % n;
                    part.push(l[k]);
                    if k == j {
                        break;
                    }
                }
                if !there {
                    part.push(py);
                }
                let cut = area(&part).abs();
                let share = (cut / a).clamp(0.0, 1.0);
                if share.min(1.0 - share) < 0.24 {
                    continue;
                }
                let mut s = (share - 0.5).abs() * 2.6 + self.ground.hard(px, py) * 2.4;
                for (st, on, out) in [(sx, px, e), (sy, py, (-e.0, -e.1))] {
                    match st {
                        Stop::On(i, _) => {
                            let w = unit(sub(l[(i + 1) % n], l[i]));
                            s += (1.0 - turn(w, out).abs()) * 1.4;
                            s += match self.net.edge(ring[i], ring[(i + 1) % n]).way { Way::River | Way::Rail => 0.9, Way::Motorway => 1.4, Way::Shore => 0.5, Way::Field => 0.12, _ => 0.0 };
                        }
                        Stop::At(i) => {
                            // a street that goes on over there is the best there is
                            let me = ring[i];
                            let on_ = self.net.next_to(me).iter().filter(|q| !matches!(self.net.edge(me, **q).way, Way::Field | Way::River | Way::Rail | Way::Shore | Way::Motorway)).map(|q| dot(unit(sub(self.net.at[*q as usize], on)), out)).fold(0.0, f32::max);
                            let (b, g) = (unit(sub(l[(i + n - 1) % n], on)), unit(sub(l[(i + 1) % n], on)));
                            let flat = dot(b, out).max(dot(g, out)); // close along one that is there
                            s += if on_ > 0.96 { -0.45 } else { 0.25 } + (flat + 0.45).max(0.0) * 1.2;
                        }
                    }
                }
                found.push((s + d.f() * 0.12, sx, sy, px, py));
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, sx, sy, px, py) in found.into_iter().take(12) {
            let len = off(px, py);
            let way = if c.way == Way::Lane || d.f() < c.lanes && len < 190.0 { Way::Lane } else { c.way };
            let (e, nn) = (unit(sub(py, px)), (len / 38.0) as usize);
            let bow = if c.bend > 0.0 && len > 70.0 { (d.f() - 0.5) * 2.0 * c.bend * len } else { 0.0 };
            let mid: Vec<P> = if bow.abs() < 1.5 && c.kink == 0.0 { vec![] } else { (1..=nn).map(|i| { let t = i as f32 / (nn + 1) as f32; let side = bow * 4.0 * t * (1.0 - t) + (d.f() - 0.5) * 2.0 * c.kink; plus(plus(px, sub(py, px), t), (-e.1, e.0), side) }).collect() };
            // the name of the street it goes on from
            let goes_on = |t: &Town, s: Stop, out: P| match s {
                Stop::At(i) => { let me = ring[i]; let at = t.net.at[me as usize]; t.net.next_to(me).iter().map(|q| (dot(unit(sub(t.net.at[*q as usize], at)), out), t.net.edge(me, *q))).filter(|q| q.0 > 0.93 && q.1.way == way && q.1.road != NONE).max_by(|a, b| a.0.total_cmp(&b.0)).map(|q| q.1.road) }
                _ => None,
            };
            let old = goes_on(self, sx, (-e.0, -e.1)).or_else(|| goes_on(self, sy, e));
            for mid in [mid.clone(), mid.iter().enumerate().map(|(i, p)| { let t = (i + 1) as f32 / (nn + 1) as f32; let q = plus(px, sub(py, px), t); plus(q, sub(*p, q), 0.4) }).collect(), vec![]] {
                let road = old.unwrap_or(self.roads.len() as u32);
                if let Some(g) = self.net.cut(f, sx, &mid, sy, 0.5, Edge { way, road, since: year }) {
                    if old.is_none() {
                        self.road(way, year);
                    }
                    let same = self.pieces[f].clone();
                    self.sync();
                    self.pieces[g] = same;
                    return Some(g);
                }
            }
        }
        None
    }
    // The villages round the town are older than it is, but only by and by there is somebody in them who belongs to the town
    pub fn villages(&mut self, year: i32, pop: usize) {
        for v in self.villages.clone() {
            let k = (chance(hash(v.0 as i32 as u32 ^ self.seed)) * 1100.0) as usize;
            for q in 0..self.quarters.len() {
                let x = &self.quarters[q];
                if pop > 260 + k && x.by & 32 != 0 && x.opened == 0 && x.good > 0.5 && off(x.at, v) < 210.0 && !self.quarters.iter().any(|y| y.opened > 0 && y.by & 32 != 0 && off(y.at, v) < 210.0) {
                    self.open_quarter(q, Zone::OldTown, year);
                }
            }
        }
    }
    // The fields that become the next quarter of this kind: close to the city, and with what it needs
    pub fn next_quarter(&self, zone: Zone, year: i32) -> Option<usize> {
        let ad = year + FIRST - 1;
        let begun = self.quarters.iter().any(|q| q.opened > 0);
        let mut d = self.dice_of(11 + zone as u64, year);
        let grown: Vec<P> = self.quarters.iter().filter(|q| q.by & 32 != 0 && q.opened > 0).map(|q| q.at).collect();
        let near = |q: &Quarter, z: &[Zone]| q.near.iter().filter(|n| { let n = &self.quarters[**n as usize]; n.opened > 0 && z.contains(&n.zone) }).count() as f32;
        (0..self.quarters.len()).filter(|i| { let q = &self.quarters[*i]; q.opened == 0 && q.good > 0.5 && if begun { (zone == Zone::Works && ad >= 1962 && q.by & 24 == 24) || q.near.iter().any(|n| self.quarters[*n as usize].opened > 0) } else { q.far < OLD } })
            .map(|i| {
                let q = &self.quarters[i];
                let has = |b: u8| (q.by & b != 0) as u32 as f32;
                // at first one walks; with the railway, the trams and the cars the roads count, and a village that has grown is a middle of its own
                let mut far = q.far + (q.road - q.far) * ((ad - 1835) as f32 / 75.0).clamp(0.0, 1.0);
                if ad > 1870 {
                    far = grown.iter().map(|v| 720.0 + off(q.at, *v) * 1.15).fold(far, f32::min);
                }
                let mut s = -far / 420.0 + q.sold + 2.0 * (q.good - 1.0) - q.tilt * 5.0 + d.f() * 0.5 + 0.3 * q.near.iter().filter(|n| self.quarters[**n as usize].opened > 0).count() as f32;
                s += match zone {
                    Zone::OldTown => if q.far < OLD * 1.2 { 2.0 } else if q.by & 32 != 0 { 1.2 } else { -4.0 },
                    Zone::Works | Zone::Harbour => 0.0f32.max(if ad >= 1838 { 3.2 * has(4) } else { 0.0 }).max(if ad < 1935 { 1.7 * has(1) + 2.0 * has(2) } else { 0.0 }).max(if ad >= 1960 { 3.8 * has(8) } else { 0.0 }) + 0.9 * near(q, &[Zone::Works, Zone::Harbour]) - 1.6 * near(q, &[Zone::Villas]) - q.tilt * 12.0 + if q.far < 480.0 { -2.5 } else { q.far / 900.0 },
                    Zone::Villas => 1.3 * near(q, &[Zone::Villas]) + 0.8 * has(1) + 0.8 * has(2) - 2.4 * near(q, &[Zone::Works, Zone::Harbour]) - 1.6 * has(4) - 2.0 * has(8) + q.tilt * 9.0 + if q.far < 700.0 { -9.0 } else { q.far / 700.0 },
                    Zone::Terraces => 0.5 * near(q, &[Zone::Works, Zone::Harbour]).min(2.0) + 0.3 * near(q, &[Zone::Terraces]) - 0.9 * has(8),
                    Zone::Campus => (if (450.0..1500.0).contains(&q.far) { 1.5 } else { -2.0 }) - 1.2 * near(q, &[Zone::Works, Zone::Harbour]) - 0.5 * has(4),
                    _ => 0.6 * has(16) - 0.4 * near(q, &[Zone::Works, Zone::Harbour]) - 1.4 * has(8) + if ad > 1945 { q.far / 1100.0 } else { 0.0 },
                };
                // (nobody pulls a village down for that)
                if q.by & 32 != 0 && ad < 1930 && matches!(zone, Zone::Villas | Zone::Works | Zone::Harbour | Zone::Campus) {
                    s -= 9.0;
                }
                (s, i)
            }).filter(|x| x.0 > -6.0).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|x| x.1)
    }
    pub fn open_quarter(&mut self, q: usize, zone: Zone, year: i32) {
        let ad = year + FIRST - 1;
        let mut d = self.dice_of(40 + q as u64, year);
        // (what is older than the town keeps its lanes)
        let zone = if self.quarters[q].by & 32 != 0 && ad < 1905 && !matches!(zone, Zone::Works | Zone::Green | Zone::Villas | Zone::Campus) { Zone::OldTown } else { zone };
        let zone = if zone == Zone::Works && self.quarters[q].by & 3 != 0 && self.quarters[q].by & 4 == 0 && ad < 1935 { Zone::Harbour } else { zone };
        self.quarters[q].zone = zone;
        self.quarters[q].opened = year;
        self.quarters[q].name = self.name_quarter(q, &mut d);
        let Some(f) = (0..self.pieces.len()).find(|f| self.pieces[*f].quarter == q as u32) else { return };
        // (its streets are built with the first houses)
        if zone == Zone::Green {
            self.build_round(f, year);
            self.pieces[f].is = Use::Park;
            return;
        }
        let c = cut_of(zone, ad);
        self.pieces[f].is = Use::Block;
        let l = self.divide(f, &c, year, &mut d);
        for p in &l {
            let r = self.net.line(*p);
            let ([good, ..], _) = self.ground.share(&r);
            self.pieces[*p].is = if good < 0.45 { Use::Park } else { Use::Block };
            self.pieces[*p].good = good;
        }
        // a green for those who live there, about one block in twelve; in the middle of it, and larger where nothing else fits
        let homes = matches!(zone, Zone::Flats | Zone::Terraces | Zone::Villas | Zone::Shops);
        if homes && l.len() >= 5 && !l.iter().any(|p| self.pieces[*p].is == Use::Park) && d.f() < if ad < 1850 { 0.35 } else { 0.75 } {
            let m = self.quarters[q].at;
            let mid = |p: usize| off(middle(&self.net.line(p)), m) + 60.0 * self.pieces[p].good;
            let best = l.iter().copied().min_by(|a, b| mid(*a).total_cmp(&mid(*b))).unwrap();
            self.pieces[best].is = if ad >= 1900 && d.f() < 0.4 { Use::Sport } else { Use::Park };
        }
    }
    // how much of the way round a piece there are streets
    pub fn enclosed(&self, f: usize) -> f32 {
        let r = &self.net.rings[f];
        let l: Vec<(f32, bool)> = (0..r.len()).map(|i| { let (a, b) = (r[i], r[(i + 1) % r.len()]); let e = self.net.edge(a, b); (off(self.net.at[a as usize], self.net.at[b as usize]), is_street(e.way) && e.since > 0) }).collect();
        l.iter().filter(|x| x.1).map(|x| x.0).sum::<f32>() / l.iter().map(|x| x.0).sum::<f32>().max(1.0)
    }
    pub fn build_round(&mut self, f: usize, year: i32) {
        let r = self.net.rings[f].clone();
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            let w = self.net.edge(a, b);
            if is_street(w.way) {
                if w.since == 0 {
                    self.net.edge_mut(a, b).since = year.max(1);
                }
                self.named(w.road, a, b, year);
            }
        }
    }
    // a street gets its name with its first houses
    fn named(&mut self, road: u32, a: u32, b: u32, year: i32) {
        if !self.roads[road as usize].name.is_empty() {
            return;
        }
        let ad = year + FIRST - 1;
        let mut d = self.dice_of(0x5000 + road as u64, 0);
        let (pa, pb) = (self.net.at[a as usize], self.net.at[b as usize]);
        let way = self.roads[road as usize].way;
        let (near, far) = if long(pa) < long(pb) { (pa, pb) } else { (pb, pa) };
        let main = way == Way::Avenue as u8;
        for k in 0..60 {
            let kind = if main { ["Road", "Road", "Avenue"][d.below(3)] } else if way == Way::Lane as u8 { if ad < 1900 { ["Lane", "Alley", "Lane", "Row", "Passage"][d.below(5)] } else { ["Close", "Way", "Mews", "Path"][d.below(4)] } } else if ad < 1919 { ["Street", "Street", "Street", "Place"][d.below(4)] } else { ["Street", "Road", "Drive", "Crescent", "Way", "Gardens"][d.below(6)] };
            let of = if main && k < 4 { let m = plus(near, sub(far, near), 0.5); if long(m) < OLD * 1.3 && k == 0 { "High".to_string() } else { side(m).to_string() } } else if ad >= 1800 && d.f() < 0.42 && !self.fame.is_empty() { self.fame[d.below(self.fame.len())].clone() } else if ad < 1830 || d.f() < 0.35 { GREENS[d.below(GREENS.len())].to_string() } else { LATER[d.below(LATER.len())].to_string() };
            let kind = if of == "High" { "Street" } else { kind };
            let s = format!("{of} {kind}");
            if self.called.insert(s.clone()) {
                self.roads[road as usize].name = s;
                break;
            }
        }
        if self.roads[road as usize].name.is_empty() {
            self.roads[road as usize].name = format!("Street No. {road}");
        }
        self.roads[road as usize].from = near;
    }
    fn name_quarter(&mut self, q: usize, d: &mut Dice) -> String {
        let (at, by, zone, far) = { let q = &self.quarters[q]; (q.at, q.by, q.zone, q.far) };
        for k in 0..80 {
            let green = GREENS[d.below(GREENS.len())];
            let s = match zone {
                _ if by & 32 != 0 && zone != Zone::Green => format!("{green}{}", ["thorpe", "ham", "bourne", "stead", "ley"][d.below(5)]),
                Zone::OldTown => match k { 0 => "Old Market".into(), 1 => format!("{} Gate", side(at)), _ => format!("{green} Quarter") },
                Zone::Harbour => match k { 0 => "Harbour".into(), 1 => format!("{} Docks", side(at)), _ => format!("{green} Quay") },
                Zone::Works => if by & 4 != 0 && k == 0 { "Railway Works".into() } else { match d.below(3) { 0 => format!("{} Works", side(at)), 1 => format!("{green} Yards"), _ => format!("{} Yards", side(at)) } },
                Zone::Green => match k { 0 => "City Park".into(), _ => format!("{green} Park") },
                Zone::Campus => match k { 0 => "University".into(), 1 => format!("{} Campus", side(at)), _ => format!("{green} Campus") },
                _ => match d.below(6) {
                    0 if far < 1100.0 => format!("{}town", side(at)),
                    0 => format!("{} {}", side(at), ["End", "Side", "Fields"][d.below(3)]),
                    1 => format!("{green}field"),
                    2 if by & 3 != 0 => format!("{green} Bank"),
                    2 => format!("{green} Hill"),
                    3 if !self.fame.is_empty() => format!("{}{}", self.fame[d.below(self.fame.len())], ["ville", " Park", " Heights", " Green"][d.below(4)]),
                    4 => format!("{green}wood"),
                    _ => format!("{green} Green"),
                },
            };
            if self.called.insert(s.clone()) {
                return s;
            }
        }
        format!("Quarter {}", q + 1)
    }
}
pub fn today() -> i32 {
    FIRST + YEARS
}
