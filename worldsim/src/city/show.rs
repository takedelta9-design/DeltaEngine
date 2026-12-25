// The city as it stands on one day, for everybody who works on it: city.bin (city.rs).
use super::build::*;
use super::grown::*;
use super::lay::*;
use super::net::*;
use super::{Area, City, Class, District, Ground, Lot, Node, Street, Unit, Zone};
use crate::people::FIRST;
use std::collections::{BTreeMap, BinaryHeap, HashMap};

// (the motorway goes over or under them, and is told on its own)
// a line farther in on all sides, by so many metres on each
pub(super) fn inset(l: &[P], by: &[f32]) -> Vec<P> {
    let n = l.len();
    (0..n).map(|i| {
        let (a, b, c) = (l[(i + n - 1) % n], l[i], l[(i + 1) % n]);
        let (u, v) = (unit(sub(b, a)), unit(sub(c, b)));
        let (x, y) = (by[(i + n - 1) % n], by[i]);
        let (nu, nv) = ((-u.1, u.0), (-v.1, v.0));
        let k = turn(u, v);
        if k.abs() < 0.15 {
            return plus(b, unit((nu.0 + nv.0, nu.1 + nv.1)), (x + y) * 0.5);
        }
        // where the two lines meet that lie so far in
        let (p, q) = (plus(b, nu, x), plus(b, nv, y));
        let t = turn(sub(q, p), v) / k;
        let r = plus(p, u, t);
        if off(r, b) < 4.0 * x.max(y).max(1.0) { r } else { plus(b, unit((nu.0 + nv.0, nu.1 + nv.1)), x.max(y)) }
    }).collect()
}

// A line without its beginning, up to where that is so and stays so; a few metres of it are left in any case. (What it ends at has been drawn
// smoother than it was laid out, and can lie a little way along the line)
fn before(l: &[P], fine: impl Fn(P) -> bool) -> Vec<P> {
    let all: Vec<(usize, P)> = l.windows(2).enumerate().flat_map(|(k, w)| {
        let n = off(w[0], w[1]).ceil().max(1.0) as usize;
        (0..n).map(move |i| (k, plus(w[0], sub(w[1], w[0]), i as f32 / n as f32)))
    }).collect();
    let near = all[..(all.len() / 2).min(150)].iter().rposition(|p| !fine(p.1)).unwrap_or(0);
    if let Some((k, p)) = all[near..].iter().find(|p| fine(p.1)) {
        return [&[*p], &l[k + 1..]].concat();
    }
    let (a, b) = (l[l.len() - 2], l[l.len() - 1]);
    vec![plus(b, unit(sub(a, b)), off(a, b).min(4.0)), b]
}
// A lane both ways: whoever meets somebody drives onto the pavement
const LANE_BOTH: (f32, f32) = (2.5, 1.0);
fn both_ways(s: &mut Street) {
    if s.class == Class::Footway {
        // (what it was before one only walked there: `half` is all of it)
        let street = measures(Way::Street);
        s.class = if s.half > 5.0 { Class::Street } else { Class::Lane };
        (s.half, s.pave) = (street.0, street.1);
    }
    if s.class == Class::Lane {
        (s.half, s.pave) = LANE_BOTH;
    }
    s.lanes = [1, 1];
}
// So a lane is a one-way street only where that keeps nobody from any door, and where there would be no other way carts and cars may still use a street
// in which one walks
fn flows(c: &mut City) {
    for _ in 0..200 {
        let lost = c.cut_off();
        let one_way = |k: &usize| c.streets[*k].lanes.contains(&0);
        let mut one: Vec<usize> = lost.iter().copied().filter(one_way).collect();
        if one.is_empty() {
            // (the lane a street ends in, against which one does not get back)
            let at: std::collections::HashSet<u32> = lost.iter().flat_map(|k| [c.streets[*k].from, c.streets[*k].to]).collect();
            one = (0..c.streets.len()).filter(one_way).filter(|k| at.contains(&c.streets[*k].from) || at.contains(&c.streets[*k].to)).collect();
        }
        if !one.is_empty() {
            one.iter().for_each(|k| both_ways(&mut c.streets[*k]));
            continue;
        }
        let (mut cut, mut fine) = (vec![false; c.nodes.len()], vec![false; c.nodes.len()]);
        for (k, s) in c.streets.iter().enumerate().filter(|s| s.1.class != Class::Footway) {
            let l = if lost.binary_search(&k).is_ok() { &mut cut } else { &mut fine };
            (l[s.from as usize], l[s.to as usize]) = (true, true);
        }
        let ways = c.streets.iter().enumerate().filter(|s| s.1.class == Class::Footway && (cut[s.1.from as usize] || cut[s.1.to as usize]));
        let Some(k) = ways.min_by_key(|(k, s)| (!(fine[s.from as usize] || fine[s.to as usize]), *k)).map(|s| s.0) else { return };
        both_ways(&mut c.streets[k]);
    }
}

impl Town {
    // Which pieces of street there are: those that were built, and those without which one could not get from one to another. `ends`: where the
    // roads from outside come in
    pub fn streets(&self, ends: &[u32], year: i32) -> Vec<(u32, u32)> {
        let all = self.net.all();
        let mut own: BTreeMap<(u32, u32), ()> = all.iter().filter(|e| (1..=year).contains(&e.1.since) && is_street(e.1.way)).map(|e| (e.0, ())).collect();
        let n = self.net.at.len();
        // from the market on; whatever cannot be reached is joined by the shortest way over lines that are not built yet
        let start = (0..n as u32).filter(|i| self.net.next_to(*i).iter().any(|j| own.contains_key(&(*i.min(j), *i.max(j))))).min_by(|a, b| long(self.net.at[*a as usize]).total_cmp(&long(self.net.at[*b as usize])));
        let Some(start) = start else { return vec![] };
        for _ in 0..200 {
            let mut far = vec![f32::MAX; n];
            let mut from = vec![NONE; n];
            let mut todo = BinaryHeap::new();
            far[start as usize] = 0.0;
            todo.push((std::cmp::Reverse(0u32), start));
            while let Some((std::cmp::Reverse(d), i)) = todo.pop() {
                if d as f32 / 16.0 > far[i as usize] + 0.1 {
                    continue;
                }
                for j in self.net.next_to(i) {
                    let e = self.net.edge(i, *j);
                    if !matches!(e.way, Way::Avenue | Way::Street | Way::Lane) {
                        continue;
                    }
                    let l = off(self.net.at[i as usize], self.net.at[*j as usize]);
                    let k = if own.contains_key(&(i.min(*j), i.max(*j))) { 0.0 } else { 1.0 };
                    let t = far[i as usize] + l * k;
                    if t < far[*j as usize] - 0.07 {
                        (far[*j as usize], from[*j as usize]) = (t, i);
                        todo.push((std::cmp::Reverse((t * 16.0) as u32), *j));
                    }
                }
            }
            // the nearest one that is cut off
            let lost = own.keys().map(|e| e.0).chain(ends.iter().copied()).filter(|i| far[*i as usize] > 0.5 && far[*i as usize] < f32::MAX).min_by(|a, b| far[*a as usize].total_cmp(&far[*b as usize]).then(a.cmp(b)));
            let Some(mut i) = lost else { break };
            while from[i as usize] != NONE {
                let j = from[i as usize];
                own.insert((i.min(j), i.max(j)), ());
                i = j;
            }
        }
        own.into_keys().collect()
    }
    // what a quarter is by now: by what stands in it
    fn is_now(&self, q: usize, floors: &[BTreeMap<u8, f32>]) -> Zone {
        let z = self.quarters[q].zone;
        let f = &floors[q];
        let sum = |l: &[u8]| l.iter().map(|k| f.get(k).copied().unwrap_or(0.0)).sum::<f32>();
        let all: f32 = f.values().sum::<f32>().max(1.0);
        let desks = sum(&[OFFICE, OFFICES, TOWER, HOTEL]) / all;
        let shops = sum(&[STORE, MALL, MARKET, SHOP]) / all + sum(&[CORNER, MODERN_SHOPS, TOWN]) / all * 0.3;
        match z {
            Zone::OldTown | Zone::Campus | Zone::Villas | Zone::Harbour | Zone::Works => z,
            _ if desks > 0.32 && self.quarters[q].far < 900.0 => Zone::Core,
            _ if desks > 0.24 => Zone::Offices,
            _ if shops + desks > 0.30 && self.quarters[q].far < 1000.0 => Zone::Shops,
            _ => { let rows = sum(&[ROW, ROW_NEW, COTTAGE]) / all; if rows > 0.45 { Zone::Terraces } else if z == Zone::Terraces { z } else { Zone::Flats } }
        }
    }
    // on the morning of a day: what is built or left later in the year nobody sees yet
    pub fn show(&self, today: i32, ends: &[u32]) -> City {
        let year = (today - 1).div_euclid(365) + 1;
        let ad = year + FIRST - 1;
        let up: Vec<&House> = self.houses.iter().filter(|h| h.from < today && h.to >= today).collect();
        let mut c = City { year: (today.div_euclid(365) + FIRST) as u16, ..Default::default() };
        let mut names: HashMap<String, u32> = HashMap::new();
        let mut name = |c: &mut City, s: &str| *names.entry(s.to_string()).or_insert_with(|| { c.names.push(s.to_string()); c.names.len() as u32 - 1 });
        c.name = name(&mut c, &self.name);
        let world = |p: P| { let q = plus(self.at, p, 1.0); let w = |v: f32| (v + crate::grid::LONG * 0.5).rem_euclid(crate::grid::LONG) - crate::grid::LONG * 0.5; (w(q.0), w(q.1)) };
        // districts
        let mut floors: Vec<BTreeMap<u8, f32>> = vec![BTreeMap::new(); self.quarters.len()];
        for h in &up {
            *floors[self.pieces[h.piece as usize].quarter as usize].entry(h.form).or_default() += h.half.0 * h.half.1 * 4.0 * h.storeys as f32;
        }
        let mut district = vec![NONE; self.quarters.len()];
        let mut lived = vec![false; self.quarters.len()];
        up.iter().for_each(|h| lived[self.pieces[h.piece as usize].quarter as usize] = true);
        for (i, q) in self.quarters.iter().enumerate().filter(|q| lived[q.0] || (1..=year).contains(&q.1.opened) && q.1.zone == Zone::Green) {
            district[i] = c.districts.len() as u32;
            let n = name(&mut c, &q.name);
            c.districts.push(District { zone: self.is_now(i, &floors), name: n, at: world(q.at) });
        }
        // streets, from crossing to crossing
        let l = self.streets(ends, year);
        let mut next: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        l.iter().for_each(|(a, b)| { next.entry(*a).or_default().push(*b); next.entry(*b).or_default().push(*a); });
        // where a main road meets the motorway one can get onto it
        let fast: std::collections::BTreeSet<u32> = self.net.all().iter().filter(|e| e.1.way == Way::Motorway && (1..=year).contains(&e.1.since)).flat_map(|e| [e.0.0, e.0.1]).collect();
        let meet = |way: Way| -> Vec<u32> { fast.iter().copied().filter(|i| next.get(i).is_some_and(|l| l.iter().any(|j| self.net.edge(*i, *j).way == way))).collect() };
        let mut ramps = meet(Way::Avenue);
        // (and where that is one alone, or none, the street farthest from it, or nobody who drives onto it ever gets off again)
        for _ in ramps.len()..2 {
            let far = |i: &u32| ramps.iter().map(|r| off(self.net.at[*r as usize], self.net.at[*i as usize])).fold(1e6, f32::min);
            let other = meet(Way::Street).into_iter().filter(|i| far(i) > 400.0).max_by(|a, b| far(a).total_cmp(&far(b)).then(b.cmp(a)));
            ramps.extend(other);
        }
        // No street crosses it on the level: all of them end before it, on either side. Only where something could not be reached any more one gets onto it,
        // and so to the other side
        let part_at = |ramps: &[u32], i: u32, j: u32| if fast.contains(&i) && !ramps.contains(&i) { (i, j) } else { (i, NONE) };
        for _ in 0..60 {
            let mut part: BTreeMap<(u32, u32), usize> = BTreeMap::new();
            let mut fine = vec![];
            for a in l.iter().map(|e| part_at(&ramps, e.0, e.1)) {
                if part.contains_key(&a) {
                    continue;
                }
                let (k, mut open) = (fine.len(), vec![a]);
                fine.push(false);
                part.insert(a, k);
                while let Some((i, only)) = open.pop() {
                    fine[k] |= ramps.contains(&i);
                    for j in next[&i].iter().filter(|j| only == NONE || **j == only) {
                        let b = part_at(&ramps, *j, i);
                        if part.insert(b, k).is_none() {
                            open.push(b);
                        }
                    }
                }
            }
            if fine.len() < 2 || fine.iter().all(|f| *f) {
                break;
            }
            let lost = |i: &u32| next.get(i).is_some_and(|l| l.iter().any(|j| !fine[part[&part_at(&ramps, *i, *j)]]));
            let wide = |i: &u32| next[i].iter().map(|j| self.net.edge(*i, *j).way as u8).min();
            let Some(i) = fast.iter().copied().filter(|i| !ramps.contains(i) && lost(i)).min_by_key(|i| (wide(i), next[i].len() == 1, *i)) else { break };
            ramps.push(i);
        }
        let ramp = |i: u32| ramps.contains(&i);
        // a road through the fields, or a street of the town
        let begun: Vec<bool> = self.pieces.iter().map(|p| !p.houses.is_empty() || p.is == Use::Square).collect();
        let lined = |a: u32, b: u32| [self.net.over(a, b), self.net.over(b, a)].iter().flatten().any(|f| begun[*f as usize]);
        // (and so is a bridge between two parts of it)
        let meets = |i: u32| self.net.next_to(i).iter().any(|j| lined(i, *j));
        let town = |a: u32, b: u32| lined(a, b) || off(self.net.at[a as usize], self.net.at[b as usize]) < 220.0 && meets(a) && meets(b);
        let same = |i: u32| { let n = &next[&i]; !fast.contains(&i) && n.len() == 2 && town(i, n[0]) == town(i, n[1]) && { let (a, b) = (self.net.edge(i, n[0]), self.net.edge(i, n[1])); a.way == b.way && a.road == b.road } };
        // how far along the motorway, and where on it
        let along = |p: P| {
            let mut s = 0.0;
            let mut best = (f32::MAX, (0.0, p));
            for w in self.fast.windows(2) {
                let (d, l) = (sub(w[1], w[0]), off(w[0], w[1]));
                let t = (dot(sub(p, w[0]), d) / dot(d, d).max(1e-6)).clamp(0.0, 1.0);
                let q = plus(w[0], d, t);
                if off(p, q) < best.0 {
                    best = (off(p, q), (s + t * l, q));
                }
                s += l;
            }
            best.1
        };
        // where a street ends because of the motorway: at it, or close by where it goes no further anyway
        let by_it = |p: P, w: f32| off(p, along(p).1) < measures(Way::Motorway).0 + w + 2.0;
        let wide = { let m = measures(Way::Street); m.0 + m.1 };
        let ends = |i: u32| fast.contains(&i) && !ramp(i) || !fast.is_empty() && next[&i].len() == 1 && !fast.contains(&i) && by_it(self.net.at[i as usize], wide);
        let mut node: BTreeMap<u32, u32> = BTreeMap::new();
        for i in next.keys().filter(|i| !same(**i) && !ends(**i)) {
            node.insert(*i, c.nodes.len() as u32);
            let ways: Vec<Way> = next[i].iter().map(|j| self.net.edge(*i, *j).way).collect();
            let large = ways.iter().filter(|w| matches!(w, Way::Avenue)).count();
            // a street that ends at the railway or at the river ends before it
            let mut p = self.net.at[*i as usize];
            if ways.len() == 1 && !ramp(*i) {
                let stop = self.net.next_to(*i).iter().map(|j| match self.net.edge(*i, *j).way { Way::Rail => 12.0, Way::River => 5.0, Way::Shore => 7.0, Way::Motorway => 24.0, _ => 0.0 }).fold(0.0, f32::max);
                let to = self.net.at[next[i][0] as usize];
                p = plus(p, unit(sub(to, p)), f32::min(stop, off(p, to) * 0.6));
            }
            if ramp(*i) {
                p = along(p).1;
            }
            c.nodes.push(Node { at: world(p), lights: ad >= 1926 && (ways.len() > 2 && large >= 2 || ramp(*i)) });
        }
        // the motorway, from one of those places to the next, and out into the country at both ends
        if !fast.is_empty() {
            let mut l: Vec<(f32, P, u32)> = fast.iter().filter(|i| ramp(**i)).map(|i| { let (s, p) = along(self.net.at[*i as usize]); (s, p, *i) }).collect();
            let mut s = 0.0;
            for (k, p) in self.fast.iter().enumerate() {
                s += if k > 0 { off(self.fast[k - 1], *p) } else { 0.0 };
                if l.iter().all(|x| x.2 == NONE || (x.0 - s).abs() > 20.0) {
                    l.push((s, *p, NONE));
                }
            }
            l.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (half, pave, lanes, parks) = measures(Way::Motorway);
            let n = name(&mut c, "Ring Motorway");
            let mut from = 0;
            let mut at = NONE;
            for k in 0..l.len() {
                if k > 0 && k + 1 < l.len() && l[k].2 == NONE {
                    continue;
                }
                let here = node.get(&l[k].2).copied().unwrap_or_else(|| { c.nodes.push(Node { at: world(l[k].1), lights: false }); c.nodes.len() as u32 - 1 });
                if k > 0 {
                    let mut line: Vec<P> = l[from..=k].iter().map(|x| world(x.1)).collect();
                    let e = line.len() - 1;
                    (line[0], line[e]) = (c.nodes[at as usize].at, c.nodes[here as usize].at);
                    c.streets.push(Street { class: Class::Motorway, name: n, from: at, to: here, lanes, parks, half, pave, line });
                }
                (from, at) = (k, here);
            }
        }
        let mut street_of: HashMap<(u32, u32), u32> = HashMap::new();
        let mut put = |c: &mut City, l: Vec<u32>, node: &BTreeMap<u32, u32>| {
            let e = self.net.edge(l[0], l[1]);
            let (half, pave, lanes, parks) = if e.way == Way::Avenue && !town(l[0], l[1]) { (3.7, 0.0, [1, 1], false) } else { measures(e.way) };
            let mut line: Vec<P> = l.iter().map(|i| self.net.at[*i as usize]).collect();
            // before the motorway: as far as it takes to turn round there
            for i in [l[0], l[l.len() - 1]] {
                if ends(i) {
                    line = before(&line, |p| !by_it(p, half + pave));
                }
                line.reverse();
            }
            let mut line: Vec<P> = line.into_iter().map(world).collect();
            let mut at = |i: u32, p: P| if ends(i) { c.nodes.push(Node { at: p, lights: false }); c.nodes.len() as u32 - 1 } else { node[&i] };
            let (a, b) = (at(l[0], line[0]), at(l[l.len() - 1], line[line.len() - 1]));
            line[0] = c.nodes[a as usize].at;
            *line.last_mut().unwrap() = c.nodes[b as usize].at;
            let walk = ad >= 1974 && matches!(e.way, Way::Street | Way::Lane) && l.iter().all(|i| long(self.net.at[*i as usize]) < OLD * 0.72);
            let class = if walk { Class::Footway } else { match e.way { Way::Avenue => Class::Avenue, Way::Street => Class::Street, _ => Class::Lane } };
            let n = &self.roads[e.road as usize].name;
            let n = name(c, if n.is_empty() { "Old Road" } else { n });
            let k = c.streets.len() as u32;
            l.windows(2).for_each(|w| { street_of.insert((w[0].min(w[1]), w[0].max(w[1])), k); });
            // where one only walks there is no kerb
            let (half, pave, lanes, parks) = if walk { (half + pave, 0.0, [0, 0], false) } else { (half, pave, lanes, parks) };
            c.streets.push(Street { class, name: n, from: a, to: b, lanes, parks, half, pave, line });
            // (nobody thought of one-way streets before there were cars)
            if class == Class::Lane && ad < 1925 {
                both_ways(c.streets.last_mut().unwrap());
            }
        };
        let mut seen: std::collections::HashSet<(u32, u32)> = Default::default();
        let mut starts: Vec<u32> = node.keys().copied().collect();
        // (a ring road without a crossing begins somewhere too)
        starts.extend(next.keys().filter(|i| ends(**i)));
        starts.extend(next.keys().filter(|i| !node.contains_key(i) && !ends(**i)));
        for i in starts {
            for j in &next[&i] {
                if !seen.insert((i.min(*j), i.max(*j))) {
                    continue;
                }
                let mut l = vec![i, *j];
                while !node.contains_key(l.last().unwrap()) && !ends(l[l.len() - 1]) && l[l.len() - 1] != i {
                    let (a, b) = (l[l.len() - 2], l[l.len() - 1]);
                    let k = *next[&b].iter().find(|x| **x != a).unwrap();
                    seen.insert((b.min(k), b.max(k)));
                    l.push(k);
                }
                for q in [l[0], l[l.len() - 1]] {
                    if !node.contains_key(&q) && !ends(q) {
                        node.insert(q, c.nodes.len() as u32);
                        c.nodes.push(Node { at: world(self.net.at[q as usize]), lights: false });
                    }
                }
                put(&mut c, l, &node);
            }
        }
        flows(&mut c);
        // buildings, and what is in them
        let mut near: HashMap<u32, Vec<(u32, u32)>> = HashMap::new();
        for (a, b) in &l {
            near.entry(self.net.edge(*a, *b).road).or_default().push((*a, *b));
        }
        for h in &up {
            let front = h.ground().point(0.0, 1.0);
            let e = near.get(&h.road).and_then(|l| l.iter().min_by(|x, y| { let d = |e: &(u32, u32)| beside(front, self.net.at[e.0 as usize], self.net.at[e.1 as usize]); d(x).total_cmp(&d(y)) }));
            let lot = c.lots.len() as u32;
            // (another storey can have been put on it since)
            let rooms = || h.rooms.iter().map(|r| &self.rooms[*r as usize]);
            let late = rooms().filter(|r| r.home && r.since >= today && r.since > h.from).map(|r| r.storey).min();
            let rooms = rooms().filter(|r| late.is_none_or(|l| r.storey < l));
            c.lots.push(Lot { build: h.build, district: district[self.pieces[h.piece as usize].quarter as usize], street: e.map_or(0, |e| street_of[e]), number: h.number, at: world(h.at), way: h.way, half: h.half, yard: h.yard, storeys: late.unwrap_or(h.storeys), high: h.high, year: (h.from / 365 + FIRST) as u16, key: h.key });
            for r in rooms {
                let who = if r.who != NONE && r.since < today { r.who } else if r.free >= today { r.was } else { NONE };
                c.units.push(Unit { lot, storey: r.storey, slot: r.slot, of: r.of, home: if r.home { who } else { NONE }, firm: if r.home { NONE } else { who } });
            }
        }
        // greens, squares, water, the railway
        for (f, p) in self.pieces.iter().enumerate() {
            let ground = match p.is { Use::Square => Ground::Square, Use::Park => Ground::Park, Use::Sport => Ground::Sport, Use::Block if p.houses.is_empty() => Ground::Empty, _ => continue };
            if p.is != Use::Square && (p.quarter == NONE || !(1..=year).contains(&self.quarters[p.quarter as usize].opened) || self.quarters[p.quarter as usize].zone != Zone::Green && self.enclosed(f) < 0.6) {
                continue;
            }
            let r = &self.net.rings[f];
            let by: Vec<f32> = (0..r.len()).map(|i| { let w = self.net.edge(r[i], r[(i + 1) % r.len()]).way; if matches!(w, Way::Rail) { 9.0 } else { room_beside(w) } }).collect();
            let ring = inset(&self.net.line(f), &by);
            if area(&ring) > 60.0 {
                let n = match p.is { Use::Block => String::new(), Use::Square => "Market Square".to_string(), Use::Park => format!("{} Park", self.quarters[p.quarter as usize].name.trim_end_matches(" Park")), _ => format!("{} Sports Ground", self.quarters[p.quarter as usize].name) };
                let n = if n.is_empty() { NONE } else { name(&mut c, &n) };
                c.areas.push(Area { ground, name: n, edge: ring.into_iter().map(world).collect() });
            }
        }
        let strip = |l: &[(P, f32)]| -> Vec<P> { let n = l.len(); let side = |s: f32| (0..n).map(move |i| { let d = unit(sub(l[(i + 1).min(n - 1)].0, l[i.max(1) - 1].0)); plus(l[i].0, (-d.1, d.0), s * l[i].1) }).collect::<Vec<P>>(); let mut o = side(1.0); o.extend(side(-1.0).into_iter().rev()); o };
        if self.water.len() > 1 {
            let n = name(&mut c, "River");
            c.areas.push(Area { ground: Ground::Water, name: n, edge: strip(&self.water).into_iter().map(world).collect() });
        }
        if self.station != (0.0, 0.0) && self.houses.iter().any(|h| h.form == STATION && h.from < today) {
            let n = name(&mut c, "Railway");
            let l: Vec<(P, f32)> = self.rail.iter().map(|p| (*p, 6.0)).collect();
            c.areas.push(Area { ground: Ground::Rail, name: n, edge: strip(&l).into_iter().map(world).collect() });
        }
        c
    }
}
