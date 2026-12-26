// The ways people take: through the rooms and over the stairs of a house, and from house to house along the streets. Nothing here knows about
// anybody; folk.rs asks on a thread of its own, as a way across a town takes some milliseconds.
use crate::houses::Gate;
use crate::inside::{self, Made};
use crate::towns::{self, Solid};
use crate::world;
use glam::{DVec2, Vec2, Vec3};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::{Arc, Mutex, OnceLock};

// one place on the way. y: how high it is, if that is known (in a house); a step is close to walls and wants to be met well
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub at: DVec2,
    pub y: Option<f32>,
}
pub const ROUND: f32 = 0.23; // half as wide as somebody who squeezes through
const CELL: f32 = 0.1; // (gaps between furniture are no wider than half a metre)

// ---------------------------------------------------------------- a storey
pub struct Floor {
    lo: Vec2,
    n: (usize, usize),
    cost: Vec<u8>, // 0: nobody can stand there
}
impl Floor {
    fn new(m: &Made, half: Vec2, storey: usize, high: f32) -> Floor {
        let lo = -half;
        let n = ((half.x * 2.0 / CELL) as usize + 1, (half.y * 2.0 / CELL) as usize + 1);
        let y = storey as f32 * high;
        // Each thing marks the cells it reaches: a hall of 70 m asked cell by cell took seconds, and the whole town waited for it.
        // The same as `Made::top` and `Made::out` say of every cell
        let mut cost = vec![0; n.0 * n.1];
        let mut cells = |a: Vec2, b: Vec2, r: f32, f: &dyn Fn(Vec2, &mut u8)| {
            let (c, e) = ((a - r - lo) / CELL, (b + r - lo) / CELL);
            for j in c.y.floor().max(0.0) as usize..((e.y.ceil() + 1.0).max(0.0) as usize).min(n.1) {
                for i in c.x.floor().max(0.0) as usize..((e.x.ceil() + 1.0).max(0.0) as usize).min(n.0) {
                    f(lo + Vec2::new(i as f32, j as f32) * CELL, &mut cost[j * n.0 + i]);
                }
            }
        };
        let flat = |b: &(Vec3, Vec3)| (Vec2::new(b.0.x, b.0.z), Vec2::new(b.1.x, b.1.z));
        for b in m.solid.iter().filter(|b| b.1.y <= y + 0.12 && b.1.y > y - 0.06) {
            let (a, e) = flat(b);
            cells(a, e, inside::SEAM, &|p, c| if p.cmpge(a - inside::SEAM).all() && p.cmple(e + inside::SEAM).all() && p.abs().cmplt(half - 0.3).all() { *c = 2 });
        }
        for b in m.solid.iter().filter(|b| b.1.y > y + 0.10 && b.0.y < y + 1.7) {
            let (a, e) = flat(b);
            cells(a, e, 0.42, &|p, c| {
                let l = p.distance(p.clamp(a, e));
                *c = if l < ROUND { 9 } else if l < 0.42 && *c == 2 { 3 } else { *c }; // (9: nobody fits there)
            });
        }
        cost.iter_mut().filter(|c| **c == 9).for_each(|c| *c = 0);
        let mut f = Floor { lo, n, cost };
        // (whoever squeezes between two pieces of furniture gets through as well, if there is no other way)
        let from: Vec<Vec2> = if storey == 0 { door(m).map(|d| d.0).into_iter().collect() } else { vec![] }
            .into_iter()
            .chain(m.plan.flights.iter().filter_map(|s| if s.storey as usize == storey { Some(s.begin()) } else if s.storey as usize + 1 == storey { Some(s.end()) } else { None }))
            .collect();
        if !cfg!(test) || std::env::var("RAW").is_err() {
            f.keep(&from);
        }
        f
    }
    // only what can be reached from one of these places
    fn keep(&mut self, from: &[Vec2]) {
        let Some(s) = from.iter().filter_map(|p| self.nearest(*p, 0.9)).next() else { return };
        let mut seen = vec![false; self.cost.len()];
        let mut l = vec![self.cell(s)];
        while let Some((i, j)) = l.pop() {
            if self.at(i, j) == 0 || std::mem::replace(&mut seen[j as usize * self.n.0 + i as usize], true) {
                continue;
            }
            l.extend([(i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)]);
        }
        self.cost.iter_mut().zip(seen).for_each(|(c, s)| if !s { *c = 0 });
    }
    #[cfg(test)]
    pub fn show(&self, marks: &[(Vec2, char)]) {
        for j in (0..self.n.1 as i32).rev() {
            println!("  {}", (0..self.n.0 as i32).map(|i| marks.iter().find(|m| self.cell(m.0) == (i, j)).map_or(match self.at(i, j) { 0 => '#', 2 => '.', _ => ',' }, |m| m.1)).collect::<String>());
        }
    }
    fn cell(&self, p: Vec2) -> (i32, i32) {
        let c = ((p - self.lo) / CELL).round();
        (c.x as i32, c.y as i32)
    }
    fn at(&self, i: i32, j: i32) -> u8 {
        if i < 0 || j < 0 || i as usize >= self.n.0 || j as usize >= self.n.1 { 0 } else { self.cost[j as usize * self.n.0 + i as usize] }
    }
    fn mid(&self, c: (i32, i32)) -> Vec2 {
        self.lo + Vec2::new(c.0 as f32, c.1 as f32) * CELL
    }
    pub fn free(&self, p: Vec2) -> bool {
        let c = self.cell(p);
        self.at(c.0, c.1) > 0
    }
    // the nearest place where somebody can stand
    pub fn nearest(&self, p: Vec2, far: f32) -> Option<Vec2> {
        let (c, r) = (self.cell(p), (far / CELL).ceil() as i32);
        (-r..=r).flat_map(|j| (-r..=r).map(move |i| (i, j))).filter(|d| self.at(c.0 + d.0, c.1 + d.1) > 0).map(|d| self.mid((c.0 + d.0, c.1 + d.1))).filter(|q| q.distance(p) <= far).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
    }
    fn line(&self, a: Vec2, b: Vec2) -> bool {
        let n = (a.distance(b) / 0.08).ceil().max(1.0) as i32;
        (0..=n).all(|k| self.free(a.lerp(b, k as f32 / n as f32)))
    }
    // from a to b on this storey, both ends in it
    pub fn way(&self, a: Vec2, b: Vec2) -> Option<Vec<Vec2>> {
        let (a, b) = (self.nearest(a, 0.9)?, self.nearest(b, 0.9)?);
        let (s, g) = (self.cell(a), self.cell(b));
        let k = |c: (i32, i32)| c.1 as usize * self.n.0 + c.0 as usize;
        let found = search(self.cost.len(), k(s), k(g), |c, near| {
            let (i, j) = ((c % self.n.0) as i32, (c / self.n.0) as i32);
            for (di, dj) in ROUNDS {
                let w = self.at(i + di, j + dj);
                if w > 0 && (di == 0 || dj == 0 || self.at(i + di, j) > 0 && self.at(i, j + dj) > 0) {
                    near.push((k((i + di, j + dj)), w as f32 * if di != 0 && dj != 0 { 1.414 } else { 1.0 }));
                }
            }
        }, |c| {
            let (i, j) = ((c % self.n.0) as i32 - g.0, (c / self.n.0) as i32 - g.1);
            2.0 * ((i * i + j * j) as f32).sqrt()
        })?;
        let mut all: Vec<Vec2> = found.into_iter().map(|c| self.mid(((c % self.n.0) as i32, (c / self.n.0) as i32))).collect();
        (all[0], *all.last_mut().unwrap()) = (a, b);
        Some(pull(&all, |i, j| self.line(all[i], all[j])))
    }
}
const ROUNDS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

// the shortest way over cells. next: where one can go from a cell, and what it costs
fn search(n: usize, from: usize, to: usize, mut next: impl FnMut(usize, &mut Vec<(usize, f32)>), guess: impl Fn(usize) -> f32) -> Option<Vec<usize>> {
    let mut cost = vec![f32::MAX; n];
    let mut came = vec![u32::MAX; n];
    let mut heap = BinaryHeap::new();
    let mut near = vec![];
    cost[from] = 0.0;
    heap.push(Reverse(((guess(from) * 64.0) as u32, from as u32)));
    let mut looked = 0;
    while let Some(Reverse((f, c))) = heap.pop() {
        let c = c as usize;
        if c == to {
            let mut l = vec![to];
            while *l.last().unwrap() != from {
                l.push(came[*l.last().unwrap()] as usize);
            }
            l.reverse();
            return Some(l);
        }
        if f > ((cost[c] + guess(c)) * 64.0) as u32 + 1 {
            continue;
        }
        looked += 1;
        if looked > 700_000 {
            return None;
        }
        near.clear();
        next(c, &mut near);
        for (q, w) in &near {
            let g = cost[c] + w;
            if g < cost[*q] - 1e-4 {
                (cost[*q], came[*q]) = (g, c as u32);
                heap.push(Reverse((((g + guess(*q)) * 64.0) as u32, *q as u32)));
            }
        }
    }
    None
}
// leaves out what lies between two places that see each other
fn pull(all: &[Vec2], sees: impl Fn(usize, usize) -> bool) -> Vec<Vec2> {
    let mut o = vec![all[0]];
    let mut at = 0;
    while at + 1 < all.len() {
        let mut to = at + 1;
        let mut far = 2;
        while at + far < all.len() && sees(at, at + far) {
            to = at + far;
            far += (far / 4).max(1);
        }
        // the last piece of a long stretch, one by one
        while to + 1 < all.len() && sees(at, to + 1) {
            to += 1;
        }
        o.push(all[to]);
        at = to;
    }
    o
}
pub fn floor(k: u32, storey: usize) -> Option<Arc<Floor>> {
    static ALL: OnceLock<Mutex<HashMap<(u32, u8), Arc<Floor>>>> = OnceLock::new();
    let all = ALL.get_or_init(Default::default);
    if let Some(f) = all.lock().unwrap().get(&(k, storey as u8)) {
        return Some(f.clone());
    }
    let i = towns::get()?.solids[k as usize].inner?;
    let f = Arc::new(Floor::new(inside::make(k)?, i.half, storey, i.high));
    let mut l = all.lock().unwrap();
    if l.len() > 600 {
        l.clear();
    }
    l.insert((k, storey as u8), f.clone());
    Some(f)
}

// ---------------------------------------------------------------- a house
// the front door: right behind it, and before it
pub fn door(m: &Made) -> Option<(Vec2, Vec2)> {
    m.plan.gates.iter().find(|g| g.outer && g.storey == 0).map(sides)
}
// where one stands on either side of a door that opens inwards: in the house, and out of it
fn sides(g: &Gate) -> (Vec2, Vec2) {
    (g.mid() + g.away * 0.75, g.mid() - g.away * 1.15)
}
// How one gets out of it: the place behind its door, the way from there through the house of the city it lies in, and the place before that house, under the sky
pub fn way_out(k: u32) -> Option<(Vec2, Vec<Step>, DVec2)> {
    let city = crate::downtown::get();
    if let Some(n) = crate::downtown::flat(k) {
        // (a building of the city that has no rooms)
        return Some((Vec2::ZERO, vec![], city?.door(n)?.0));
    }
    let t = towns::get()?;
    let s = &t.solids[k as usize];
    let made = inside::make(k)?;
    let own = door(made);
    let Some(f) = t.flat(k) else { return own.map(|(i, o)| (i, vec![], s.at + s.turn(o).as_dvec2())) };
    let city = city?;
    // (doors to the stairs are such as well as those to the street, which are in the front of the house)
    let front = crate::within::plan(&city.shape(f.lot, 0)).hi.y;
    let street = |f: &crate::houses::Flat, g: &&Gate| f.from == 0 && g.storey == 0 && g.outer && f.mid.y - g.mid().y > front;
    if let Some(g) = made.plan.gates.iter().find(|g| street(f, g)) {
        let (i, o) = sides(g);
        return Some((i, vec![], s.at + s.turn(o).as_dvec2()));
    }
    // ---- to the stairs and down
    let nobodys = f.whole || f.of == crate::within::ALL;
    let common = if nobodys { k } else { t.storey(f.lot, f.from).into_iter().find(|k| t.flat(*k).is_some_and(|f| f.of == crate::within::ALL && !f.whole))? };
    let c = &t.solids[common as usize];
    let down = |to: Vec2| -> Option<Vec<Step>> {
        if nobodys {
            return Some(vec![]);
        }
        let from = c.mine(s.at + s.turn(own?.1).as_dvec2());
        Some(indoors(common, (f.from as usize, from), (0, to))?.into_iter().map(|(st, p)| world_of(c, st, p)).collect())
    };
    if let Some(g) = inside::make(common)?.plan.gates.iter().find(|g| street(t.flat(common).unwrap(), g)) {
        let (before, o) = sides(g);
        return Some((own?.0, down(before)?, c.at + c.turn(o).as_dvec2()));
    }
    // ---- there is no door to the street: on through the shop or the workshop that is before them
    let shops = towns::near(c.at, 40.0).into_iter().filter(|s| t.shop_in(s.k) == Some(f.lot)).map(|s| s.k);
    let (h, back, before, o) = shops.chain(t.storey(f.lot, 0).into_iter().filter(|q| *q != common)).find_map(|q| {
        let (h, m) = (&t.solids[q as usize], inside::make(q)?);
        let half = h.inner?.half;
        let (front, back) = match t.flat(q) {
            Some(f) => (m.plan.gates.iter().find(|g| street(f, g))?, m.plan.gates.iter().find(|g| g.storey == 0 && g.outer && !street(f, g))?),
            None => (m.plan.gates.iter().find(|g| g.outer)?, m.plan.gates.iter().filter(|g| !g.outer && half.y - g.mid().y < 0.3).find(|g| {
                // (some lead into a store beside the stairs)
                let p = c.mine(h.at + h.turn(sides(g).1).as_dvec2());
                floor(common, 0).is_some_and(|f| f.nearest(p, 0.6).is_some())
            })?),
        };
        let (i, o) = sides(front);
        Some((h, sides(back), i, o))
    })?;
    let behind = c.mine(h.at + h.turn(back.1).as_dvec2());
    let mut l = down(behind)?;
    l.extend(indoors(h.k, (0, back.0), (0, before))?.into_iter().map(|(st, p)| world_of(h, st, p)));
    Some((if nobodys { behind } else { own?.0 }, l, h.at + h.turn(o).as_dvec2()))
}
// from one place in a house to another: (storey, place)
pub fn indoors(k: u32, a: (usize, Vec2), b: (usize, Vec2)) -> Option<Vec<(usize, Vec2)>> {
    let m = inside::make(k)?;
    let mut o: Vec<(usize, Vec2)> = vec![];
    let mut at = a;
    while at.0 != b.0 {
        let up = b.0 > at.0;
        let st = if up { at.0 } else { at.0 - 1 };
        let f = m.plan.flights.iter().filter(|f| f.storey as usize == st).min_by(|p, q| p.foot.distance(at.1).total_cmp(&q.foot.distance(at.1)))?;
        let (foot, top) = (f.begin(), f.end());
        let (s, e) = if up { (foot, top) } else { (top, foot) };
        o.extend(floor(k, at.0)?.way(at.1, s)?.into_iter().map(|p| (at.0, p)));
        o.push((at.0, s));
        at = (if up { at.0 + 1 } else { at.0 - 1 }, e);
        o.push(at);
    }
    o.extend(floor(k, at.0)?.way(at.1, b.1)?.into_iter().map(|p| (at.0, p)));
    Some(o)
}
pub fn world_of(s: &Solid, storey: usize, p: Vec2) -> Step {
    Step { at: s.at + s.turn(p).as_dvec2(), y: Some(s.floor() + storey as f32 * s.inner.map_or(0.0, |i| i.high)) }
}

// ---------------------------------------------------------------- outside
// from one place under the sky to another: along the streets where there are some, over bridges, not through houses or water
pub fn outside(a: DVec2, b: DVec2, seed: u32) -> Option<Vec<DVec2>> {
    let far = towns::off(a, b).length();
    let cell = if far < 70.0 { 0.6 } else if far < 260.0 { 1.2 } else if far < 700.0 { 2.0 } else { 3.2f32 };
    // (between two houses there may be less room than a square is wide)
    let wide = 26.0 + far * 0.22;
    street(a, b, seed, cell, wide).or_else(|| street(a, b, seed, if far < 350.0 { 0.55 } else { 0.9 }, wide)).or_else(|| {
        // water between them: the bridge may be a good way off
        let wet = |p: DVec2| { let (ground, water) = crate::world::land_abs(p.x, p.y); water > ground - 0.05 };
        let n = (far / 2.5).ceil().max(1.0) as i32;
        (0..=n).any(|i| wet(a.lerp(b, i as f64 / n as f64))).then(|| street(a, b, seed, cell.max(1.2), wide + 160.0).or_else(|| street(a, b, seed, cell.max(2.0), wide + 500.0))).flatten()
    })
}
// whether the line from a to b goes through a rectangle round the middle, half as large as h
fn crosses(a: Vec2, b: Vec2, h: Vec2) -> bool {
    let (mut from, mut to) = (0.0f32, 1.0f32);
    for k in 0..2 {
        let d = b[k] - a[k];
        if d.abs() < 1e-5 {
            if a[k].abs() > h[k] { return false }
        } else {
            let (u, v) = ((-h[k] - a[k]) / d, (h[k] - a[k]) / d);
            (from, to) = (from.max(u.min(v)), to.min(u.max(v)));
        }
    }
    from <= to
}
fn street(a: DVec2, b: DVec2, seed: u32, cell: f32, wide: f32) -> Option<Vec<DVec2>> {
    let t = towns::get()?;
    let d = towns::off(a, b);
    let far = d.length();
    if far < 0.5 {
        return Some(vec![a, a + d.as_dvec2()]);
    }
    if far > 1500.0 {
        return None;
    }
    // places are counted from a
    let (lo, hi) = (d.min(Vec2::ZERO) - wide, d.max(Vec2::ZERO) + wide);
    let n = (((hi.x - lo.x) / cell) as usize + 1, ((hi.y - lo.y) / cell) as usize + 1);
    // 0 land nobody has looked at, 1 nothing goes, 2 land or a roadway of the city, 3 street or pavement, 4 a bridge
    let mut kind = vec![0u8; n.0 * n.1];
    let mut paint = |mid: Vec2, along: Vec2, half: Vec2, what: u8| {
        let r = half.length() + cell;
        let (p, q) = (((mid - r - lo) / cell).floor().max(Vec2::ZERO), ((mid + r - lo) / cell).ceil());
        for j in p.y as usize..(q.y.max(0.0) as usize).min(n.1) {
            for i in p.x as usize..(q.x.max(0.0) as usize).min(n.0) {
                let c = lo + Vec2::new(i as f32, j as f32) * cell - mid;
                if c.dot(along).abs() <= half.x && c.dot(along.perp()).abs() <= half.y {
                    kind[j * n.0 + i] = what;
                }
            }
        }
    };
    let reach = (hi - lo).length() * 0.5;
    let mid = (lo + hi) * 0.5;
    for (p, q, w) in t.ways() {
        let (p, q) = (towns::off(a, p), towns::off(a, q));
        let l = q - p;
        if (p - mid).length() > reach + l.length() + 5.0 {
            continue;
        }
        paint((p + q) * 0.5, l.normalize_or(Vec2::X), Vec2::new(l.length() * 0.5 + 0.5, (w * 0.5).max(cell * 0.75)), 3);
    }
    let city = crate::downtown::get();
    let roads = city.as_ref().map_or(vec![], |c| c.roads(a + mid.as_dvec2(), reach));
    // (first all pavements, over them the roadways, so that they are cut where a street comes in)
    for w in [true, false] {
        for (p, q, half, pave) in roads.iter().filter(|r| !w || r.3 > 0.5) {
            let l = *q - *p;
            paint((*p + *q) * 0.5 + mid, l.normalize_or(Vec2::X), Vec2::new(l.length() * 0.5 + 0.5, half + if w { *pave } else { 0.0 }), if w { 3 } else { 2 });
        }
    }
    let blocks: Vec<(Vec2, Vec2, Vec2, bool)> = city.as_ref().map_or(vec![], |c| c.obstacles(a + mid.as_dvec2(), reach)).into_iter().map(|b| (b.0 + mid, b.1, b.2, b.3)).collect();
    let near: Vec<(&Solid, Vec2)> = t.houses().iter().map(|s| (s, towns::off(a, s.at))).filter(|s| s.1.distance(mid) < reach + s.0.half.length() + 2.0).collect();
    let grown = (0.45 + cell * 0.25).min(0.9);
    for (s, at) in near.iter().filter(|s| !s.0.deck) {
        paint(*at, s.along, s.half + grown, 1);
    }
    // (what stands on the pavements is walked round where the squares are fine enough; a railing or the wall of a quay always)
    for b in blocks.iter().filter(|b| b.3 || cell < 1.0 || b.2.max_element() > 1.5) {
        paint(b.0, b.1, b.2 + if b.3 { grown } else { 0.3f32.max(cell * 0.4) }, 1);
    }
    // fences and what stands in the yards (the squares of a long way are too coarse for them)
    if cell < 1.0 && far < 200.0 {
        crate::yards::each_block(a + mid.as_dvec2(), reach, |at, along, half| paint(towns::off(a, at), along, half + 0.2, 1));
        // and what is built against the houses
        for (s, at) in near.iter().filter(|s| !s.0.deck) {
            for b in t.blocks(s.k) {
                let (mid, half) = ((b.lo + b.hi) * 0.5, (b.hi - b.lo) * 0.5);
                paint(*at + s.turn(mid), s.along, half + 0.2, 1);
            }
        }
    }
    // what is being built, and the wall of a graveyard, count on a long way too: there nobody goes across
    let mut walls: Vec<(Vec2, Vec2, Vec2, Vec2)> = vec![];
    crate::yards::works::each_block(a + mid.as_dvec2(), reach, |at, along, half| if half.x > 0.8 { walls.push((towns::off(a, at), along, half + (cell * 0.4).max(0.2), half)) });
    for w in &walls {
        paint(w.0, w.1, w.2, 1);
    }
    for (s, at) in near.iter().filter(|s| s.0.deck) {
        paint(*at, s.along, Vec2::new(s.half.x + cell, (s.half.y - 0.3).max(cell * 0.75)), 4);
    }
    // where they start and arrive is close to a house as a rule
    let own = |p: Vec2| near.iter().all(|(s, at)| s.deck || { let c = p - *at; c.dot(s.along).abs() > s.half.x + 0.3 || c.dot(s.back()).abs() > s.half.y + 0.3 }) && blocks.iter().all(|b| { let c = p - b.0; c.dot(b.1).abs() > b.2.x + 0.25 || c.dot(b.1.perp()).abs() > b.2.y + 0.25 });
    let shut = |p: Vec2| walls.iter().any(|w| w.2.y < 0.8 && (p - w.0).dot(w.1).abs() < w.2.x && (p - w.0).dot(w.1.perp()).abs() < w.2.y);
    let mut close = vec![false; kind.len()];
    for e in [Vec2::ZERO, d] {
        let r = (1.6 / cell).ceil() as i32 + 1;
        let c = ((e - lo) / cell).round();
        for j in -r..=r {
            for i in -r..=r {
                let (i, j) = (c.x as i32 + i, c.y as i32 + j);
                if i >= 0 && j >= 0 && (i as usize) < n.0 && (j as usize) < n.1 {
                    let c = j as usize * n.0 + i as usize;
                    if kind[c] == 1 && own(lo + Vec2::new(i as f32, j as f32) * cell) && !shut(lo + Vec2::new(i as f32, j as f32) * cell) {
                        (kind[c], close[c]) = (2, true);
                    }
                }
            }
        }
    }
    let place = |c: usize| lo + Vec2::new((c % n.0) as f32, (c / n.0) as f32) * cell;
    let mut high = vec![f32::NAN; kind.len()];
    let kind = std::cell::RefCell::new(kind);
    let mut look = |c: usize| -> (u8, f32) {
        let k = kind.borrow()[c];
        if high[c].is_nan() {
            let p = a + place(c).as_dvec2();
            // (what the city has laid is dry, over a river too)
            let laid = city.as_ref().and_then(|c| c.floor(c.mine(p)));
            let (h, water) = laid.map_or_else(|| world::land_abs(p.x, p.y), |h| (h, f32::MIN));
            high[c] = h;
            if k != 1 && k != 4 && h < water + 0.05 {
                kind.borrow_mut()[c] = 1;
            } else if k == 0 {
                kind.borrow_mut()[c] = 2;
            }
        }
        (kind.borrow()[c], high[c])
    };
    let cell_of = |p: Vec2| { let c = ((p - lo) / cell).round(); c.y as usize * n.0 + c.x as usize };
    // (the squares are coarse on long ways: the houses themselves are asked as well)
    let clear = |p: Vec2, q: Vec2| {
        let (m, r) = ((p + q) * 0.5, p.distance(q) * 0.5);
        near.iter().filter(|(s, at)| !s.deck && at.distance(m) < r + s.half.length() + 0.4).all(|(s, at)| {
            let mine = |c: Vec2| Vec2::new((c - *at).dot(s.along), (c - *at).dot(s.back()));
            !crosses(mine(p), mine(q), s.half + 0.3)
        }) && walls.iter().all(|w| {
            let mine = |c: Vec2| Vec2::new((c - w.0).dot(w.1), (c - w.0).dot(w.1.perp()));
            !crosses(mine(p), mine(q), w.3 + 0.12)
        }) && blocks.iter().filter(|b| b.0.distance(m) < r + b.2.length() + 0.4).all(|b| {
            let mine = |c: Vec2| Vec2::new((c - b.0).dot(b.1), (c - b.0).dot(b.1.perp()));
            !crosses(mine(p), mine(q), b.2 + 0.2)
        })
    };
    let goal = place(cell_of(d));
    let found = search(n.0 * n.1, cell_of(Vec2::ZERO), cell_of(d), |c, out| {
        let (i, j) = ((c % n.0) as i32, (c / n.0) as i32);
        let (k0, h0) = look(c);
        for (di, dj) in ROUNDS {
            let (x, y) = (i + di, j + dj);
            if x < 0 || y < 0 || x as usize >= n.0 || y as usize >= n.1 {
                continue;
            }
            let q = y as usize * n.0 + x as usize;
            let (k, h) = look(q);
            if k == 1 || di != 0 && dj != 0 && (look(j as usize * n.0 + x as usize).0 == 1 || look(y as usize * n.0 + i as usize).0 == 1) {
                continue;
            }
            // (so close to a house, a step between two free squares may still cut its corner)
            if close[c] && close[q] && !clear(place(c), place(q)) {
                continue;
            }
            let l = if di != 0 && dj != 0 { 1.414 } else { 1.0 };
            let steep = if k == 4 || k0 == 4 { 0.0 } else { (h - h0).abs() / (l * cell) };
            if steep > 0.9 {
                continue;
            }
            out.push((q, l * (if k >= 3 { 1.0 } else { 1.7 }) * (1.0 + 2.5 * steep)));
        }
    }, |c| place(c).distance(goal) / cell)?;
    let mut all: Vec<Vec2> = found.iter().map(|c| place(*c)).collect();
    let last = all.len() - 1;
    (all[0], all[last]) = (Vec2::ZERO, d);
    let kind = kind.into_inner();
    // (a step aside may lead off the squares that were looked at: nothing is known there)
    let what = |p: Vec2| { let c = ((p - lo) / cell).round(); if c.x >= 0.0 && c.y >= 0.0 && (c.x as usize) < n.0 && (c.y as usize) < n.1 { kind[cell_of(p)] } else { 0 } };
    let worst = |i: usize, j: usize| found[i..=j].iter().map(|c| kind[*c]).filter(|k| *k > 1).min().unwrap_or(2);
    let sees = |i: usize, j: usize| {
        let (p, q) = (all[i], all[j]);
        if !clear(p, q) {
            return false;
        }
        let m = (p.distance(q) / (cell * 0.5)).ceil().max(1.0) as i32;
        let least = worst(i, j);
        m < 160 && (0..=m).all(|k| what(p.lerp(q, k as f32 / m as f32)) >= least)
    };
    let mut o = pull(&all, sees);
    // nobody walks on a string: everybody has a side of the street of their own
    let side = |k: u32| (worldsim::grid::hash(seed ^ k.wrapping_mul(0x9e37_79b9)) >> 8) as f32 / 16_777_216.0 * 2.0 - 1.0;
    let e = o.len() - 1;
    for k in 1..e.max(1) {
        let q = o[k] + Vec2::new(side(k as u32 * 2), side(k as u32 * 2 + 1)) * 0.9;
        if what(q) == what(o[k]) && what(o[k]) > 1 && clear(o[k - 1], q) && clear(q, o[k + 1]) {
            o[k] = q;
        }
    }
    Some(o.into_iter().map(|p| a + p.as_dvec2()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    // stepping aside from a way that runs along the edge of what was looked at (these two places of the world of seed 42 did)
    #[test]
    fn way_along_the_edge() {
        if !std::path::Path::new("assets").is_dir() {
            return println!("SKIPPED: no assets/");
        }
        crate::world::set_world(&crate::params::Params::default());
        towns::load(&|_| {});
        if towns::get().is_none() { return }
        for (a, b, seed) in [
            (DVec2::new(-6955.482747554779, 54464.74754977226), DVec2::new(-6758.396764278412, 54492.112169981), 4620394),
            (DVec2::new(-6486.8411428928375, 8335.140470027924), DVec2::new(-6658.913469552994, 8339.173448085785), 9621181),
            (DVec2::new(425.3680295944214, 61568.531780958176), DVec2::new(661.214358329773, 61562.81830763817), 3084541),
        ] {
            outside(a, b, seed);
        }
    }
    // WORLD=worlds/108079: people can get from every bed to the front door, and from door to door
    #[test]
    fn ways_can_be_walked() {
        needs!(Assets);
        crate::world::set_world(&crate::params::Params::default());
        towns::load(&|_| {});
        let Some(t) = towns::get() else { return };
        let houses: Vec<&Solid> = t.solids.iter().filter(|s| s.inner.is_some()).step_by(41).collect();
        let (mut ok, mut no, mut ms, mut storeys) = (0, 0, 0.0f64, 0.0f64);
        for s in &houses {
            let m = inside::make(s.k).unwrap();
            let t0 = std::time::Instant::now();
            // (stairs that end behind a shop have no door of their own)
            let Some((d, _)) = door(m) else { no += t.flat(s.k).is_none() as i32; continue };
            for p in m.plan.puts.iter().filter(|p| matches!(crate::things::all()[p.what as usize].id.as_str(), "bed_single" | "bed_double" | "desk" | "stove" | "workbench")) {
                let at = Vec2::new(p.at.x, p.at.z) + crate::houses::way_of(p.turn) * (crate::things::all()[p.what as usize].size.z * 0.5 + 0.35);
                let f = floor(s.k, p.storey as usize).unwrap();
                // (a bed fills a small room from wall to wall: one gets in from its side. An office with rooms across the passage from one another has a door for each)
                let far = if crate::things::all()[p.what as usize].id.starts_with("bed_") { 1.7 } else { 1.1 };
                let Some(q) = f.nearest(at, far) else { no += (m.plan.gates.iter().filter(|g| g.outer).count() < 2) as i32; continue };
                match indoors(s.k, (0, d), (p.storey as usize, q)) {
                    Some(_) => ok += 1,
                    None => {
                        no += 1;
                        if no < 4 {
                            f.show(&[(d, 'D'), (q, 'B')]);
                            for g in m.plan.gates.iter().filter(|g| g.storey == p.storey) { println!("   gate {:?} outer {}", g.mid(), g.outer); }
                            println!("  house {} trade {}: no way to {} on storey {}", s.k, s.inner.unwrap().trade, crate::things::all()[p.what as usize].id, p.storey);
                        }
                    }
                }
            }
            storeys += t0.elapsed().as_secs_f64() * 1000.0;
        }
        println!("RESULT indoors {ok} ways, {no} missing, {:.2} ms a house", storeys / houses.len() as f64);
        assert!(no * 50 < ok);
        let (mut ok, mut no, mut long, mut worst) = (0, 0, 0.0f32, 0.0f64);
        for (n, s) in houses.iter().enumerate() {
            let near: Vec<&Solid> = t.solids.iter().filter(|q| q.inner.is_some() && q.k != s.k && towns::off(s.at, q.at).length() < 700.0).collect();
            if near.is_empty() {
                continue;
            }
            let q = near[(n * 7919) % near.len()];
            let out = |s: &Solid| Some(way_out(s.k)?.2);
            let (Some(a), Some(b)) = (out(s), out(q)) else { continue };
            let t0 = std::time::Instant::now();
            let w = outside(a, b, n as u32);
            let e = t0.elapsed().as_secs_f64() * 1000.0;
            (ms, worst) = (ms + e, worst.max(e));
            match w {
                Some(w) => {
                    ok += 1;
                    let l: f32 = w.windows(2).map(|p| towns::off(p[0], p[1]).length()).sum();
                    long += l / towns::off(a, b).length().max(1.0);
                    for p in w.windows(2) {
                        let d = towns::off(p[0], p[1]);
                        for k in 0..=(d.length() / 0.5) as i32 {
                            let c = p[0] + (d.normalize_or_zero() * k as f32 * 0.5).as_dvec2();
                            assert!(!t.at(c).any(|h| !h.deck && h.mine(c).abs().cmplt(h.half - 0.05).all()), "through a house at {c}");
                        }
                    }
                }
                None => {
                    no += 1;
                    if no < 12 {
                        let wet = (0..=20).filter(|k| { let c = a + (towns::off(a, b) * (*k as f32 / 20.0)).as_dvec2(); let l = crate::world::land_abs(c.x, c.y); l.0 < l.1 + 0.05 }).count();
                        println!("  no way {} -> {}, {:.0} m, {wet} of 21 places between are wet, heights {:.1} {:.1}", s.k, q.k, towns::off(a, b).length(), crate::world::land_abs(a.x, a.y).0, crate::world::land_abs(b.x, b.y).0);
                    }
                }
            }
        }
        println!("RESULT outside {ok} ways, {no} missing, {:.2} times as long as straight ahead, {:.1} ms each, at most {worst:.0}", long / ok as f32, ms / (ok + no) as f64);
        assert!(no * 12 < ok);
    }
    // In the city (WORLD=<one that has one>): whoever has a home or an office over the street gets out of it, down the stairs and where there is no other way through the shop
    #[test]
    fn down_from_the_flats() {
        let dir = crate::landmap::dir();
        if !std::path::Path::new(&dir).join("city.bin").exists() {
            return;
        }
        crate::world::set_world(&crate::params::Params::default());
        towns::load(&|_| {});
        let t = towns::get().unwrap();
        let c = crate::downtown::get().unwrap();
        let l: Vec<u32> = t.solids.iter().filter(|s| t.flat(s.k).is_some_and(|f| f.home != u32::MAX || f.firm != u32::MAX)).map(|s| s.k).collect();
        // what is missing
        let say = |k: u32| {
            let f = t.flat(k).unwrap();
            let all: Vec<u32> = t.storey(f.lot, f.from).into_iter().chain(towns::near(t.solids[k as usize].at, 40.0).iter().filter(|s| t.shop_in(s.k) == Some(f.lot)).map(|s| s.k)).collect();
            println!("---- {f:?}");
            for k in all.into_iter().filter(|q| *q == k || t.flat(*q).is_none_or(|f| f.of == crate::within::ALL)) {
                let m = inside::make(k).unwrap();
                println!("  {k}: gates {:?}, flights {:?}", m.plan.gates.iter().map(|g| (g.storey, g.mid(), g.outer)).collect::<Vec<_>>(), m.plan.flights);
                let st = t.flat(k).map_or(0, |g| f.from - g.from) as usize;
                for st in [0, st] { if let Some(f) = floor(k, st) { println!("  storey {st}"); f.show(&[]) } }
            }
        };
        // a bed in every home, that one gets to
        let (mut homes, mut none) = (0, 0);
        for k in l.iter().copied().filter(|k| t.flat(*k).unwrap().home != u32::MAX).step_by((l.len() / 600).max(1)) {
            homes += 1;
            none += !crate::folk::spots(k).unwrap().iter().any(|s| s.sort == crate::folk::Sort::Bed) as u32;
        }
        println!("RESULT {homes} homes asked, {none} without a bed one can reach");
        assert!(none * 25 < homes);
        let (mut asked, mut shop, mut high, mut none) = (0, 0, 0, std::collections::BTreeMap::<String, (u32, u32)>::new());
        for k in l.iter().copied().step_by((l.len() / 1500).max(1)) {
            let f = t.flat(k).unwrap();
            asked += 1;
            let build = c.city.lots[f.lot as usize].build;
            let Some((_, way, out)) = way_out(k) else {
                if none.len() < 4 { say(k) }
                let e = none.entry(format!("{build:?}, {} shops, storey {}", c.walls.fronts(f.lot).len(), f.from.min(1))).or_insert((0, k)); e.0 += 1; continue };
            // no step of it higher than legs take, none further than one sees
            for w in way.windows(2) {
                let d = towns::off(w[0].at, w[1].at).length();
                assert!(d < 40.0, "{build:?} {k}: {d} m at once");
            }
            assert!(c.floor(c.mine(out)).is_some(), "{build:?} {k}: does not end on the street");
            shop += (c.walls.fronts(f.lot).len() == 1 && !way.is_empty()) as u32;
            high += (f.from > 0) as u32;
        }
        println!("RESULT {asked} of {} asked, {high} of them live upstairs, {shop} go through a shop; no way: {none:?}", l.len());
        assert!(none.values().map(|n| n.0).sum::<u32>() * 500 <= asked, "{none:?}");
    }
}
