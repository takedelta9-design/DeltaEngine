// What cannot be, in a world that has been made. Run it on one: WORLD=<its folder> cargo test --release cannot_be -- --nocapture
use super::*;
use std::collections::BTreeMap;

#[test]
fn a_made_world_has_nothing_that_cannot_be() {
    let Ok(w) = std::env::var("WORLD") else { return };
    let b = Book::read(Path::new(&w)).expect("nobody lives there");
    let mut bad: BTreeMap<&str, (usize, String)> = BTreeMap::new();
    let mut no = |what: &'static str, how: String| { let e = bad.entry(what).or_insert((0, how)); e.0 += 1; };
    let y = |d: i32| d as f32 / YEAR as f32;
    let (mut oldest, mut mothers, mut fathers, mut bride, mut worker) = (0.0f32, (99.0f32, 0.0f32), (99.0f32, 0.0f32), 99.0f32, 99.0f32);
    for p in 0..b.people as u32 {
        let (born, end) = (b.born(p), if b.alive(p) { TODAY } else { b.died(p) });
        if born > end { no("dies before born", format!("{p}")) }
        oldest = oldest.max(y(end - born));
        for m in b.parents(p) {
            let age = y(born - b.born(m));
            let r = if b.woman(m) { &mut mothers } else { &mut fathers };
            *r = (r.0.min(age), r.1.max(age));
            let gone = if b.alive(m) { TODAY } else { b.died(m) };
            if b.woman(m) && gone < born { no("born after the mother died", format!("{p} {}", born - gone)) }
            if !b.woman(m) && born - gone > 300 { no("born long after the father died", format!("{p} {}", born - gone)) }
        }
        let ms: Vec<u32> = b.parents(p).collect();
        if ms.len() == 2 && b.woman(ms[0]) == b.woman(ms[1]) { no("two parents of one sex", format!("{p}")) }
        if b.alive(p) && b.house(b.home(p)).to != ALIVE { no("lives in a house that is gone", format!("{p}")) }
    }
    // marriages in the order they were made
    let mut with: HashMap<u32, u32> = HashMap::new();
    for e in 0..b.events as u32 {
        let e = b.event(e);
        if e.1 != Kind::Wed as u32 { continue }
        let (d, a, c) = (e.0 as i32, e.3, e.4);
        for (me, other) in [(a, c), (c, a)] {
            bride = bride.min(y(d - b.born(me)));
            if !b.alive(me) && b.died(me) < d { no("married after death", format!("{me}")) }
            if b.parents(me).any(|m| m == other) { no("married to a parent", format!("{me} {other}")) }
            if b.parents(me).any(|m| b.parents(other).any(|n| n == m)) { no("married to a brother or sister", format!("{me} {other}")) }
            if let Some(q) = with.insert(me, other) { if b.alive(q) || b.died(q) > d { no("married twice at once", format!("{me}: {q} and {other}")) } }
        }
    }
    for k in 0..b.jobs as u32 {
        let x = b.spell(k);
        let f = b.shop(x.firm);
        worker = worker.min(y(x.from - b.born(x.who)));
        if x.to < x.from { no("job ends before it begins", format!("{k}")) }
        if !b.alive(x.who) && x.to > b.died(x.who) && x.from < b.died(x.who) && x.to > b.died(x.who) + 1 { no("works when dead", format!("{} {}", x.who, x.to.min(TODAY) - b.died(x.who))) }
        if !b.alive(x.who) && x.from > b.died(x.who) { no("hired when dead", format!("{}", x.who)) }
        if x.to > f.to && x.from < f.to && x.to > f.to + 1 { no("works for a business that has closed", format!("{}", x.who)) }
    }
    let mut live = vec![0u32; b.places.len()];
    (0..b.people as u32).filter(|p| b.alive(*p)).for_each(|p| live[b.house(b.home(p)).place as usize] += 1);
    for (i, q) in b.places.iter().enumerate() {
        if q.pop != live[i] { no("a place counts other people than live in it", format!("{i}: {} {}", q.pop, live[i])) }
        if !q.at.0.is_finite() || !q.at.1.is_finite() { no("a place nowhere", format!("{i}")) }
        for m in 0..5 {
            for w in 0..W {
                let v = b.market(i as u32, m, w);
                if !v.is_finite() || v < 0.0 || (m == 0 && q.pop > 0 && v == 0.0) { no("a market number that cannot be", format!("place {i} {m} {w}: {v}")) }
            }
        }
    }
    for r in &b.roads {
        if ![r.a.0, r.a.1, r.b.0, r.b.1, r.load].iter().all(|v| v.is_finite()) { no("a road nowhere", String::new()) }
    }
    for c in 0..b.cases as u32 {
        let c = b.case(c);
        if !b.alive(c.who) && b.died(c.who) < c.day { no("falls ill after death", format!("{}", c.who)) }
    }
    println!("{} people, oldest {oldest:.1}, mothers {:.1}..{:.1}, fathers {:.1}..{:.1}, youngest married {bride:.1}, youngest at work {worker:.1}", b.people, mothers.0, mothers.1, fathers.0, fathers.1);
    for (what, (n, how)) in &bad {
        println!("  {n} x {what} (first: {how})");
    }
    assert!(bad.is_empty(), "see above");
}

// every river runs down, or all but: a lake may stand a little over the node that flows into it. And none comes back to itself
#[test]
fn rivers_of_a_made_world_run_down() {
    let Ok(w) = std::env::var("WORLD") else { return };
    let get = |f: &str| std::fs::read(Path::new(&w).join(f)).expect(f);
    let (h, r) = (get("height.bin"), get("river.bin"));
    let n = 4096usize;
    assert!(h.len() == n * n * 4 && r.len() == n * n * 4);
    let word = |v: &[u8], i: usize| u32::from_le_bytes(v[i * 4..i * 4 + 4].try_into().unwrap());
    let level = |code: u32| code as f32 / 65535.0 * 6500.0 - 1500.0;
    let ground = |i: usize| level(word(&h, i) & 65535);
    let lake = |i: usize| (word(&h, i) >> 16 != 0).then(|| level(word(&h, i) >> 16));
    let way = |i: usize| (word(&r, i) >> 12 & 15) as usize;
    let surface = |i: usize| ground(i) - (word(&r, i) >> 24 & 127) as f32 * 0.06;
    const WAY: [(usize, usize); 9] = [(0, 0), (1, 0), (0, 1), (4095, 0), (0, 4095), (1, 1), (4095, 1), (4095, 4095), (1, 4095)];
    let next = |i: usize| (i / n + WAY[way(i)].1) % n * n + (i % n + WAY[way(i)].0) % n;
    let (mut up, mut worst) = (0, 0.0f32);
    let mut done = vec![0u32; n * n]; // of which walk it was part
    let mut cells = 0;
    for i in (0..n * n).filter(|i| way(*i) != 0) {
        cells += 1;
        let j = next(i);
        let water = if way(j) != 0 { surface(j) } else { lake(j).unwrap_or(ground(j).max(0.0)) };
        let rise = water - surface(i);
        worst = worst.max(rise);
        up += (rise > 2.0) as usize;
        let mut k = i;
        while way(k) != 0 && done[k] == 0 {
            done[k] = i as u32 + 1;
            k = next(k);
        }
        assert!(way(k) == 0 || done[k] != i as u32 + 1, "a river comes back to itself at cell {k}");
    }
    println!("{cells} cells of river, the steepest way up {worst:.2} m");
    assert_eq!(up, 0, "rivers run uphill");
}
