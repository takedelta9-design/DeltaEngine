// What the land makes of a city before there is one: where it can grow, where the river cuts it, where the roads lead out, how the railway and the
// motorway will have to pass one day, and into which quarters all that divides it. Nothing of it is built yet: it only lies in the ground.
use super::grown::*;
use super::net::*;
use crate::beasts::Dice;
use crate::people::Land;
use rayon::prelude::*;
use std::f32::consts::{PI, TAU};

pub const M: usize = 512; // the ground in squares of 10 m
const G: f32 = 10.0;
pub const WIDE: f32 = 2_400.0; // how far the city can reach
pub const OLD: f32 = 250.0; // and the old town

// what the ground is like. GOOD, a river or a brook, the sea or a lake, too steep; and how steep, in hundredths
#[derive(Clone, Default)]
pub struct Ground {
    pub kind: Vec<u8>,
    pub tilt: Vec<u8>,
}
crate::people::keep::keep!(Ground { kind, tilt });
pub const GOOD: u8 = 0;
pub const BROOK: u8 = 1;
pub const SEA: u8 = 2;
pub const STEEP: u8 = 3;
impl Ground {
    pub fn read(land: &Land, at: P) -> Ground {
        let l: Vec<(u8, u8)> = (0..M * M).into_par_iter().map(|i| {
            let p = ((i % M) as f32 * G + G * 0.5 - M as f32 * G * 0.5, (i / M) as f32 * G + G * 0.5 - M as f32 * G * 0.5);
            let q = plus(at, p, 1.0);
            let (s, steep) = (land.spot_at(q), land.steep_at(q));
            let kind = if s.bank < 2.0 { BROOK } else if s.wet() || s.h < 0.8 { SEA } else if steep > 0.24 { STEEP } else { GOOD };
            (kind, (steep * 100.0).min(255.0) as u8)
        }).collect();
        Ground { kind: l.iter().map(|x| x.0).collect(), tilt: l.iter().map(|x| x.1).collect() }
    }
    fn at(p: P) -> Option<usize> {
        let c = |v: f32| (v / G + M as f32 * 0.5).floor();
        let (x, y) = (c(p.0), c(p.1));
        ((0.0..M as f32).contains(&x) && (0.0..M as f32).contains(&y)).then_some(y as usize * M + x as usize)
    }
    pub fn kind(&self, p: P) -> u8 {
        Self::at(p).map_or(SEA, |i| self.kind[i])
    }
    pub fn tilt(&self, p: P) -> f32 {
        Self::at(p).map_or(1.0, |i| self.tilt[i] as f32 / 100.0)
    }
    // how bad it is to build a street there, 0: not at all
    pub fn hard(&self, a: P, b: P) -> f32 {
        let n = (off(a, b) / 12.0).ceil().max(1.0) as usize;
        (0..=n).map(|i| { let p = plus(a, sub(b, a), i as f32 / n as f32); match self.kind(p) { GOOD => (self.tilt(p) - 0.06).max(0.0) * 3.0, BROOK => 1.0, SEA => 6.0, _ => 2.0 } }).sum::<f32>() / (n + 1) as f32
    }
    // the same for squares of 64 m
    fn coarse(&self) -> Vec<f32> {
        (0..B * B).map(|i| { let p = square(i); self.hard(plus(p, (-26.0, -26.0), 1.0), plus(p, (26.0, 26.0), 1.0)) * 0.5 + self.hard(plus(p, (-26.0, 26.0), 1.0), plus(p, (26.0, -26.0), 1.0)) * 0.5 }).collect()
    }
    // the share of the ground inside that is good, a river, the sea, steep; and how steep it is in the middle
    pub fn share(&self, l: &[P]) -> ([f32; 4], f32) {
        let (a, b) = l.iter().fold(((f32::MAX, f32::MAX), (f32::MIN, f32::MIN)), |(a, b), p| ((a.0.min(p.0), a.1.min(p.1)), (b.0.max(p.0), b.1.max(p.1))));
        let step = ((b.0 - a.0).max(b.1 - a.1) / 24.0).max(5.0);
        let (mut o, mut tilt, mut n) = ([0.0; 4], 0.0, 0.0);
        let mut y = a.1 + step * 0.5;
        while y < b.1 {
            let mut x = a.0 + step * 0.5;
            while x < b.0 {
                if inside(l, (x, y)) {
                    o[self.kind((x, y)) as usize] += 1.0;
                    tilt += self.tilt((x, y));
                    n += 1.0;
                }
                x += step;
            }
            y += step;
        }
        (o.map(|k| k / f32::max(n, 1.0)), tilt / f32::max(n, 1.0))
    }
}

// The ways that cost least from one place to all others, for what cannot turn sharply: over squares of 64 m, in sixteen directions
const B: usize = 80;
const STEPS: [(i32, i32); 16] = [(1, 0), (2, 1), (1, 1), (1, 2), (0, 1), (-1, 2), (-1, 1), (-2, 1), (-1, 0), (-2, -1), (-1, -1), (-1, -2), (0, -1), (1, -2), (1, -1), (2, -1)];
fn square(i: usize) -> P {
    ((i % B) as f32 * 64.0 - 2528.0, (i / B) as f32 * 64.0 - 2528.0)
}
fn square_of(p: P) -> usize {
    let c = |v: f32| ((v / 64.0 + B as f32 * 0.5).floor().max(0.0) as usize).min(B - 1);
    c(p.1) * B + c(p.0)
}
struct Course { sum: Vec<f32>, from: Vec<u32> }
// `cost`: of a metre there. `turns`: what each turn by a sixteenth costs. `side`: it comes from over there
fn course(cost: &[f32], turns: f32, a: P, side: Option<P>) -> Course {
    let way = |h: usize| unit((STEPS[h].0 as f32, STEPS[h].1 as f32));
    let mut c = Course { sum: vec![f32::MAX; B * B * 16], from: vec![NONE; B * B * 16] };
    let mut todo = std::collections::BinaryHeap::new();
    for h in (0..16).filter(|h| side.is_none_or(|s| dot(way(*h), s) < -0.6)) {
        let i = square_of(a) * 16 + h;
        c.sum[i] = 0.0;
        todo.push((std::cmp::Reverse(0u32), i as u32));
    }
    while let Some((std::cmp::Reverse(s), i)) = todo.pop() {
        let (at, h) = (i as usize / 16, i as usize % 16);
        let sum = f32::from_bits(s);
        if sum > c.sum[i as usize] {
            continue;
        }
        for t in [0, 1, 15] {
            let k = (h + t) % 16;
            let (x, y) = ((at % B) as i32 + STEPS[k].0, (at / B) as i32 + STEPS[k].1);
            if x < 0 || y < 0 || x >= B as i32 || y >= B as i32 {
                continue;
            }
            let to = y as usize * B + x as usize;
            let n = sum + off(square(at), square(to)) * (cost[at] + cost[to]) * 0.5 + if t == 0 { 0.0 } else { turns };
            let j = to * 16 + k;
            if n < c.sum[j] {
                (c.sum[j], c.from[j]) = (n, i);
                todo.push((std::cmp::Reverse(n.to_bits()), j as u32));
            }
        }
    }
    c
}
impl Course {
    // what it costs to there, and the way; `side`: it goes on that way
    fn to(&self, b: P, side: Option<P>) -> Option<(f32, Vec<P>)> {
        let way = |h: usize| unit((STEPS[h].0 as f32, STEPS[h].1 as f32));
        let at = square_of(b) * 16;
        let h = (0..16).filter(|h| side.is_none_or(|s| dot(way(*h), s) > 0.6)).min_by(|x, y| self.sum[at + x].total_cmp(&self.sum[at + y]))?;
        let mut i = (at + h) as u32;
        let sum = self.sum[i as usize];
        if sum == f32::MAX {
            return None;
        }
        let mut l = vec![];
        while i != NONE {
            l.push(square(i as usize / 16));
            i = self.from[i as usize];
        }
        l.reverse();
        l.dedup();
        (l.len() > 2).then_some((sum, l))
    }
}
// The edge of what can be built on, all in one piece round the middle. A river is no edge, one can cross it
fn rim(g: &Ground, seed: u32) -> Vec<P> {
    const C: usize = M / 2; // squares of 20 m
    let at = |x: usize, y: usize| ((x as f32 + 0.5) * 20.0 - 2560.0, (y as f32 + 0.5) * 20.0 - 2560.0);
    let reach = |p: P| { let a = p.1.atan2(p.0); WIDE * (0.95 + 0.05 * ((a * 3.0 + seed as f32).sin() + (a * 5.0 + seed as f32 * 1.7).sin()) * 0.5) };
    let good = |x: usize, y: usize| { let k = |i: usize, j: usize| g.kind[(y * 2 + j) * M + x * 2 + i]; (0..4).filter(|i| k(i % 2, i / 2) <= BROOK).count() >= 3 };
    let mut ok: Vec<bool> = (0..C * C).map(|i| { let (x, y) = (i % C, i / C); x > 1 && y > 1 && x < C - 2 && y < C - 2 && long(at(x, y)) < reach(at(x, y)) && good(x, y) }).collect();
    let near = |ok: &[bool], i: usize, r: i32| { let (x, y) = ((i % C) as i32, (i / C) as i32); let mut n = 0; for b in -r..=r { for a in -r..=r { let (u, v) = (x + a, y + b); n += (u >= 0 && v >= 0 && u < C as i32 && v < C as i32 && ok[v as usize * C + u as usize]) as usize; } } n };
    // small holes are closed, thin tongues cut off
    for (r, least) in [(2, 15), (3, 25), (2, 13)] {
        ok = (0..C * C).map(|i| near(&ok, i, r) >= least).collect();
    }
    // what hangs together with the middle
    let start = (0..C * C).filter(|i| ok[*i]).min_by(|a, b| long(at(a % C, a / C)).total_cmp(&long(at(b % C, b / C)))).unwrap_or(C * C / 2 + C / 2);
    let fill = |from: usize, ok: &dyn Fn(usize) -> bool| { let mut seen = vec![false; C * C]; let mut todo = vec![from]; seen[from] = true; while let Some(i) = todo.pop() { let (x, y) = (i % C, i / C); for (a, b) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] { let (u, v) = (x as i32 + a, y as i32 + b); if u >= 0 && v >= 0 && u < C as i32 && v < C as i32 { let j = v as usize * C + u as usize; if !seen[j] && ok(j) { seen[j] = true; todo.push(j); } } } } seen };
    let own = fill(start, &|i| ok[i]);
    let out = fill(0, &|i| !own[i]);
    let mut own: Vec<bool> = out.iter().map(|o| !o).collect();
    // no two squares that touch only at a corner
    loop {
        let mut n = 0;
        for y in 0..C - 1 {
            for x in 0..C - 1 {
                let i = y * C + x;
                if own[i] == own[i + C + 1] && own[i + 1] == own[i + C] && own[i] != own[i + 1] {
                    (own[i], own[i + 1]) = (true, true);
                    n += 1;
                }
            }
        }
        if n == 0 {
            break;
        }
    }
    // along its edge, from x towards z round it
    let is = |x: i32, y: i32| x >= 0 && y >= 0 && x < C as i32 && y < C as i32 && own[y as usize * C + x as usize];
    let mut next: std::collections::BTreeMap<(i32, i32), (i32, i32)> = Default::default();
    for y in 0..C as i32 {
        for x in 0..C as i32 {
            if is(x, y) {
                if !is(x, y - 1) { next.insert((x, y), (x + 1, y)); }
                if !is(x + 1, y) { next.insert((x + 1, y), (x + 1, y + 1)); }
                if !is(x, y + 1) { next.insert((x + 1, y + 1), (x, y + 1)); }
                if !is(x - 1, y) { next.insert((x, y + 1), (x, y)); }
            }
        }
    }
    let mut best: Vec<P> = vec![];
    while let Some((first, _)) = next.iter().next().map(|x| (*x.0, *x.1)) {
        let (mut l, mut p) = (vec![], first);
        while let Some(q) = next.remove(&p) {
            l.push((p.0 as f32 * 20.0 - 2560.0, p.1 as f32 * 20.0 - 2560.0));
            p = q;
        }
        if l.len() > best.len() {
            best = l;
        }
    }
    smooth(&mut best, 3, true);
    thin(&best, 7.0, true)
}
pub fn smooth(l: &mut Vec<P>, times: usize, round: bool) {
    for _ in 0..times {
        let n = l.len();
        let q = l.clone();
        for i in 0..n {
            if round || i > 0 && i + 1 < n {
                let (a, b, c) = (q[(i + n - 1) % n], q[i], q[(i + 1) % n]);
                l[i] = ((a.0 + 2.0 * b.0 + c.0) * 0.25, (a.1 + 2.0 * b.1 + c.1) * 0.25);
            }
        }
    }
}
// fewer places, none of those left out farther than so many metres from the line
pub fn thin(l: &[P], by: f32, round: bool) -> Vec<P> {
    fn go(l: &[P], by: f32, o: &mut Vec<P>) {
        let (a, b) = (l[0], l[l.len() - 1]);
        let (k, d) = (1..l.len() - 1).map(|k| (k, beside(l[k], a, b))).fold((0, 0.0), |m, x| if x.1 > m.1 { x } else { m });
        if d > by {
            go(&l[..=k], by, o);
            go(&l[k..], by, o);
        } else {
            o.push(a);
        }
    }
    let mut o = vec![];
    if round {
        let h = l.len() / 2;
        go(&l[..=h], by, &mut o);
        let mut rest = l[h..].to_vec();
        rest.push(l[0]);
        go(&rest, by, &mut o);
    } else {
        go(l, by, &mut o);
        o.push(l[l.len() - 1]);
    }
    o
}
// every so many metres one
pub fn paced(l: &[P], step: f32) -> Vec<P> {
    let mut o = vec![l[0]];
    let mut left = step;
    for w in l.windows(2) {
        let (d, mut at) = (off(w[0], w[1]), 0.0);
        while d - at >= left {
            at += left;
            left = step;
            o.push(plus(w[0], sub(w[1], w[0]), at / d));
        }
        left -= d - at;
    }
    if off(o[o.len() - 1], l[l.len() - 1]) > step * 0.4 {
        o.push(l[l.len() - 1]);
    }
    o
}
// The river that matters most: the widest one near the middle, down it and up it as far as the city can reach. Its middle, and half its width there
fn river(land: &Land, at: P, g: &Ground) -> Option<Vec<(P, f32)>> {
    let look = |p: P| land.river_at(plus(at, p, 1.0)).map(|r| (plus(p, (r.mid[0], r.mid[1]), 1.0), r.half, (r.way[0], r.way[1])));
    let mid = |p: P| { let mut o = look(p)?; for _ in 0..3 { o = look(o.0)?; } Some(o) };
    let mut best: Option<(f32, (P, f32, P))> = None;
    for y in (0..M).step_by(3) {
        for x in (0..M).step_by(3) {
            let p = ((x as f32 + 0.5) * G - 2560.0, (y as f32 + 0.5) * G - 2560.0);
            if g.kind[y * M + x] == BROOK && long(p) < 1700.0 {
                if let Some(r) = mid(p).filter(|r| r.1 > 3.2) {
                    let s = (r.1 / 12.0).min(1.6) - long(p) / 1500.0;
                    if best.is_none_or(|b| s > b.0) {
                        best = Some((s, r));
                    }
                }
            }
        }
    }
    let (_, start) = best?;
    let mut o = vec![(start.0, start.1)];
    for down in [1.0, -1.0] {
        let mut l = vec![];
        let (mut p, mut d) = (start.0, start.2);
        d = (d.0 * down, d.1 * down);
        for _ in 0..500 {
            let Some(q) = mid(plus(p, d, 14.0)) else { break };
            let on = unit(sub(q.0, p));
            if off(q.0, p) < 4.0 || off(q.0, p) > 34.0 || dot(on, d) < 0.2 {
                break;
            }
            (p, d) = (q.0, { let w = (q.2.0 * down, q.2.1 * down); if dot(w, on) > 0.0 { unit(plus(w, on, 1.0)) } else { on } });
            l.push((p, q.1));
            if long(p) > WIDE + 180.0 || g.kind(p) == SEA {
                break;
            }
        }
        if down > 0.0 { o.extend(l) } else { l.reverse(); l.extend(o); o = l; }
    }
    (o.len() > 20).then_some(o)
}
fn bank(l: &[(P, f32)], side: f32) -> Vec<P> {
    let n = l.len();
    (0..n).map(|i| {
        let d = unit(sub(l[(i + 1).min(n - 1)].0, l[i.max(1) - 1].0));
        plus(l[i].0, (-d.1, d.0), side * (l[i].1 + 6.0))
    }).collect()
}

impl Town {
    // before anybody has come
    pub fn found(land: &Land, at: P, seed: u32, name: &str) -> Town {
        let g = Ground::read(land, at);
        let ring = rim(&g, seed);
        let mut net = Net::of(&ring, Way::Field);
        for i in 0..ring.len() as u32 {
            let j = (i + 1) % ring.len() as u32;
            let (a, b) = (net.at[i as usize], net.at[j as usize]);
            let out = unit(sub(b, a));
            let wet = (1..=5).any(|k| g.kind(plus(plus(a, sub(b, a), 0.5), (out.1, -out.0), k as f32 * 12.0)) == SEA);
            if wet {
                net.edge_mut(i, j).way = Way::Shore;
            }
        }
        let mut t = Town { at, seed, name: name.into(), ground: g, net, ..Default::default() };
        let mut water: Vec<(P, f32)> = vec![];
        if let Some(r) = river(land, at, &t.ground) {
            // smoother each time until both banks can be drawn without a knot
            for times in [2, 6, 14, 30] {
                let mut l: Vec<P> = r.iter().map(|x| x.0).collect();
                let mut w: Vec<P> = r.iter().map(|x| (x.1, 0.0)).collect();
                smooth(&mut l, times, false);
                smooth(&mut w, 20, false);
                let l: Vec<(P, f32)> = l.into_iter().zip(w).step_by(3).map(|(p, w)| (p, w.0)).collect();
                let mut n = t.net.clone();
                let e = Edge { way: Way::River, road: NONE, since: 0 };
                let cuts = [1.0, -1.0].map(|s| n.lay(&bank(&l, s), 0.25, 6.0, e).len());
                // the strip between them is the river
                let strips: Vec<usize> = (0..n.rings.len()).filter(|f| { let r = n.line(*f); let wet = l.iter().filter(|q| inside(&r, q.0)).count(); wet > 0 && area(&r) < 1.6 * (wet as f32 + 3.0) * 42.0 * 2.0 * (l.iter().map(|q| q.1).fold(0.0, f32::max) + 8.0) }).collect();
                let caught = l.iter().filter(|q| strips.iter().any(|f| inside(&n.line(*f), q.0))).count();
                let all = l.iter().filter(|q| inside(&ring, q.0)).count();
                if cuts.iter().all(|c| *c > 0) && caught * 10 >= all * 9 {
                    t.net = n;
                    t.sync();
                    strips.into_iter().for_each(|f| t.pieces[f].is = Use::Water);
                    water = l;
                    break;
                }
            }
        }
        t.sync();
        t.water = water;
        let lines = t.roads_out(land);
        t.old_villages(land, &lines);
        t.country_roads();
        t.railway(land);
        t.quarters(&lines);
        t
    }
    fn dice(&self, what: u64) -> Dice {
        Dice::new(self.seed as u64 ^ 0xc17_0000 ^ what, what << 7)
    }
    // the way over the water that is the shortest, near to where a line meets it: from which bank to which
    fn ford(&self, a: P, b: P) -> Option<(usize, P, P)> {
        let l = &self.water;
        let (k, t) = l.windows(2).enumerate().filter_map(|(k, w)| meets(a, b, w[0].0, w[1].0).map(|m| (k, m.0))).min_by(|x, y| x.1.total_cmp(&y.1))?;
        let _ = t;
        let d = unit(sub(l[k + 1].0, l[k].0));
        let mut n = (-d.1, d.0);
        if dot(n, sub(b, a)) < 0.0 {
            n = (-n.0, -n.1);
        }
        let w = l[k].1 + 22.0;
        let m = plus(l[k].0, sub(l[k + 1].0, l[k].0), 0.5);
        Some((k, plus(m, n, -w), plus(m, n, w)))
    }
    // from a place in a direction as the land allows, as far as the land goes
    fn out(&self, from: P, to: f32, d: &mut Dice) -> Vec<P> {
        let (mut l, mut p, mut a) = (vec![from], from, to);
        let mut bend = 0.0;
        let step = 62.0;
        for _ in 0..70 {
            bend = bend * 0.7 + (d.f() - 0.5) * 0.10;
            let want = a + bend + wrapped(to - a) * 0.35;
            let cost = |b: f32| { let q = plus(p, (b.cos(), b.sin()), step); let r = plus(p, (b.cos(), b.sin()), step * 2.2); self.ground.hard(plus(p, (b.cos(), b.sin()), 8.0), q) * 2.0 + self.ground.hard(q, r) + wrapped(b - want).abs() * 0.9 + wrapped(b - to).abs() * 0.25 };
            let b = (-6..=6).map(|k| want + k as f32 * 0.11).min_by(|x, y| cost(*x).total_cmp(&cost(*y))).unwrap();
            let q = plus(p, (b.cos(), b.sin()), step);
            if let Some((_, u, v)) = self.ford(p, plus(p, (b.cos(), b.sin()), step + 30.0)) {
                if off(p, u) > 12.0 {
                    l.push(u);
                }
                l.push(v);
                (p, a) = (v, { let n = sub(v, u); n.1.atan2(n.0) });
                a += wrapped(to - a).clamp(-0.7, 0.7);
                continue;
            }
            l.push(q);
            (p, a) = (q, b);
            if long(p) > WIDE + 150.0 {
                break;
            }
        }
        l
    }
    // Where the roads lead out, the market where they meet, and the roads that will go round it
    // Gives each of them back, from the market outwards, and what a metre along it counts: less where much lies at its end
    fn roads_out(&mut self, land: &Land) -> Vec<(f32, Vec<P>)> {
        let mut d = self.dice(1);
        // what is worth going to, all around: land others can live on
        let worth: Vec<f32> = self.worth(land).into_iter().map(|w| w + 0.25 * d.f()).collect();
        let far = |a: f32| (1..=16).take_while(|k| { let p = (a.cos() * *k as f32 * 100.0, a.sin() * *k as f32 * 100.0); matches!(self.ground.kind(p), GOOD | BROOK) }).count() as f32 / 16.0;
        let mut ways: Vec<f32> = vec![];
        let many = 6 + d.below(2);
        // where there is a river people crossed it here before there was a town: that road is the first
        if let Some(q) = self.water.iter().map(|w| w.0).min_by(|a, b| long(*a).total_cmp(&long(*b))).filter(|q| long(*q) < 900.0) {
            let u = unit(q);
            if (3..12).filter(|k| self.ground.kind(plus(q, u, *k as f32 * 50.0)) == GOOD).count() >= 6 {
                ways.push(u.1.atan2(u.0));
            }
        }
        while ways.len() < many {
            let s = |k: usize| { let a = k as f32 / 48.0 * TAU; (worth[k] + worth[(k + 1) % 48] * 0.5 + worth[(k + 47) % 48] * 0.5) * 0.5 + far(a) * 1.2 };
            let Some(k) = (0..48).filter(|k| { let a = *k as f32 / 48.0 * TAU; far(a) > 0.34 && ways.iter().all(|w| wrapped(a - w).abs() > 0.74) }).max_by(|a, b| s(*a).total_cmp(&s(*b))) else { break };
            ways.push(k as f32 / 48.0 * TAU + (d.f() - 0.5) * 0.2);
        }
        ways.sort_by(f32::total_cmp);
        if ways.is_empty() {
            ways.push(0.0);
        }
        // the two that lie most opposite of each other are one road through the middle; if the land does not let that through, two others
        let mut pairs: Vec<(usize, usize)> = (0..ways.len()).flat_map(|i| (0..i).map(move |j| (i, j))).collect();
        pairs.sort_by(|a, b| wrapped(ways[b.0] - ways[b.1]).abs().total_cmp(&wrapped(ways[a.0] - ways[a.1]).abs()));
        if pairs.is_empty() {
            pairs.push((0, 0));
        }
        let e = |road: u32, way: Way| Edge { way, road, since: 0 };
        let main = self.road(Way::Avenue, 0);
        let (half, deep) = (30.0 + d.f() * 12.0, 21.0 + d.f() * 8.0);
        let skew = 0.8 + 0.4 * d.f();
        let mut found = None;
        for k in 0..30 {
            let (one, two) = pairs[k / 3 % pairs.len()];
            let to = if one == two { ways[one] + PI } else { ways[two] };
            let u = unit((ways[one].cos() - to.cos(), ways[one].sin() - to.sin()));
            let v = (-u.1, u.0);
            let (a, b) = (plus((u.0 * -half, u.1 * -half), v, -deep), plus((u.0 * half, u.1 * half), v, -deep * skew));
            let mut line = self.out(a, to, &mut d);
            let on = self.out(b, ways[one], &mut d);
            let lines = vec![line.clone(), on.clone()];
            line.reverse();
            line.extend(on);
            let mut n = self.net.clone();
            n.lay(&eased(&line), 0.3, 12.0, e(main, Way::Avenue));
            let near = |p: P| n.all().iter().filter(|x| x.1.road == main).map(|x| beside(p, n.at[x.0.0 as usize], n.at[x.0.1 as usize])).fold(f32::MAX, f32::min);
            if near(a).max(near(b)) < 12.0 {
                self.net = n;
                found = Some((one, two, u, a, b, lines));
                break;
            }
        }
        let Some((one, two, u, a, b, mut lines)) = found else { return vec![] };
        let v = (-u.1, u.0);
        self.sync();
        // the market beside it
        // (its corners become crossings)
        let mut corner = |p: P| {
            let l = self.net.all();
            let far = |e: &((u32, u32), Edge)| beside(p, self.net.at[e.0.0 as usize], self.net.at[e.0.1 as usize]);
            let ((x, y), _) = *l.iter().filter(|e| e.1.road == main).min_by(|e, f| far(e).total_cmp(&far(f)))?;
            let (px, py) = (self.net.at[x as usize], self.net.at[y as usize]);
            if off(p, px).min(off(p, py)) < 9.0 { return Some(if off(p, px) < off(p, py) { x } else { y }) }
            let e = unit(sub(py, px));
            Some(self.net.split(x, y, plus(px, e, dot(sub(p, px), e).clamp(4.0, off(px, py) - 4.0))))
        };
        let (Some(na), Some(nb)) = (corner(a), corner(b)) else { return vec![] };
        let (pa, pb) = (self.net.at[na as usize], self.net.at[nb as usize]);
        let (c, e2) = (plus(pa, v, deep * (1.8 + 0.5 * d.f())), plus(pb, v, deep * (1.8 + 0.5 * d.f())));
        let side = self.road(Way::Street, 0);
        let m = plus(plus(pa, sub(pb, pa), 0.5), v, deep * 0.8);
        if let Some(f) = (0..self.net.rings.len()).find(|f| inside(&self.net.line(*f), m)) {
            let i = |t: &Town, q: u32| t.net.rings[f].iter().position(|x| *x == q);
            if let (Some(i), Some(j)) = (i(self, na), i(self, nb)) {
                if let Some(n) = self.net.cut(f, Stop::At(i), &[c, e2], Stop::At(j), 0.3, e(side, Way::Street)) {
                    self.sync();
                    let sq = if inside(&self.net.line(n), m) { n } else { f };
                    self.pieces[sq].is = Use::Square;
                }
            }
        }
        // the others begin at its corners
        let corners = [c, e2, pa, pb];
        for w in ways.iter().enumerate().filter(|w| w.0 != one && w.0 != two).map(|w| *w.1).collect::<Vec<f32>>() {
            let dir = (w.cos(), w.sin());
            let mut l: Vec<P> = corners.to_vec();
            l.sort_by(|x, y| dot(*y, dir).total_cmp(&dot(*x, dir)));
            let road = self.road(Way::Avenue, 0);
            for from in l {
                let mut dd = self.dice(20 + (w * 100.0) as u64);
                let line = eased(&self.out(from, w, &mut dd));
                if !self.net.lay(&line, 0.4, 12.0, e(road, Way::Avenue)).is_empty() {
                    lines.push(line);
                    break;
                }
            }
            self.sync();
        }
        // Round the old town, where its wall stood: longer along the main road, and away from water and slopes
        let round = self.round(OLD, u, 40);
        let road = self.road(Way::Avenue, 0);
        // (in some towns it ends at the river: over there was nothing to guard)
        let open = d.f() < 0.55;
        let here = |p: P| !self.water.windows(2).any(|w| meets((0.0, 0.0), p, w[0].0, w[1].0).is_some());
        let first = (0..40).find(|i| open && !here(round[*i])).unwrap_or(0);
        let mut run: Vec<P> = vec![];
        let mut runs = vec![];
        for i in 0..=41 {
            let p = round[(first + i) % 40];
            run.push(p);
            if open && !here(p) || i == 41 {
                runs.push(std::mem::replace(&mut run, vec![p]));
            }
        }
        for l in runs.into_iter().filter(|l| l.len() > 2) {
            self.net.lay(&l, 0.5, 16.0, e(road, Way::Avenue));
        }
        self.sync();
        // (they are older than the town)
        self.old_roads(road);
        // what a metre along each road counts
        let end = |l: &[P]| { let p = l[l.len() - 1]; worth[(p.1.atan2(p.0).rem_euclid(TAU) / TAU * 48.0) as usize % 48] };
        let most = lines.iter().map(|l| end(l)).fold(0.01, f32::max);
        lines.into_iter().map(|l| (1.0 - 0.36 * (end(&l) / most).powi(2) - 0.1 * d.f(), l)).collect()
    }
    fn old_roads(&mut self, but: u32) {
        for ((a, b), _) in self.net.all().into_iter().filter(|e| e.1.way == Way::Avenue && e.1.road != but) {
            self.net.edge_mut(a, b).since = 1;
        }
    }
    // what is worth going to, all around: land others can live on
    fn worth(&self, land: &Land) -> Vec<f32> {
        (0..48).map(|k| { let a = k as f32 / 48.0 * TAU; (0..14).map(|r| land.site_at(plus(self.at, (a.cos(), a.sin()), 3300.0 + r as f32 * 450.0))).sum::<f32>() / 14.0 }).collect()
    }
    // a line round the middle that gives way to what is hard to build on: about so far out, longer in one direction
    fn round(&self, r: f32, u: P, n: usize) -> Vec<P> {
        const K: usize = 15;
        let at = |i: usize, k: usize| { let a = i as f32 / n as f32 * TAU; let c = a.cos() * u.0 + a.sin() * u.1; let r = r * (0.86 + 0.36 * c * c) * (0.68 + 0.05 * k as f32); (a.cos() * r, a.sin() * r) };
        let cost: Vec<Vec<f32>> = (0..n).map(|i| (0..K).map(|k| { let p = at(i, k); self.ground.hard(plus(p, unit(p), -14.0), plus(p, unit(p), 14.0)) * 2.5 + (k as f32 - 6.4).abs() * 0.05 }).collect()).collect();
        let mut best = (f32::MAX, vec![0; n]);
        // (it ends where it began)
        for first in 0..K {
            let mut sum = vec![f32::MAX; K];
            sum[first] = cost[0][first];
            let mut from = vec![vec![0; K]; n];
            for i in 1..=n {
                let next: Vec<(f32, usize)> = (0..K).map(|k| (0..K).map(|j| (sum[j] + (j as f32 - k as f32).powi(2) * 0.05, j)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap()).collect();
                from[i % n] = next.iter().map(|x| x.1).collect();
                sum = (0..K).map(|k| next[k].0 + cost[i % n][k]).collect();
            }
            if sum[first] < best.0 {
                let mut l = vec![first; n];
                let mut k = from[0][first];
                for i in (1..n).rev() {
                    l[i] = k;
                    k = from[i][k];
                }
                best = (sum[first], l);
            }
        }
        let mut l: Vec<P> = best.1.into_iter().enumerate().map(|(i, k)| at(i, k)).collect();
        smooth(&mut l, 1, true);
        l
    }
    // The villages that lay round the town before it grew: on its roads, where the land is good, half an hour from each other
    fn old_villages(&mut self, land: &Land, lines: &[(f32, Vec<P>)]) {
        let mut d = self.dice(3);
        let mut l: Vec<(f32, P)> = vec![];
        for (_, line) in lines {
            for p in paced(line, 70.0) {
                if (820.0..2_020.0).contains(&long(p)) {
                    let good = (0..24).filter(|k| { let (a, r) = (*k as f32 * 2.4, 45.0 + *k as f32 * 6.0); self.ground.kind(plus(p, (a.cos(), a.sin()), r)) == GOOD }).count() as f32 / 24.0;
                    let water = self.water.iter().map(|w| off(w.0, p)).fold(9999.0, f32::min);
                    if good > 0.74 {
                        l.push((land.site_at(plus(self.at, p, 1.0)) + good + 0.5 * (water < 260.0) as u32 as f32 + d.f() * 1.3, p));
                    }
                }
            }
        }
        l.sort_by(|a, b| b.0.total_cmp(&a.0));
        let many = 3 + d.below(3);
        for (_, p) in l {
            if self.villages.len() < many && self.villages.iter().all(|q| off(p, *q) > 860.0) {
                self.villages.push(p);
            }
        }
    }
    // From each village to the next one round the town, where the land lets one through without a long way about. One day that is the ring road, or as
    // much of a ring as there is
    fn country_roads(&mut self) {
        let mut l = self.villages.clone();
        l.sort_by(|a, b| a.1.atan2(a.0).total_cmp(&b.1.atan2(b.0)));
        // (the wall is the last of the roads there are)
        let wall = self.roads.len() as u32 - 1;
        let rough = self.ground.coarse();
        let cost: Vec<f32> = (0..B * B).map(|i| { let r = long(square(i)); 1.0 + 7.0 * rough[i] + 5.0 * (1.0 - r / 760.0).max(0.0) }).collect();
        for i in 0..l.len() {
            let (a, b) = (l[i], l[(i + 1) % l.len()]);
            let gap = (b.1.atan2(b.0) - a.1.atan2(a.0)).rem_euclid(TAU);
            if l.len() < 2 || gap > 2.5 || l.len() == 2 && i == 1 {
                continue;
            }
            let c = course(&cost, 25.0, a, None);
            let Some((sum, mut way)) = c.to(b, None) else { continue };
            if sum > 2.1 * off(a, b) {
                continue;
            }
            way.retain(|p| off(*p, a) > 90.0 && off(*p, b) > 90.0);
            way.insert(0, a);
            way.push(b);
            let mut way = eased(&way);
            // (over the road the village lies on)
            let n = way.len();
            let (u, v) = (unit(sub(way[0], way[1])), unit(sub(way[n - 1], way[n - 2])));
            way.insert(0, plus(way[0], u, 14.0));
            way.push(plus(way[n], v, 14.0));
            let road = self.road(Way::Avenue, 0);
            self.net.lay(&way, 0.4, 16.0, Edge { way: Way::Avenue, road, since: 0 });
            self.sync();
        }
        self.old_roads(wall);
    }
    // The railway passes the old town where the ground is level and there is room for a station and for works. The motorway goes from the one good land
    // to the other as well, but keeps away from the streets that are there by then. Both take the way that costs least
    fn railway(&mut self, land: &Land) {
        let worth = self.worth(land);
        let most = worth.iter().copied().fold(0.01, f32::max);
        let rough = self.ground.coarse();
        let mut d = self.dice(2);
        let gate: Vec<(P, P, f32)> = (0..24).map(|k| { let a = k as f32 / 24.0 * TAU; let u = (a.cos(), a.sin()); ((u.0 * 2470.0, u.1 * 2470.0), u, 1.0 - worth[k * 2] / most + 0.35 * d.f()) }).collect();
        for way in [Way::Rail, Way::Motorway] {
            let fast = way == Way::Motorway;
            let cost: Vec<f32> = (0..B * B).map(|i| {
                let p = square(i);
                let r = long(p);
                if fast {
                    let old = self.villages.iter().map(|v| off(*v, p)).fold(9999.0, f32::min);
                    1.0 + 5.0 * rough[i] + 9.0 * (1.0 - r / 1450.0).max(0.0) + 1.2 * ((1900.0 - r) / 450.0).clamp(0.0, 1.0) + 3.0 * (1.0 - old / 330.0).max(0.0)
                } else {
                    1.0 + 11.0 * rough[i] + 9.0 * (1.0 - r / 610.0).max(0.0) + 0.9 * ((r - 850.0) / 1500.0).clamp(0.0, 1.0)
                }
            }).collect();
            let turns = if fast { 260.0 } else { 200.0 };
            let mut l: Vec<(f32, usize, usize, Vec<P>)> = (0..24).into_par_iter().flat_map_iter(|i| {
                let c = course(&cost, turns, gate[i].0, Some(gate[i].1));
                (0..i).filter(move |j| { let k = (i - j).min(24 - (i - j)); k >= if fast { 7 } else { 9 } }).filter_map(|j| c.to(gate[j].0, Some(gate[j].1)).map(|(s, l)| (s + (gate[i].2 + gate[j].2) * 1500.0, i, j, l))).collect::<Vec<_>>()
            }).collect();
            l.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
            let road = if fast { self.road(way, 0) } else { NONE };
            // the first that can be laid from end to end; else the one that comes closest to it
            let mut best: Option<(f32, Net, Vec<P>)> = None;
            for (_, _, _, l) in l.into_iter().step_by(2).take(24) {
                let mut l = paced(&l, 52.0);
                smooth(&mut l, if fast { 26 } else { 18 }, false);
                let mut n = self.net.clone();
                n.lay(&l, if fast { 0.36 } else { 0.3 }, 15.0, Edge { way, road, since: 0 });
                n.straighten(way, &l);
                let long_ = |l: &[P]| l.windows(2).filter(|w| long(w[0]) < WIDE * 0.9).map(|w| off(w[0], w[1])).sum::<f32>();
                let is: f32 = n.all().iter().filter(|e| e.1.way == way).map(|e| (n.at[e.0.0 as usize], n.at[e.0.1 as usize])).filter(|e| long(e.0) < WIDE * 0.9).map(|e| off(e.0, e.1)).sum();
                let whole = is / long_(&l).max(1.0);
                if best.as_ref().is_none_or(|b| whole > b.0) {
                    best = Some((whole, n, l));
                }
                if whole > 0.985 {
                    break;
                }
            }
            let Some((_, n, l)) = best else { continue };
            self.net = n;
            self.sync();
            let l = self.trimmed(land, self.onwards(land, l));
            *(if fast { &mut self.fast } else { &mut self.rail }) = l;
        }
    }
    // the same line, some way farther out into the country at both ends
    fn onwards(&self, land: &Land, mut l: Vec<P>) -> Vec<P> {
        for _ in 0..2 {
            let n = l.len();
            let e = sub(l[n - 1], l[n - 4]);
            let (mut p, mut a) = (l[n - 1], e.1.atan2(e.0));
            for _ in 0..30 {
                let to = |b: f32| plus(p, (b.cos(), b.sin()), 160.0);
                let bad = |q: P| { let q = plus(self.at, q, 1.0); land.steep_at(q) + land.spot_at(q).wet() as u32 as f32 };
                a = [a, a - 0.045, a + 0.045].into_iter().min_by(|x, y| bad(to(*x)).total_cmp(&bad(to(*y)))).unwrap();
                p = plus(p, (a.cos(), a.sin()), 52.0);
                l.push(p);
            }
            l.reverse();
        }
        l
    }
    // a long line out into the country, as far as it is dry and not a mountain
    fn trimmed(&self, land: &Land, l: Vec<P>) -> Vec<P> {
        let ok = |p: &P| long(*p) < WIDE || { let q = plus(self.at, *p, 1.0); let s = land.spot_at(q); (s.bank < 3.0 || !s.wet() && s.h > 0.8) && land.steep_at(q) < 0.4 };
        let m = (0..l.len()).min_by(|a, b| long(l[*a]).total_cmp(&long(l[*b]))).unwrap();
        let (from, to) = (l[..m].iter().rposition(|p| !ok(p)).map_or(0, |k| k + 1), l[m..].iter().position(|p| !ok(p)).map_or(l.len(), |k| m + k));
        l[from..to].to_vec()
    }
}
pub fn wrapped(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}
// the corners taken off
fn eased(l: &[P]) -> Vec<P> {
    let mut q = paced(l, 31.0);
    smooth(&mut q, 3, false);
    // (where it begins stays where it is)
    thin(&q, 1.6, false)
}
