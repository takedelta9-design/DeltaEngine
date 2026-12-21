// Water finds its way down: where every place drains to, how much passes, what it cuts and where it drops it.
use crate::grid::*;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

pub const ROUND: [(i32, i32, f32); 8] = [(1, 0, 1.0), (0, 1, 1.0), (-1, 0, 1.0), (0, -1, 1.0), (1, 1, 1.41421), (-1, 1, 1.41421), (-1, -1, 1.41421), (1, -1, 1.41421)];
pub fn beside(n: usize, i: usize, o: (i32, i32, f32)) -> usize {
    let m = n as i32 - 1;
    let (x, y) = ((i % n) as i32, (i / n) as i32);
    (((y + o.1) & m) * n as i32 + ((x + o.0) & m)) as usize
}
// water that is the sea: below its level, and not just a small hollow inland
pub fn ocean(h: &Field, sea: f32, least: f32) -> Vec<bool> {
    let n = h.n;
    let mut mark = vec![0u8; n * n];
    let mut out = vec![false; n * n];
    let mut line: Vec<u32> = vec![];
    for s in 0..n * n {
        if mark[s] != 0 || h.v[s] > sea {
            continue;
        }
        line.clear();
        line.push(s as u32);
        mark[s] = 1;
        let mut k = 0;
        while k < line.len() {
            let i = line[k] as usize;
            k += 1;
            for o in &ROUND[..4] {
                let j = beside(n, i, *o);
                if mark[j] == 0 && h.v[j] <= sea {
                    mark[j] = 1;
                    line.push(j as u32);
                }
            }
        }
        if line.len() as f32 > least * (n * n) as f32 {
            line.iter().for_each(|i| out[*i as usize] = true);
        }
    }
    out
}
pub struct Flow {
    pub to: Vec<u32>,    // where the water goes next; itself: the sea
    pub far: Vec<f32>,   // how far that is, in cells
    pub order: Vec<u32>, // from the sea up: everything comes after what it drains to
    pub fill: Field,     // the level at which water could leave
    pub lake: Vec<u32>,  // which lake it would stand in (the place where that runs over); none: dry
}
#[derive(PartialEq)]
struct Key(f32, u32);
impl Eq for Key {}
impl PartialOrd for Key {
    fn partial_cmp(&self, o: &Key) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Key {
    fn cmp(&self, o: &Key) -> std::cmp::Ordering {
        self.0.total_cmp(&o.0).then(self.1.cmp(&o.1))
    }
}
// wild: how much chance there is in the choice between two ways down
pub fn flow(h: &Field, sea: &[bool], level: f32, wild: f32, seed: u32) -> Flow {
    flow_to(h, sea, level, wild, seed, None)
}
// ponds: levels of waters without a way out (not a number: none); they take what comes, like the sea
pub fn flow_to(h: &Field, sea: &[bool], level: f32, wild: f32, seed: u32, ponds: Option<&[f32]>) -> Flow {
    let n = h.n;
    let none = u32::MAX;
    let mut to = vec![none; n * n];
    let mut fill = h.clone();
    let mut order: Vec<u32> = Vec::with_capacity(n * n);
    let mut heap = BinaryHeap::new();
    let mut pit: VecDeque<u32> = VecDeque::new();
    let mut seen = vec![false; n * n];
    let mut lake = vec![none; n * n];
    for i in 0..n * n {
        if sea[i] {
            let level = ponds.map_or(level, |p| if p[i].is_nan() { level } else { p[i] });
            (to[i], seen[i], fill.v[i]) = (i as u32, true, level);
            order.push(i as u32);
            if ROUND.iter().any(|o| !sea[beside(n, i, *o)]) {
                heap.push(Reverse(Key(level, i as u32)));
            }
        }
    }
    if heap.is_empty() {
        // no sea at all: the lowest place takes the water
        let i = (0..n * n).min_by(|a, b| h.v[*a].total_cmp(&h.v[*b])).unwrap();
        (to[i], seen[i]) = (i as u32, true);
        order.push(i as u32);
        heap.push(Reverse(Key(h.v[i], i as u32)));
    }
    loop {
        let i = match pit.pop_front() {
            Some(i) => i as usize,
            None => match heap.pop() { Some(Reverse(k)) => k.1 as usize, None => break },
        };
        if to[i] != i as u32 {
            order.push(i as u32);
        }
        let l = fill.v[i];
        for o in &ROUND {
            let j = beside(n, i, *o);
            if seen[j] {
                continue;
            }
            seen[j] = true;
            to[j] = i as u32;
            if h.v[j] <= l {
                fill.v[j] = l;
                if l > h.v[j] + 0.01 {
                    lake[j] = if lake[i] != none { lake[i] } else { i as u32 };
                }
                pit.push_back(j as u32);
            } else {
                heap.push(Reverse(Key(h.v[j], j as u32)));
            }
        }
    }
    // on open slopes: the steepest way
    let mut far = vec![1.0f32; n * n];
    let fl = &fill;
    let pick = |i: usize| -> (u32, f32) {
        let own = to[i] as usize;
        let l = fl.v[i];
        let mut best = (0.0f32, own as u32, 0.0f32);
        let (mut all, mut ways) = (0.0f32, [0.0f32; 8]);
        for (k, o) in ROUND.iter().enumerate() {
            let j = beside(n, i, *o);
            if j == own {
                best.2 = o.2;
            }
            let s = (l - fl.v[j]) / o.2;
            if s > 0.0 {
                ways[k] = s * s * s.sqrt();
                all += ways[k];
                if s > best.0 {
                    best = (s, j as u32, best.2);
                }
            }
        }
        // one of the ways down, the steeper the likelier
        if wild > 0.0 && all > 0.0 {
            let mut r = unit(hash2(i as i32, 77, seed)) * all;
            if let Some(k) = (0..8).find(|k| { r -= ways[*k]; r < 0.0 && ways[*k] > 0.0 }) {
                return (beside(n, i, ROUND[k]) as u32, ROUND[k].2);
            }
        }
        let j = best.1;
        let o = ROUND.iter().find(|o| beside(n, i, **o) == j as usize).map_or(1.0, |o| o.2);
        (j, o)
    };
    use rayon::prelude::*;
    let new: Vec<(u32, f32)> = (0..n * n).into_par_iter().map(|i| if to[i] == i as u32 { (i as u32, 1.0) } else { pick(i) }).collect();
    for (i, (j, d)) in new.into_iter().enumerate() {
        (to[i], far[i]) = (j, d);
    }
    Flow { to, far, order, fill, lake }
}
impl Flow {
    // everything that falls here and above
    pub fn gather(&self, own: &Field) -> Field {
        let mut q = own.clone();
        for i in self.order.iter().rev() {
            let (i, j) = (*i as usize, self.to[*i as usize] as usize);
            if i != j {
                q.v[j] += q.v[i];
            }
        }
        q
    }
}
// one step of cutting and dropping. soft: how easily the rock gives, for this length of time; q: water in cells of mean rain;
// returns what is carried into the sea, in metres over a cell
pub fn carve(h: &mut Field, w: &Flow, q: &Field, soft: &Field, sea: &[bool], drop: f32) -> Field {
    let n = h.n;
    let d = LONG / n as f32;
    let was = h.v.clone();
    for i in &w.order {
        let i = *i as usize;
        let j = w.to[i] as usize;
        if i == j || sea[i] || w.fill.v[i] > h.v[i] + 0.01 {
            continue;
        }
        let low = h.v[j].max(w.fill.v[j]);
        if h.v[i] <= low {
            continue;
        }
        let f = soft.v[i] * (q.v[i].max(0.0) * d * d).powf(0.45) / (w.far[i] * d);
        h.v[i] = (h.v[i] + f * low) / (1.0 + f);
    }
    // what is loose goes along, and stays where the water gets slow
    let mut load = Field::new(n, 0.0);
    let mut flat = vec![false; n * n];
    let mut beds = std::collections::HashMap::<u32, f64>::new();
    let mut out = Field::new(n, 0.0);
    for i in w.order.iter().rev() {
        let i = *i as usize;
        let j = w.to[i] as usize;
        if i == j {
            continue;
        }
        load.v[i] += (was[i] - h.v[i]).max(0.0);
        let all = load.v[i];
        if w.lake[i] != u32::MAX {
            // a lake keeps all of it
            *beds.entry(w.lake[i]).or_insert(0.0f64) += all as f64;
            continue;
        }
        let stay = {
            // on steep ground nothing stays
            let s = (h.v[i] - h.v[j]).max(0.0) / (w.far[i] * d);
            let k = drop * (0.012 / (0.012 + s)).powi(2);
            (all * k / (q.v[i].max(0.2) + k)).min(30.0)
        };
        let stay = stay.min(all);
        h.v[i] += stay;
        flat[i] = stay > 0.02 && (h.v[i] - h.v[j]).abs() < 0.010 * w.far[i] * d;
        if sea[j] {
            out.v[j] += all - stay;
        } else {
            load.v[j] += all - stay;
        }
    }
    // lakes silt up from their deepest places
    let mut cells = std::collections::HashMap::<u32, Vec<u32>>::new();
    for i in 0..n * n {
        if w.lake[i] != u32::MAX && beds.contains_key(&w.lake[i]) {
            cells.entry(w.lake[i]).or_default().push(i as u32);
        }
    }
    for (k, mut l) in cells {
        let much = beds[&k];
        l.sort_by(|a, b| h.v[*a as usize].total_cmp(&h.v[*b as usize]));
        let (mut sum, mut z) = (0.0f64, f64::MAX);
        for (j, i) in l.iter().enumerate() {
            let next = l.get(j + 1).map_or(1e9, |i| h.v[*i as usize] as f64);
            sum += h.v[*i as usize] as f64;
            // all of these filled to one level
            let top = (much + sum) / (j + 1) as f64;
            if top <= next {
                z = top;
                break;
            }
        }
        for i in l {
            let i = i as usize;
            h.v[i] = h.v[i].max((z as f32).min(w.fill.v[i]));
        }
    }
    // rivers on a plain do not stay in one bed: what they drop is spread about
    for _ in 0..2 {
        creep(h, 0.35, |i| flat[i] && !sea[i]);
    }
    out
}
// rivers build their land out into the sea: up to just below its level near the mouth, deeper further out
pub fn delta(h: &mut Field, sea: &[bool], level: f32, mut more: Field, rounds: usize) -> Field {
    let n = h.n;
    let mut laid = Field::new(n, 0.0);
    let shore = distance(n, |i| !sea[i]);
    let d = LONG / n as f32;
    for r in 0..rounds {
        let mut next = Field::new(n, 0.0);
        for i in 0..n * n {
            let m = more.v[i];
            if m <= 0.0 {
                continue;
            }
            if !sea[i] {
                next.v[i] += m;
                continue;
            }
            let top = level + 1.5 - (shore.v[i] - 1.0) * d * 0.0035 - 2.0 * (r > rounds / 2) as u32 as f32;
            let put = (top - h.v[i]).clamp(0.0, m * 0.5);
            h.v[i] += put;
            laid.v[i] += put;
            let rest = m - put;
            if rest < 0.01 {
                h.v[i] += rest;
                continue;
            }
            // on to where it is deeper, or further from land
            let mut w = [0.0f32; 8];
            for (k, o) in ROUND.iter().enumerate() {
                let j = beside(n, i, *o);
                w[k] = if sea[j] { ((h.v[i] - h.v[j]).max(0.0) * 0.1 + (shore.v[j] - shore.v[i] + 1.2).max(0.05) * 2.0) / o.2 } else { 0.0 };
            }
            let all: f32 = w.iter().sum();
            if all <= 0.0 {
                h.v[i] += rest.min(3.0);
                continue;
            }
            for (k, o) in ROUND.iter().enumerate() {
                next.v[beside(n, i, *o)] += rest * w[k] / all;
            }
        }
        more = next;
    }
    // the rest settles as mud far out
    let mud = more.blur(3.0);
    for i in 0..n * n {
        if sea[i] {
            let put = mud.v[i].min((level - 20.0 - h.v[i]).max(0.0));
            h.v[i] += put;
            laid.v[i] += put;
        }
    }
    laid
}
// slopes creep
pub fn creep(h: &mut Field, k: f32, only: impl Fn(usize) -> bool + Sync) {
    let o = h.clone();
    let n = h.n as i32;
    h.each(|i, v| {
        if only(i) {
            let (x, y) = (i as i32 % n, i as i32 / n);
            *v += k * ((o.at(x + 1, y) + o.at(x - 1, y) + o.at(x, y + 1) + o.at(x, y - 1)) * 0.2 + (o.at(x + 1, y + 1) + o.at(x - 1, y + 1) + o.at(x + 1, y - 1) + o.at(x - 1, y - 1)) * 0.05 - *v);
        }
    });
}
