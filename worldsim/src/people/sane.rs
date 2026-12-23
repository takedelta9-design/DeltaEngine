// What cannot be, in a world that has been made. Run it on one: WORLD=<its folder> cargo test --release cannot_be -- --nocapture
use super::*;
use std::collections::BTreeMap;

// DAYS=0,165,364,365,700: also on these days after the end of its history, which it then lives through
#[test]
fn a_made_world_has_nothing_that_cannot_be() {
    let Ok(w) = std::env::var("WORLD") else { return };
    let w = Path::new(&w);
    let library = std::env::var("LIBRARY").unwrap_or("../library".into());
    let b = Book::read(w).expect("nobody lives there");
    let mut bad = check(&b);
    let (last, mut before) = (b.today, b);
    let mut l = crate::people::living::Living::read(w, Path::new(&library));
    for day in std::env::var("DAYS").unwrap_or_default().split(',').filter_map(|d| d.parse::<i32>().ok()) {
        let clock = std::time::Instant::now();
        let b = l.as_mut().expect("it has no living.bin").book(last + day).expect("it does not go on");
        println!("day {day}, in {:.1} s", clock.elapsed().as_secs_f32());
        bad |= check(&b) | gone_on(&before, &b);
        before = b;
    }
    assert!(!bad, "see above");
}
// What the game shows of a day while it lasts (ahead.rs) is what the book of the next morning tells of it.  WORLD=... LIBRARY=... AHEAD=165,166,350
#[test]
fn what_a_day_brings_comes_true() {
    let Ok(w) = std::env::var("WORLD") else { return };
    let library = std::env::var("LIBRARY").unwrap_or("../library".into());
    let Some(mut l) = crate::people::living::Living::read(Path::new(&w), Path::new(&library)) else { return println!("SKIPPED: no living.bin") };
    let first = crate::people::YEARS * YEAR;
    let mut open: HashMap<(u32, u32), crate::people::ahead::Site> = HashMap::new();
    let mut seen = [0; 6];
    let days: Vec<i32> = std::env::var("AHEAD").unwrap_or("165,166,190,330,366,400".into()).split(',').filter_map(|d| d.parse().ok()).collect();
    let (mut got, mut kept) = (HashMap::new(), vec![]);
    for day in days.iter().flat_map(|d| [*d, *d + 1]).collect::<std::collections::BTreeSet<_>>() {
        let b = l.book(first + day).expect("it does not go on");
        got.insert(day, b.ahead.clone());
        kept.push(day);
        // ---- yesterday's list, if that was looked at
        if let Some(a) = got.get(&(day - 1)) {
            let was = first + day - 1;
            for (p, q) in &a.weds {
                assert!(b.wed(*p) == Some(*q) || !b.alive(*p) || !b.alive(*q), "{} and {} did not marry", b.name(*p), b.name(*q));
            }
            for (p, from, to) in &a.moves {
                assert!(b.home(*p) == *to && from != to || !b.alive(*p), "{} did not move", b.name(*p));
            }
            let (weds, all) = (b.wed_on(was).len(), a.weds.len());
            assert!(weds == all, "day {day}: {weds} weddings, {all} were known of");
            for s in a.sites.iter().filter(|s| s.spot.from == was) {
                let k = if s.home != NONE { b.house(s.home) } else { b.shop(s.firm) };
                assert!(k.from == was && k.at == s.spot.at && k.way == s.spot.way && k.half == s.spot.half && k.place == s.spot.place, "{k:?} is not {s:?}");
                seen[5] += 1;
            }
            seen[0] += a.weds.len();
            seen[1] += a.moves.len();
        }
        let a = &b.ahead;
        for s in &a.sites {
            assert!(s.begun < s.spot.from && b.today <= s.spot.from && s.begun >= b.today / YEAR * YEAR && b.places[s.spot.place as usize].to > b.today, "{s:?}");
            assert!((s.home == NONE) != (s.firm == NONE) && s.who.iter().all(|p| b.known(*p)));
            // it does not change its mind within a year
            if let Some(o) = open.get(&(s.home, s.firm)) {
                assert!(o.spot.at == s.spot.at && o.spot.from == s.spot.from && o.begun == s.begun && o.by == s.by, "{o:?} became {s:?}");
            }
            // and nothing stands there
            for h in b.houses(s.spot.place).iter().filter(|h| b.house(**h).to > b.today) {
                let k = b.house(*h);
                assert!((k.at.0 - s.spot.at.0).hypot(k.at.1 - s.spot.at.1) > k.half.1.min(k.half.0) + s.spot.half.1.min(s.spot.half.0) - 0.3, "{s:?} is built into house {h}");
            }
            open.insert((s.home, s.firm), s.clone());
        }
        let sites: Vec<_> = a.sites.iter().filter(|s| s.begun <= b.today).collect();
        let by = sites.iter().filter(|s| s.by != NONE).count();
        let people = sites.iter().map(|s| s.who.len()).sum::<usize>();
        println!("day {day}: {} weddings, {} move ({} of them within a place), {} building sites ({by} by a builder, for {people} people) and {} to come, {} mend somebody's house", a.weds.len(), a.moves.len(),
            a.moves.iter().filter(|m| m.1 != NONE && b.house(m.1).place == b.house(m.2).place).count(), sites.len(), a.sites.len() - sites.len(), a.stints.len());
        let mut n: BTreeMap<String, usize> = BTreeMap::new();
        a.stints.iter().for_each(|s| *n.entry(b.job_name(s.card)).or_default() += 1);
        println!("   {n:?}");
        (seen[2], seen[3], seen[4]) = (seen[2] + a.sites.len(), seen[3] + a.stints.len(), seen[4] + 1);
    }
    println!("RESULT {seen:?}");
    assert!(seen[2] > 0 && seen[3] > 0);
}
fn bits(l: &[Bit]) -> String {
    l.iter().map(|b| match b { Bit::Say(t) | Bit::Link(t, _) => t.as_str() }).collect()
}
// The player sees to somebody's trouble in June: nothing of before changes, and something of what comes does.  WORLD=... LIBRARY=... MANY=6
#[test]
fn a_deed_changes_what_comes() {
    let Ok(w) = std::env::var("WORLD") else { return };
    let w = Path::new(&w);
    let library = std::env::var("LIBRARY").unwrap_or("../library".into());
    let living = || crate::people::living::Living::read(w, Path::new(&library));
    let Some(mut l) = living() else { return println!("SKIPPED: no living.bin") };
    let first = crate::people::YEARS * YEAR;
    let day = first + 165;
    let a = l.book(day).unwrap();
    let open = &a.past.as_ref().unwrap().open;
    let mut n = BTreeMap::new();
    for t in open { *n.entry(WHY[t.why as usize]).or_insert(0) += 1 }
    println!("{} wait for help on this morning: {n:?}", open.len());
    let mut town: HashMap<u32, usize> = HashMap::new();
    open.iter().for_each(|t| *town.entry(a.house(a.home(t.who)).place).or_default() += 1);
    println!("in {} of {} places, at most {:?} of {:?} people", town.len(), a.places.iter().filter(|p| p.to > day).count(), town.iter().max_by_key(|t| t.1).map(|t| t.1), town.iter().max_by_key(|t| t.1).map(|t| a.places[*t.0 as usize].pop));
    if std::env::var("LIST").is_ok() {
        let l = a.past.as_ref().unwrap();
        let mut n: BTreeMap<String, (usize, f32, i32)> = BTreeMap::new();
        for t in open { let e = n.entry(format!("{}: {}", l.cards.get(t.card as usize).map_or("rent", |c| c), l.texts[t.text as usize])).or_insert((0, t.days, t.till - t.since)); e.0 += 1 }
        let mut n: Vec<_> = n.into_iter().collect();
        n.sort_by_key(|x| std::cmp::Reverse(x.1 .0));
        n.iter().for_each(|(w, (n, d, long))| println!("LIST {n} x {w} ({d:.1} days, waits {long})"));
    }
    let words = |b: &Book, t: &past::Trouble| { let l = b.past.as_ref().unwrap(); format!("{} ({}), {}: {}", b.name(t.who), b.age(t.who, day), l.cards.get(t.card as usize).map_or("rent", |c| c), l.texts[t.text as usize]) };
    let usual: Vec<Book> = [166, 365, 730].iter().map(|d| l.book(first + d).unwrap()).collect();
    let many: usize = std::env::var("MANY").ok().and_then(|m| m.parse().ok()).unwrap_or(4);
    let mut bad = false;
    // (FOR=4: only those who are to be put out of the house, by the numbers in lives.rs)
    let of: Option<u8> = std::env::var("FOR").ok().and_then(|w| w.parse().ok());
    let one: Vec<&past::Trouble> = open.iter().filter(|t| t.days <= 6.0 && of.is_none_or(|w| w == t.why)).collect();
    println!("{} of them are for one pair of hands", one.len());
    for t in one.iter().step_by((one.len() / many.max(1)).max(1)).take(many) {
        let mut l = living().unwrap();
        l.did(crate::people::lives::Deed { day, who: t.who, what: t.what, since: t.since });
        println!("{} [{}]", words(&a, t), WHY[t.why as usize]);
        let then = l.book(day).unwrap();
        bad |= gone_on(&a, &then);
        for (u, d) in usual.iter().zip([166, 365, 730]) {
            let b = l.book(first + d).unwrap();
            let life = |b: &Book, p: u32| if (p as usize) < b.people && b.known(p) { (b.died(p), b.home(p), b.pe(5, p), b.work(p, b.today - 1)) } else { (0, 0, 0, None) };
            // (whoever is born after a difference has another number: those of the day itself are compared)
            let other: Vec<u32> = (0..a.people as u32).filter(|p| a.known(*p) && life(u, *p) != life(&b, *p)).collect();
            let (m, k) = (u.past.as_ref().unwrap(), b.past.as_ref().unwrap());
            let lines = |b: &Book, k: &past::Past| -> std::collections::HashSet<(i32, String)> { k.told.iter().filter(|h| h.who != NONE && h.day >= day).map(|h| (h.day, format!("{}: {}", b.name(h.who), k.texts[h.text as usize]))).collect() };
            let (x, y) = (lines(u, m), lines(&b, k));
            println!("  day {d}: {} live another life; {} things did not happen, {} others did", other.len(), x.difference(&y).count(), y.difference(&x).count());
            if d == 166 {
                assert!(k.open.iter().all(|o| (o.who, o.what, o.since) != (t.who, t.what, t.since)), "still waits");
                assert!(b.marks(t.who).iter().any(|l| bits(&l.bits).contains("a stranger ")) || b.carries(t.who).iter().any(|l| bits(&l.bits).contains("a stranger ")), "does not remember it");
            }
            if d == 365 {
                for l in b.carries(t.who).iter().filter(|l| l.day >= day) { println!("    carries: {}", bits(&l.bits)) }
                x.difference(&y).filter(|l| l.1.starts_with(&a.name(t.who))).take(3).for_each(|l| println!("    not: {} (day {})", l.1, l.0 - first));
                y.difference(&x).filter(|l| l.1.starts_with(&a.name(t.who))).take(3).for_each(|l| println!("    but: {} (day {})", l.1, l.0 - first));
            }
        }
    }
    assert!(!bad, "see above");
}
// what was known one morning is still so on a later one, and nothing of what comes is known
fn gone_on(a: &Book, b: &Book) -> bool {
    let mut bad: BTreeMap<&str, (usize, String)> = BTreeMap::new();
    let mut no = |what: &'static str, how: String| { let e = bad.entry(what).or_insert((0, how)); e.0 += 1; };
    let (mut born, mut died, mut moved, mut wed) = (0, 0, 0, 0);
    for p in 0..b.people as u32 {
        if !b.known(p) {
            if b.alive(p) || b.home(p) != NONE || b.parents(p).next().is_some() || !b.worked.of(p).is_empty() || !b.happened.of(p).is_empty() { no("something is known of somebody unborn", format!("{p}")) }
            continue;
        }
        if p as usize >= a.people || !a.known(p) {
            born += 1;
            if b.born(p) < a.today && b.pe(3, p) != NONE { no("born before today, but nobody knew", format!("{p} {}", b.born(p) - a.today)) }
            continue;
        }
        if !b.alive(p) && b.died(p) >= b.today { no("dies some day to come", format!("{p}")) }
        if a.alive(p) != (b.alive(p) || b.died(p) >= a.today) || !a.alive(p) && a.died(p) != b.died(p) { no("died on another day", format!("{p} {} {}", a.died(p), b.died(p))) }
        if a.name(p) != b.name(p) || a.born(p) != b.born(p) || a.pe(3, p) != b.pe(3, p) { no("is somebody else", format!("{p}")) }
        died += (a.alive(p) && !b.alive(p)) as usize;
        moved += (a.alive(p) && b.alive(p) && a.home(p) != b.home(p)) as usize;
        wed += (a.pe(5, p) == NONE && b.pe(5, p) != NONE) as usize;
    }
    let (mut built, mut opened, mut shut) = (0, 0, 0);
    for h in 0..b.homes as u32 {
        let (x, new) = (b.house(h), h as usize >= a.homes || a.house(h).place == NONE);
        built += (new && x.place != NONE) as usize;
        if x.place != NONE && (x.from >= b.today || x.to != ALIVE && x.to > b.today) { no("a house of days to come", format!("{h}")) }
        // whose it is follows from what has happened to it so far, and nothing of that is still to come
        let (k, l): (Vec<_>, Vec<_>) = (if new { vec![] } else { a.deals_of(h) }, b.deals_of(h));
        if l.iter().any(|d| d.day >= b.today) { no("a deal of days to come", format!("{h}")) }
        if l.len() < k.len() || k.iter().any(|d| !l.iter().any(|e| (e.day, e.to, e.how, e.price) == (d.day, d.to, d.how, d.price))) { no("a deal has gone or is another", format!("{h}")) }
        if x.place != NONE && x.to == ALIVE {
            let held = b.held(h);
            if l.iter().filter(|d| d.how.owns()).last().map_or(NONE, |d| d.to) != held.owner { no("belongs to somebody nobody sold it to", format!("{h}")) }
            if held.owner != NONE && !b.alive(held.owner) { no("belongs to somebody who is dead", format!("{h}")) }
            if held.rent > 0.0 && (b.lives(h).is_empty() || b.lives(h).contains(&held.owner)) { no("rent for an empty house or from the owner", format!("{h}")) }
            if held.empty.is_some() != b.lives(h).is_empty() || held.empty.is_some_and(|d| d >= b.today) { no("said to be empty, or not to be, and it is not so", format!("{h} {:?}", held.empty)) }
        }
        if !new && a.house(h).to == ALIVE && (far(x.at, a.house(h).at) > 0.4 || x.way != a.house(h).way) { no("a house has moved", format!("{h}")) } // (they are written down to a quarter of a metre)
    }
    for f in 0..b.firms as u32 {
        let (x, new) = (b.shop(f), f as usize >= a.firms || a.shop(f).place == NONE);
        opened += (new && x.place != NONE) as usize;
        shut += (!new && a.shop(f).to == ALIVE && x.to != ALIVE) as usize;
        if x.place != NONE && (x.from >= b.today || x.to != ALIVE && x.to >= b.today) { no("a business of days to come", format!("{f}")) }
        if !new && (x.at != a.shop(f).at || x.way != a.shop(f).way) { no("a business has moved", format!("{f}")) }
        if !new && x.half != a.shop(f).half { no("a business has grown larger", format!("{f}")) }
    }
    if let (Some(k), Some(l)) = (&a.past, &b.past) {
        // (by what it says: what is written down at the end of a year can stand in another place)
        let mut there: HashMap<(i32, u32, &str), i32> = HashMap::new();
        l.told.iter().filter(|h| h.who != NONE).for_each(|h| *there.entry((h.day, h.who, &l.texts[h.text as usize])).or_default() += 1);
        for h in k.told.iter().filter(|h| h.who != NONE) {
            let n = there.entry((h.day, h.who, &k.texts[h.text as usize])).or_default();
            *n -= 1;
            if *n < 0 { no("something else has happened", format!("{}, day {}: {}", b.name(h.who), h.day, k.texts[h.text as usize])) }
        }
        if l.told.iter().any(|t| t.who != NONE && t.day >= b.today) { no("something is told that is still to come", String::new()) }
    }
    if b.news.iter().filter(|n| n.year <= a.years).count() < a.news.len() { no("news has gone", String::new()) }
    println!("  since then {born} born, {died} died, {moved} live elsewhere, {wed} have married; {built} homes new, {opened} businesses opened, {shut} closed; {} news", b.news.len() - a.news.len().min(b.news.len()));
    tell(&bad)
}
const WHY: [&str; 5] = ["nobody comes", "cannot pay", "is afraid", "the landlord will not pay", "is to be put out"];
fn tell(bad: &BTreeMap<&str, (usize, String)>) -> bool {
    bad.iter().for_each(|(what, (n, how))| println!("  {n} x {what} (first: {how})"));
    !bad.is_empty()
}
fn check(b: &Book) -> bool {
    let mut bad: BTreeMap<&str, (usize, String)> = BTreeMap::new();
    let mut no = |what: &'static str, how: String| { let e = bad.entry(what).or_insert((0, how)); e.0 += 1; };
    let y = |d: i32| d as f32 / YEAR as f32;
    let (mut oldest, mut mothers, mut fathers, mut bride, mut worker) = (0.0f32, (99.0f32, 0.0f32), (99.0f32, 0.0f32), 99.0f32, 99.0f32);
    for p in (0..b.people as u32).filter(|p| b.known(*p)) {
        let (born, end) = (b.born(p), if b.alive(p) { b.today } else { b.died(p) });
        if born > end { no("dies before born", format!("{p}")) }
        oldest = oldest.max(y(end - born));
        for m in b.parents(p) {
            let age = y(born - b.born(m));
            let r = if b.woman(m) { &mut mothers } else { &mut fathers };
            *r = (r.0.min(age), r.1.max(age));
            let gone = if b.alive(m) { b.today } else { b.died(m) };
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
        if x.who == NONE { continue }
        let f = b.shop(x.firm);
        worker = worker.min(y(x.from - b.born(x.who)));
        if x.to < x.from { no("job ends before it begins", format!("{k}")) }
        if !b.alive(x.who) && x.to > b.died(x.who) && x.from < b.died(x.who) && x.to > b.died(x.who) + 1 { no("works when dead", format!("{} {}", x.who, x.to.min(b.today) - b.died(x.who))) }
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
    tell(&bad)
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
