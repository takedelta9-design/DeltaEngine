// The lines of a city: streets, the railway, a river, the shore, and the pieces of land they enclose. A street is drawn from edge to edge of one
// piece and makes two of it, so nothing ever crosses anything without a crossing, and every piece is closed. Metres from the middle of the city.
use crate::people::keep::keep;
use std::collections::HashMap;

pub type P = (f32, f32);
pub fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}
pub fn plus(a: P, b: P, k: f32) -> P {
    (a.0 + b.0 * k, a.1 + b.1 * k)
}
pub fn dot(a: P, b: P) -> f32 {
    a.0 * b.0 + a.1 * b.1
}
pub fn turn(a: P, b: P) -> f32 {
    a.0 * b.1 - a.1 * b.0
}
pub fn long(a: P) -> f32 {
    a.0.hypot(a.1)
}
pub fn unit(a: P) -> P {
    let l = long(a).max(1e-6);
    (a.0 / l, a.1 / l)
}
pub fn off(a: P, b: P) -> f32 {
    long(sub(a, b))
}
// how far a place is from the piece of line between two others
pub fn beside(p: P, a: P, b: P) -> f32 {
    let d = sub(b, a);
    let t = (dot(sub(p, a), d) / dot(d, d).max(1e-9)).clamp(0.0, 1.0);
    off(p, plus(a, d, t))
}
// where two pieces of line meet: how far along each, 0..1
pub fn meets(a: P, b: P, c: P, d: P) -> Option<(f32, f32)> {
    let (r, s, q) = (sub(b, a), sub(d, c), sub(c, a));
    let k = r.0 as f64 * s.1 as f64 - r.1 as f64 * s.0 as f64;
    if k.abs() < 1e-7 {
        return None;
    }
    let t = (q.0 as f64 * s.1 as f64 - q.1 as f64 * s.0 as f64) / k;
    let u = (q.0 as f64 * r.1 as f64 - q.1 as f64 * r.0 as f64) / k;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t as f32, u as f32))
}
// twice the land inside, more than 0 if it runs from x towards z
pub fn area(l: &[P]) -> f32 {
    (0..l.len()).map(|i| turn(l[i], l[(i + 1) % l.len()])).sum::<f32>() * 0.5
}
pub fn middle(l: &[P]) -> P {
    let a = area(l);
    if a.abs() < 1e-3 {
        return l[0];
    }
    let o = l[0];
    let s = (0..l.len()).fold((0.0, 0.0), |s, i| { let (p, q) = (sub(l[i], o), sub(l[(i + 1) % l.len()], o)); let k = turn(p, q); (s.0 + (p.0 + q.0) * k, s.1 + (p.1 + q.1) * k) });
    (o.0 + s.0 / (6.0 * a), o.1 + s.1 / (6.0 * a))
}
pub fn inside(l: &[P], p: P) -> bool {
    let mut o = false;
    for i in 0..l.len() {
        let (a, b) = (l[i], l[(i + 1) % l.len()]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            o = !o;
        }
    }
    o
}
// The narrowest box round it that lies along one of its sides: the middle, which way, half its length and half its width (the longer first)
pub fn hull(l: &[P]) -> (P, P, P) {
    let mut best = (f32::MAX, ((0.0, 0.0), (1.0, 0.0), (0.0, 0.0)));
    for i in 0..l.len() {
        let d = sub(l[(i + 1) % l.len()], l[i]);
        if long(d) < 6.0 {
            continue;
        }
        let (u, v) = (unit(d), (-unit(d).1, unit(d).0));
        let (a, b) = l.iter().fold(((f32::MAX, f32::MAX), (f32::MIN, f32::MIN)), |(a, b), p| { let q = (dot(*p, u), dot(*p, v)); ((a.0.min(q.0), a.1.min(q.1)), (b.0.max(q.0), b.1.max(q.1))) });
        let (w, h) = (b.0 - a.0, b.1 - a.1);
        if w * h < best.0 * 0.995 {
            let m = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
            let c = (u.0 * m.0 + v.0 * m.1, u.1 * m.0 + v.1 * m.1);
            best = (w * h, if w >= h { (c, u, (w * 0.5, h * 0.5)) } else { (c, v, (h * 0.5, w * 0.5)) });
        }
    }
    best.1
}

// what runs there. Field: the edge of a piece of land that nothing runs along yet
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
#[repr(u8)]
pub enum Way { Field, Shore, River, Rail, Motorway, Avenue, Street, Lane }
// (the motorway goes over or under them, and is told on its own)
pub fn is_street(w: Way) -> bool {
    matches!(w, Way::Avenue | Way::Street | Way::Lane)
}
#[derive(Clone, Copy, Debug)]
pub struct Edge { pub way: Way, pub road: u32, pub since: i32 } // the year it was built, 0: only a line on the ground yet
#[derive(Clone, Default)]
pub struct Net {
    pub at: Vec<P>,
    pub edges: HashMap<(u32, u32), Edge>, // by its two ends, the smaller number first
    pub rings: Vec<Vec<u32>>,             // of every piece of land the places round it, from x towards z. One that was divided keeps the first part
    side: HashMap<(u32, u32), u32>,       // the piece that has this step in its ring
    next: Vec<Vec<u32>>,                  // the places an edge leads to
}
fn key(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}
impl crate::people::keep::Keep for Way {
    fn put(&self, o: &mut Vec<u8>) {
        o.push(*self as u8);
    }
    fn get(i: &mut &[u8]) -> Option<Self> {
        use Way::*;
        let x = u8::get(i)?;
        [Field, Shore, River, Rail, Motorway, Avenue, Street, Lane].into_iter().find(|v| *v as u8 == x)
    }
}
keep!(Edge { way, road, since });
keep!(Net { at, edges, rings, side, next });

// where a street begins or ends on the ring of a piece: at one of its places, or on the way from one to the next
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stop { At(usize), On(usize, f32) }

impl Net {
    pub fn of(ring: &[P], way: Way) -> Net {
        let mut n = Net { at: ring.to_vec(), ..Default::default() };
        let r: Vec<u32> = (0..ring.len() as u32).collect();
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            n.edges.insert(key(a, b), Edge { way, road: NONE, since: 0 });
            n.side.insert((a, b), 0);
            n.next.push(vec![r[(i + r.len() - 1) % r.len()], b]);
        }
        n.rings.push(r);
        n
    }
    pub fn line(&self, f: usize) -> Vec<P> {
        self.rings[f].iter().map(|i| self.at[*i as usize]).collect()
    }
    pub fn edge(&self, a: u32, b: u32) -> Edge {
        self.edges[&key(a, b)]
    }
    pub fn edge_mut(&mut self, a: u32, b: u32) -> &mut Edge {
        self.edges.get_mut(&key(a, b)).unwrap()
    }
    // every one in the same order each time
    pub fn all(&self) -> Vec<((u32, u32), Edge)> {
        let mut o: Vec<_> = self.edges.iter().map(|e| (*e.0, *e.1)).collect();
        o.sort_unstable_by_key(|e| e.0);
        o
    }
    // the piece on the other side of this step of its ring
    pub fn over(&self, a: u32, b: u32) -> Option<u32> {
        self.side.get(&(b, a)).copied()
    }
    // the places next to this one
    pub fn next_to(&self, a: u32) -> &[u32] {
        &self.next[a as usize]
    }
    // a new place on the way from a to b
    pub fn split(&mut self, a: u32, b: u32, p: P) -> u32 {
        let n = self.at.len() as u32;
        self.at.push(p);
        let e = self.edges.remove(&key(a, b)).unwrap();
        self.edges.insert(key(a, n), e);
        self.edges.insert(key(n, b), e);
        self.next.push(vec![a, b]);
        for (x, y) in [(a, b), (b, a)] {
            *self.next[x as usize].iter_mut().find(|q| **q == y).unwrap() = n;
        }
        for (x, y) in [(a, b), (b, a)] {
            if let Some(f) = self.side.remove(&(x, y)) {
                let r = &mut self.rings[f as usize];
                let i = r.iter().position(|q| *q == x).unwrap();
                r.insert(i + 1, n);
                self.side.insert((x, n), f);
                self.side.insert((n, y), f);
            }
        }
        n
    }
    pub fn stop(&self, f: usize, s: Stop) -> P {
        let r = &self.rings[f];
        let q = |i: usize| self.at[r[i % r.len()] as usize];
        match s { Stop::At(i) => q(i), Stop::On(i, t) => plus(q(i), sub(q(i + 1), q(i)), t) }
    }
    // Is this way from one stop to another clear: it leaves and arrives not too close along what is there, and touches nothing between
    pub fn clear(&self, f: usize, a: Stop, mid: &[P], b: Stop, sharp: f32) -> bool {
        let r = self.line(f);
        let n = r.len();
        let mut l = vec![self.stop(f, a)];
        l.extend(mid);
        l.push(self.stop(f, b));
        if l.windows(2).any(|w| off(w[0], w[1]) < 1.0) {
            return false;
        }
        for (s, from, to) in [(a, l[0], l[1]), (b, l[l.len() - 1], l[l.len() - 2])] {
            let (before, after) = match s { Stop::At(i) => (r[(i + n - 1) % n], r[(i + 1) % n]), Stop::On(i, _) => (r[i], r[(i + 1) % n]) };
            let d = unit(sub(to, from));
            let (u, v) = (unit(sub(after, from)), unit(sub(before, from)));
            // between the two sides, seen from the inside
            let whole = turn(u, v).atan2(dot(u, v)).rem_euclid(std::f32::consts::TAU);
            let here = turn(u, d).atan2(dot(u, d)).rem_euclid(std::f32::consts::TAU);
            if here < sharp || here > whole - sharp {
                return false;
            }
        }
        for (k, w) in l.windows(2).enumerate() {
            for i in 0..n {
                let ends = |s: Stop| match s { Stop::At(j) => i == j || (i + 1) % n == j, Stop::On(j, _) => i == j };
                if (k == 0 && ends(a)) || (k == l.len() - 2 && ends(b)) {
                    continue;
                }
                if meets(w[0], w[1], r[i], r[(i + 1) % n]).is_some() {
                    return false;
                }
            }
        }
        // nor itself
        for i in 0..l.len() - 1 {
            for j in i + 2..l.len() - 1 {
                if meets(l[i], l[i + 1], l[j], l[j + 1]).is_some() {
                    return false;
                }
            }
        }
        mid.iter().all(|p| inside(&r, *p))
    }
    // The way becomes a street, and what lies on its other side a piece of its own: which one, or nothing if it is not clear
    pub fn cut(&mut self, f: usize, a: Stop, mid: &[P], b: Stop, sharp: f32, e: Edge) -> Option<usize> {
        if a == b || !self.clear(f, a, mid, b, sharp) {
            return None;
        }
        let (pa, pb) = (self.stop(f, a), self.stop(f, b));
        let step = |s: &Net, x: Stop| { let r = &s.rings[f]; match x { Stop::At(i) => (r[i], NONE), Stop::On(i, _) => (r[i], r[(i + 1) % r.len()]) } };
        let ((a0, a1), (b0, b1)) = (step(self, a), step(self, b));
        // (both on the same step: the second lies on what is left of it)
        let u = if a1 == NONE { a0 } else { self.split(a0, a1, pa) };
        let v = if b1 == NONE { b0 } else if self.edges.contains_key(&key(b0, b1)) { self.split(b0, b1, pb) } else {
            let on = |x: u32, y: u32| beside(pb, self.at[x as usize], self.at[y as usize]);
            if on(b0, u) <= on(u, b1) { self.split(b0, u, pb) } else { self.split(u, b1, pb) }
        };
        let first = self.at.len() as u32;
        self.at.extend(mid);
        let way: Vec<u32> = std::iter::once(u).chain(first..first + mid.len() as u32).chain([v]).collect();
        let r = self.rings[f].clone();
        let (i, j) = (r.iter().position(|q| *q == u).unwrap(), r.iter().position(|q| *q == v).unwrap());
        let along = |from: usize, to: usize| { let mut o = vec![]; let mut k = from; while k != to { o.push(r[k]); k = (k + 1) % r.len(); } o };
        // from v on round to u and back along the way; from u on round to v, and back the other way
        let mut one = along(j, i);
        one.extend(&way[..way.len() - 1]);
        let mut two = along(i, j);
        two.extend(way[1..].iter().rev());
        let new = self.rings.len();
        self.next.resize(self.at.len(), vec![]);
        for w in way.windows(2) {
            self.edges.insert(key(w[0], w[1]), e);
            self.next[w[0] as usize].push(w[1]);
            self.next[w[1] as usize].push(w[0]);
        }
        for (k, ring) in [(f, &one), (new, &two)] {
            for i in 0..ring.len() {
                self.side.insert((ring[i], ring[(i + 1) % ring.len()]), k as u32);
            }
        }
        self.rings[f] = one;
        self.rings.push(two);
        Some(new)
    }
    // the first thing a line from a stop of a piece runs into: how far, and where on the ring
    pub fn hits(&self, f: usize, from: P, to: P, not: &[usize]) -> Option<(f32, Stop)> {
        let r = self.line(f);
        (0..r.len()).filter(|i| !not.contains(i)).filter_map(|i| meets(from, to, r[i], r[(i + 1) % r.len()]).map(|(t, u)| (t, Stop::On(i, u)))).min_by(|a, b| a.0.total_cmp(&b.0))
    }
    // a stop close to a place that is there already is that place
    pub fn snap(&self, f: usize, s: Stop, near: f32) -> Stop {
        let Stop::On(i, t) = s else { return s };
        let r = self.line(f);
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        let l = off(a, b);
        if t * l < near && t <= 0.5 { Stop::At(i) } else if (1.0 - t) * l < near { Stop::At((i + 1) % r.len()) } else { s }
    }
    // the place where a line comes over what is there: one close by, or a new one on that edge
    fn place(&mut self, p: P, near: f32) -> u32 {
        let (mut best, mut on) = (f32::MAX, (0, 0));
        for e in self.edges.keys() {
            let d = beside(p, self.at[e.0 as usize], self.at[e.1 as usize]);
            if d < best - 1e-4 || d < best + 1e-4 && *e < on {
                (best, on) = (d.min(best), *e);
            }
        }
        let (a, b) = (off(p, self.at[on.0 as usize]), off(p, self.at[on.1 as usize]));
        if a.min(b) < near { if a <= b { on.0 } else { on.1 } } else { self.split(on.0, on.1, p) }
    }
    // A long line over everything that is there: a road, the railway, the bank of a river. It is laid from one crossing to the next, wherever it can
    // be; what hangs loose at its ends is left out. From where to where it lies
    pub fn lay(&mut self, line: &[P], sharp: f32, near: f32, e: Edge) -> Vec<(u32, u32)> {
        let mut over: Vec<(f32, P)> = vec![];
        for (k, w) in line.windows(2).enumerate() {
            for (a, b) in self.edges.keys() {
                if let Some((t, _)) = meets(w[0], w[1], self.at[*a as usize], self.at[*b as usize]) {
                    over.push((k as f32 + t, plus(w[0], sub(w[1], w[0]), t)));
                }
            }
        }
        over.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.0.total_cmp(&b.1.0)));
        let stops: Vec<(f32, u32)> = over.into_iter().map(|(t, p)| (t, self.place(p, near))).collect();
        let mut o = vec![];
        for s in stops.windows(2).filter(|s| s[0].1 != s[1].1) {
            let ((t, a), (u, b)) = (s[0], s[1]);
            let (pa, pb) = (self.at[a as usize], self.at[b as usize]);
            let mid: Vec<P> = (t.floor() as usize + 1..=u.floor() as usize).map(|k| line[k.min(line.len() - 1)]).filter(|p| off(*p, pa) > near && off(*p, pb) > near).collect();
            let to = *mid.first().unwrap_or(&pb);
            let probe = plus(pa, unit(sub(to, pa)), 0.7);
            let Some(f) = (0..self.rings.len()).find(|f| self.rings[*f].contains(&a) && self.rings[*f].contains(&b) && inside(&self.line(*f), probe)) else { continue };
            let i = |q: u32| Stop::At(self.rings[f].iter().position(|x| *x == q).unwrap());
            let (i, j) = (i(a), i(b));
            if self.cut(f, i, &mid, j, sharp, e).is_some() {
                o.push((a, b));
            }
        }
        o
    }
    // Where a long line went over crossings that were there already it has bends it should not have: they are moved onto it, where nothing is in the way
    pub fn straighten(&mut self, way: Way, line: &[P]) {
        let mut l: Vec<u32> = self.edges.iter().filter(|e| e.1.way == way).flat_map(|e| [e.0.0, e.0.1]).collect();
        l.sort_unstable();
        l.dedup();
        for i in l {
            let p = self.at[i as usize];
            let on = |w: &[P]| { let d = sub(w[1], w[0]); plus(w[0], d, (dot(sub(p, w[0]), d) / dot(d, d).max(1e-6)).clamp(0.0, 1.0)) };
            let q = line.windows(2).map(on).min_by(|a, b| off(p, *a).total_cmp(&off(p, *b))).unwrap();
            // (not the shore, and not the bank of a river)
            if off(p, q) < 1.5 || self.next[i as usize].iter().any(|j| matches!(self.edge(i, *j).way, Way::Shore | Way::River | Way::Field)) {
                continue;
            }
            self.at[i as usize] = q;
            let mut near: Vec<u32> = self.next[i as usize].iter().flat_map(|j| [self.side.get(&(i, *j)), self.side.get(&(*j, i))]).flatten().copied().collect();
            near.sort_unstable();
            near.dedup();
            if near.iter().any(|f| !self.simple(*f as usize)) {
                self.at[i as usize] = p;
            }
        }
    }
    fn simple(&self, f: usize) -> bool {
        let l = self.line(f);
        let n = l.len();
        area(&l) > 0.0 && (0..n).all(|i| (i + 2..n).all(|j| (j + 1) % n == i || meets(l[i], l[(i + 1) % n], l[j], l[(j + 1) % n]).is_none()))
    }
    // what is wrong with it: for the tests
    pub fn faults(&self) -> Vec<String> {
        let mut o = vec![];
        for (f, r) in self.rings.iter().enumerate() {
            let l = self.line(f);
            if area(&l) <= 0.0 {
                o.push(format!("piece {f} is inside out"));
            }
            for i in 0..r.len() {
                let (a, b) = (r[i], r[(i + 1) % r.len()]);
                if !self.edges.contains_key(&key(a, b)) || self.side.get(&(a, b)) != Some(&(f as u32)) {
                    o.push(format!("piece {f} has a side nobody knows"));
                }
                for j in i + 2..r.len() {
                    if (j + 1) % r.len() != i && meets(l[i], l[(i + 1) % l.len()], l[j], l[(j + 1) % l.len()]).is_some() {
                        o.push(format!("piece {f} crosses itself"));
                    }
                }
            }
        }
        o
    }
}
pub const NONE: u32 = u32::MAX;
