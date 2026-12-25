// Where the paths really run. The simulation knows them as cells of 256 m; here each piece finds its way on the ground itself: along the rivers
// and not in them, over them where that is short, and there a bridge stands. The map and the world draw the same lines.
use super::*;
use crate::ground::{Shape, USUAL};
use std::collections::BTreeMap;

const LONGEST: f32 = 150.0; // no bridge is longer
pub const BETWEEN: u32 = 1; // it joins two regions
pub const BRIDGE: u32 = 2;
pub const FERRY: u32 = 4; // too wide for a bridge: there is nothing to walk on
pub type P = (f32, f32);
#[derive(Clone)]
pub struct Road {
    pub a: P,
    pub b: P,
    pub from: i32,
    pub load: f32,
    pub kind: u32,
}
// how the ground is at a place: how high, how far above water, how far from a river (less than 0: in it)
#[derive(Clone, Copy)]
pub struct Spot {
    pub h: f32,
    pub above: f32,
    pub bank: f32,
}
impl Spot {
    pub fn wet(&self) -> bool {
        self.above < 0.05 || self.bank < 0.4
    }
    // nearly wet: whoever asks only every quarter of a metre has to count this as water, or misses the narrowest of it
    pub(super) fn damp(&self) -> bool {
        self.above < 0.10 || self.bank < 0.65
    }
    pub fn free(&self, bank: f32) -> bool {
        self.above > 0.8 && self.bank > bank
    }
}
pub fn add(a: P, b: P) -> P {
    (wrap(a.0 + b.0), wrap(a.1 + b.1))
}
// from a to b, the short way round the world
pub fn to(a: P, b: P) -> P {
    (wrap(b.0 - a.0), wrap(b.1 - a.1))
}
pub fn mid(a: P, b: P, t: f32) -> P {
    let d = to(a, b);
    add(a, (d.0 * t, d.1 * t))
}
// into how many parts a way is cut to look for water on it: a quarter of a metre each
fn asked(a: P, b: P) -> usize {
    let d = to(a, b);
    (d.0.hypot(d.1) * 4.0).ceil().max(1.0) as usize
}
impl Land {
    pub fn shape(&self) -> Shape<'_> {
        Shape { h: &self.levels, r: &self.nodes, k: USUAL, rise: 0.0 }
    }
    pub fn spot_at(&self, p: P) -> Spot {
        let (x, y) = (wrap(p.0) as f64, wrap(p.1) as f64);
        let s = self.shape();
        let (h, w) = s.land(x, y);
        Spot { h, above: h - w, bank: s.river(x, y).map_or(1e6, |r| r.bank) }
    }
    pub fn steep_at(&self, p: P) -> f32 {
        let (x, y) = (p.0 / 64.0 - 0.5, p.1 / 64.0 - 0.5);
        let d = |a: f32, b: f32, c: f32, e: f32| (self.high.line(a, b) - self.high.line(c, e)) / 64.0;
        d(x + 0.5, y, x - 0.5, y).hypot(d(x, y + 0.5, x, y - 0.5))
    }
    // the river next to it, if there is one within about a hundred metres
    pub fn river_at(&self, p: P) -> Option<crate::ground::River> {
        self.shape().river(wrap(p.0) as f64, wrap(p.1) as f64)
    }
    // for a picture: how dense the woods are, and how the light falls
    pub fn looks_at(&self, p: P) -> (f32, f32) {
        let (x, y) = (p.0 / 64.0 - 0.5, p.1 / 64.0 - 0.5);
        let slope = |a: f32, b: f32| self.high.line(x + a, y + b);
        ((self.tint[cell(p, N)][3] * (1.0 - self.crop.v[cell(p, N)])).clamp(0.0, 1.0), ((slope(0.5, 0.0) - slope(-0.5, 0.0) + slope(0.0, 0.5) - slope(0.0, -0.5)) / 64.0 * 1.1).clamp(-0.25, 0.2))
    }
    // how good it is to live there
    pub fn site_at(&self, p: P) -> f32 {
        self.site.v[cell(p, N)]
    }
    // the nearest place that is dry and not steep, within about so many metres
    pub fn dry_near(&self, p: P, bank: f32, most: f32) -> Option<P> {
        (0..400).map(|k| { let (r, a) = ((k as f32).sqrt() * 11.0, k as f32 * 2.399_963); (r, add(p, (a.cos() * r, a.sin() * r))) }).take_while(|q| q.0 < most).find(|q| self.spot_at(q.1).free(bank) && self.steep_at(q.1) < 0.3).map(|q| q.1)
    }
    // how many metres of the straight way lie in water; None where it is steep or runs close along a river
    fn straight(&self, a: P, b: P) -> Option<f32> {
        let d = to(a, b);
        let n = (d.0.hypot(d.1) / 6.0).ceil().max(1.0) as usize;
        let (mut wet, mut tight) = (0, 0);
        for i in 0..=n {
            let q = mid(a, b, i as f32 / n as f32);
            let s = self.spot_at(q);
            wet += s.wet() as usize;
            tight += (!s.wet() && !s.free(5.0)) as usize;
            if self.steep_at(q) > 0.4 {
                return None;
            }
        }
        (tight <= 2 + 2 * (wet > 0) as usize).then_some(wet as f32 * 6.0)
    }
    // from one place to another a few hundred metres away, as somebody would walk
    fn walk(&self, a: P, b: P) -> Vec<P> {
        if self.straight(a, b) == Some(0.0) {
            return vec![a, b];
        }
        const G: f32 = 16.0;
        let d = to(a, b);
        let (x0, y0) = ((d.0.min(0.0) / G).floor() as i32 - 8, (d.1.min(0.0) / G).floor() as i32 - 8);
        let (w, h) = ((d.0.abs() / G).ceil() as i32 + 17, (d.1.abs() / G).ceil() as i32 + 17);
        let at = |i: usize| add(a, ((i as i32 % w + x0) as f32 * G, (i as i32 / w + y0) as f32 * G));
        let hard: Vec<f32> = (0..(w * h) as usize).map(|i| {
            let q = at(i);
            let s = self.spot_at(q);
            1.0 + self.steep_at(q) * 7.0 + if s.wet() { 9.0 } else if !s.free(7.0) { 1.5 } else { 0.0 }
        }).collect();
        let node = |p: P| ((((p.1 / G).round() as i32 - y0).clamp(0, h - 1)) * w + ((p.0 / G).round() as i32 - x0).clamp(0, w - 1)) as usize;
        let (s, e) = (node((0.0, 0.0)), node(d));
        let (mut cost, mut from) = (vec![u32::MAX; hard.len()], vec![usize::MAX; hard.len()]);
        let mut heap = BinaryHeap::new();
        cost[s] = 0;
        heap.push((std::cmp::Reverse(0u32), s));
        while let Some((std::cmp::Reverse(c), i)) = heap.pop() {
            if i == e {
                break;
            }
            if c > cost[i] {
                continue;
            }
            let (x, y) = (i as i32 % w, i as i32 / w);
            for (dx, dy, l) in [(1, 0, 10.0), (-1, 0, 10.0), (0, 1, 10.0), (0, -1, 10.0), (1, 1, 14.1), (1, -1, 14.1), (-1, 1, 14.1), (-1, -1, 14.1f32)] {
                let (u, v) = (x + dx, y + dy);
                if u < 0 || v < 0 || u >= w || v >= h {
                    continue;
                }
                let j = (v * w + u) as usize;
                let n = c + (l * (hard[i] + hard[j]) * 5.0) as u32;
                if n < cost[j] {
                    (cost[j], from[j]) = (n, i);
                    heap.push((std::cmp::Reverse(n), j));
                }
            }
        }
        let mut l = vec![b];
        let mut i = from[e];
        while i != usize::MAX && i != s {
            l.push(at(i));
            i = from[i];
        }
        l.push(a);
        l.reverse();
        // as straight as it can be without more water under it
        let wet: Vec<bool> = l.iter().map(|q| self.spot_at(*q).wet()).collect();
        let (mut o, mut i) = (vec![l[0]], 0);
        while i + 1 < l.len() {
            let j = (i + 2..l.len().min(i + 26)).rev().find(|j| { let had = wet[i..=*j].iter().filter(|w| **w).count() as f32 * G; self.straight(l[i], l[*j]).is_some_and(|w| w <= had) }).unwrap_or(i + 1);
            o.push(l[j]);
            i = j;
        }
        // and round where it turns, away from water
        for _ in 0..2 {
            let mut r = vec![o[0]];
            for k in 1..o.len() - 1 {
                let (p, q) = (mid(o[k], o[k - 1], 0.25), mid(o[k], o[k + 1], 0.25));
                let clear = |q: P| self.spot_at(q).free(4.0);
                if clear(p) && clear(q) && clear(o[k]) { r.extend([p, q]) } else { r.push(o[k]) }
            }
            r.push(o[o.len() - 1]);
            o = r;
        }
        o
    }
    // is there water anywhere on the straight way from a to b. A brook is narrower than the steps of a street: a few places on the way are not enough
    pub fn dry(&self, a: P, b: P) -> bool {
        let n = asked(a, b);
        (0..=n).all(|i| !self.spot_at(mid(a, b, i as f32 / n as f32)).damp())
    }
    // a way cut where it crosses water: its pieces, and whether each is a bridge (or too long for one)
    fn cut(&self, l: &[P]) -> Vec<(P, P, u32)> {
        let mut o = vec![];
        for w in l.windows(2) {
            let d = to(w[0], w[1]);
            let long = d.0.hypot(d.1);
            if long < 0.01 {
                continue;
            }
            let n = asked(w[0], w[1]);
            let mut runs: Vec<(f32, f32)> = vec![];
            for i in 0..=n {
                let t = i as f32 / n as f32 * long;
                if self.spot_at(mid(w[0], w[1], t / long)).damp() {
                    match runs.last_mut() { Some(r) if t - r.1 < 7.0 => r.1 = t, _ => runs.push((t, t)) }
                }
            }
            // damp ground alone needs no bridge: from the first real water to the last, to 5 cm
            let real = |(a, b): (f32, f32)| {
                let (a, m) = ((a - 0.25).max(0.0), ((b - a + 0.5) * 20.0) as usize);
                let wet = |i: &usize| self.spot_at(mid(w[0], w[1], ((a + *i as f32 * 0.05) / long).min(1.0))).wet();
                Some((a + (0..=m).find(wet)? as f32 * 0.05, a + (0..=m).rev().find(wet)? as f32 * 0.05))
            };
            let mut at = 0.0;
            for (a, b) in runs.into_iter().filter_map(real) {
                let (a, b) = ((a - 2.0).max(at), (b + 2.0).min(long));
                if a > at {
                    o.push((mid(w[0], w[1], at / long), mid(w[0], w[1], a / long), 0));
                }
                o.push((mid(w[0], w[1], a / long), mid(w[0], w[1], b / long), if b - a > LONGEST { FERRY } else { BRIDGE }));
                at = b;
            }
            if at < long {
                o.push((mid(w[0], w[1], at / long), w[1], 0));
            }
        }
        o
    }
}
// Pieces over water that hang together are one crossing, however many bends it has and whichever paths meet on it: what is too long as a whole is
// no bridge anywhere
fn one_water(roads: &mut [Road]) {
    let key = |p: P| ((p.0 * 4.0).round() as i32, (p.1 * 4.0).round() as i32);
    let wet: Vec<usize> = (0..roads.len()).filter(|k| roads[*k].kind & (BRIDGE | FERRY) != 0).collect();
    let mut ends: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, k) in wet.iter().enumerate() {
        for p in [roads[*k].a, roads[*k].b] {
            ends.entry(key(p)).or_default().push(i);
        }
    }
    let mut seen = vec![false; wet.len()];
    for i in 0..wet.len() {
        let mut l = vec![i];
        let mut k = 0;
        if std::mem::replace(&mut seen[i], true) {
            continue;
        }
        while k < l.len() {
            let r = &roads[wet[l[k]]];
            for p in [r.a, r.b] {
                let (x, y) = key(p);
                for (dx, dy) in (-1..=1).flat_map(|x| (-1..=1).map(move |y| (x, y))) {
                    for j in ends.get(&(x + dx, y + dy)).into_iter().flatten() {
                        if !std::mem::replace(&mut seen[*j], true) {
                            l.push(*j);
                        }
                    }
                }
            }
            k += 1;
        }
        let long: f32 = l.iter().map(|j| { let r = &roads[wet[*j]]; let d = to(r.a, r.b); d.0.hypot(d.1) }).sum();
        let kind = if long > LONGEST || l.iter().any(|j| roads[wet[*j]].kind & FERRY != 0) { FERRY } else { BRIDGE };
        for j in l {
            let r = &mut roads[wet[j]];
            r.kind = r.kind & BETWEEN | kind;
        }
    }
}
// Every path, and for every place the ways that lead out of it, from its middle on, some kilometres far
// `door`: where one that leads that way begins
pub(super) fn lay(land: &Land, places: &[Place], links: &[Link], known: usize, there: &[Road], door: &dyn Fn(u32, P) -> P) -> (Vec<Road>, Vec<Vec<Vec<P>>>) {
    struct Piece { from: i32, load: f32, between: bool }
    let mut pieces: BTreeMap<(u32, u32), Piece> = BTreeMap::new();
    let mut at: BTreeMap<u32, P> = BTreeMap::new();
    let mut next: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut fixed: HashSet<u32> = HashSet::new();
    let side = |w: &[u32]| (w[0].min(w[1]), w[0].max(w[1]));
    let old: HashSet<(u32, u32)> = links[..known].iter().flat_map(|l| l.cells.windows(2).map(side)).collect();
    // where one of them joins a road that is there it does so on it
    for c in links[..known].iter().flat_map(|l| &l.cells) {
        let p = middle(*c as usize, R);
        if let Some(q) = there.iter().flat_map(|r| [r.a, r.b]).min_by(|a, b| far(*a, p).total_cmp(&far(*b, p))) {
            at.insert(*c, q);
            fixed.insert(*c);
        }
    }
    let links = &links[known..];
    for l in links {
        let between = places[l.a as usize].region != places[l.b as usize].region;
        for w in l.cells.windows(2).filter(|w| !old.contains(&side(w))) {
            let p = pieces.entry(side(w)).or_insert(Piece { from: l.from, load: 0.0, between: false });
            (p.from, p.load, p.between) = (p.from.min(l.from), p.load + l.load, p.between || between);
        }
        l.cells.iter().for_each(|c| { at.entry(*c).or_insert(middle(*c as usize, R)); });
        for (c, p, q) in [(l.cells[0], l.b, l.a), (l.cells[l.cells.len() - 1], l.a, l.b)] {
            at.insert(c, door(p, places[q as usize].at));
            fixed.insert(c);
        }
    }
    for (a, b) in pieces.keys() {
        next.entry(*a).or_default().push(*b);
        next.entry(*b).or_default().push(*a);
    }
    for _ in 0..3 {
        let old = at.clone();
        for (c, l) in next.iter().filter(|c| !fixed.contains(c.0)) {
            let p = old[c];
            let s = l.iter().map(|q| to(p, old[q])).fold((0.0, 0.0), |s, d| (s.0 + d.0, s.1 + d.1));
            let k = 0.5 / l.len() as f32;
            at.insert(*c, add(p, (s.0 * k, s.1 * k)));
        }
    }
    let moved: Vec<(u32, P)> = at.par_iter().filter(|c| !fixed.contains(c.0)).filter_map(|(c, p)| Some((*c, land.dry_near(*p, 9.0, 130.0)?))).collect();
    at.extend(moved);
    let keys: Vec<(u32, u32)> = pieces.keys().copied().collect();
    let lines: Vec<Vec<P>> = keys.par_iter().map(|(a, b)| land.walk(at[a], at[b])).collect();
    let mut roads: Vec<Road> = keys.par_iter().zip(&lines).map(|(k, l)| {
        let p = &pieces[k];
        land.cut(l).into_iter().map(|(a, b, kind)| Road { a, b, from: p.from, load: p.load, kind: kind | p.between as u32 * BETWEEN }).collect::<Vec<_>>()
    }).flatten().collect();
    one_water(&mut roads);
    let of: HashMap<(u32, u32), usize> = keys.iter().enumerate().map(|(i, k)| (*k, i)).collect();
    let mut out: Vec<Vec<Vec<P>>> = vec![vec![]; places.len()];
    let mut begun: HashSet<(u32, u32, u32)> = HashSet::new();
    for l in links {
        for (place, back) in [(l.b, false), (l.a, true)] {
            let cells: Vec<u32> = if back { l.cells.iter().rev().copied().collect() } else { l.cells.clone() };
            if cells.len() < 2 || !begun.insert((place, cells[0], cells[1])) {
                continue;
            }
            let mut way = vec![(0.0, 0.0)];
            for w in cells.windows(2).take(15) {
                let Some(l) = of.get(&side(w)).map(|k| &lines[*k]) else { break };
                let put = |q: &P| to(places[place as usize].at, *q);
                if w[0] < w[1] { way.extend(l[1..].iter().map(put)) } else { way.extend(l[..l.len() - 1].iter().rev().map(put)) }
            }
            out[place as usize].push(way);
        }
    }
    (roads, out)
}
