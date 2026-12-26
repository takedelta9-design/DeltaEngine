// What cannot be, in a world that has been made. Run it on one: WORLD=<its folder> cargo test --release cannot_be -- --nocapture
use super::*;
use std::collections::BTreeMap;

// DAYS=0,165,364,365,700: also on these days after the end of its history, which it then lives through
#[test]
fn a_made_world_has_nothing_that_cannot_be() {
    let Ok(w) = std::env::var("WORLD") else { return println!("SKIPPED: no WORLD") };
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
    let Ok(w) = std::env::var("WORLD") else { return println!("SKIPPED: no WORLD") };
    let library = std::env::var("LIBRARY").unwrap_or("../library".into());
    let Some(mut l) = crate::people::living::Living::read(Path::new(&w), Path::new(&library)) else { return println!("SKIPPED: no living.bin") };
    let first = l.new_year();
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
// Three years in one go are the same as one after the other, each written and read again, and days looked at in between.  WORLD=... LIBRARY=...
#[test]
fn years_go_by_alike() {
    let Ok(w) = std::env::var("WORLD") else { return println!("SKIPPED: no WORLD") };
    let w = Path::new(&w);
    let library = std::env::var("LIBRARY").unwrap_or("../library".into());
    let of = |f: &Path| crate::people::living::Living::of(f, w, Path::new(&library));
    let Some(mut a) = of(&w.join("living.bin")) else { return println!("SKIPPED: no living.bin") };
    let (one, two) = (w.join("years_one.bin"), w.join("years_two.bin"));
    a.write(&two).unwrap();
    let (first, mut told) = (a.year(), vec![]);
    assert!(a.goes_to(first + 3, &mut |y| { told.push(y.told()); true }));
    a.write(&one).unwrap();
    for y in 0..3 {
        let mut b = of(&two).unwrap();
        assert!(b.year() == first + y && b.book(b.new_year() + 200).is_some_and(|k| book::ad(k.today) == first + y) && b.city().is_some());
        // (whoever stops them is where he stopped)
        let (mut there, mut line) = (false, String::new());
        assert!(!b.goes_to(first + 9, &mut |y| { (there, line) = (true, y.told()); false }) && there && b.year() == first + y + 1);
        assert_eq!(line, told[y as usize]);
        b.write(&two).unwrap();
    }
    let same = std::fs::read(&one).unwrap() == std::fs::read(&two).unwrap();
    std::fs::remove_file(one).unwrap();
    std::fs::remove_file(two).unwrap();
    assert!(same && told.len() == 3, "not the same: {told:?}");
}
// The player sees to somebody's trouble in June: nothing of before changes, and something of what comes does.  WORLD=... LIBRARY=... MANY=6
#[test]
fn a_deed_changes_what_comes() {
    let Ok(w) = std::env::var("WORLD") else { return println!("SKIPPED: no WORLD") };
    let w = Path::new(&w);
    let library = std::env::var("LIBRARY").unwrap_or("../library".into());
    let living = || crate::people::living::Living::read(w, Path::new(&library));
    let Some(mut l) = living() else { return println!("SKIPPED: no living.bin") };
    let first = l.new_year();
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
// Somebody is killed in June who still had much before them that year: whatever has been stays, whoever is dead does nothing any more, and nothing
// that hung on them happens.  WORLD=... LIBRARY=... MANY=3 (of each kind), ALL=400 (as many on one day, in the end)
#[test]
fn a_death_leaves_a_gap() {
    use crate::people::fallen::{By, Fall};
    let Ok(w) = std::env::var("WORLD") else { return println!("SKIPPED: no WORLD") };
    let w = Path::new(&w);
    let library = std::env::var("LIBRARY").unwrap_or("../library".into());
    let living = || crate::people::living::Living::read(w, Path::new(&library));
    let Some(mut l) = living() else { return println!("SKIPPED: no living.bin") };
    let first = l.new_year();
    let many = |v: &str, n: usize| std::env::var(v).ok().and_then(|m| m.parse().ok()).unwrap_or(n);
    let day = first + many("DAY", 165) as i32;
    let days = [day + 1, day + 40, first + 365, first + 730];
    let a = l.book(day).unwrap();
    let usual: Vec<Book> = days.iter().map(|d| l.book(*d).unwrap()).collect();
    let y = &usual[2]; // all of the year, as it would have been
    let here = |p: &u32| (*p as usize) < a.people && a.known(*p) && a.alive(*p);
    let grown = |p: &u32| here(p) && a.age(*p, day) >= 18;
    let all: Vec<u32> = (0..a.people as u32).filter(here).collect();
    let after = |d: i32| d > day && d < first + 365;
    let spell = |k: u32| y.spell(k);
    let head = |b: &Book, f: u32, d: i32| b.staffed.of(f).iter().map(|k| b.spell(*k)).find(|x| x.boss && x.from <= d && x.to > d).map(|x| x.who);
    let mut kinds: Vec<(&str, Vec<u32>)> = vec![
        ("was to marry", (0..y.events as u32).map(|e| y.event(e)).filter(|e| e.1 == Kind::Wed as u32 && after(e.0 as i32)).flat_map(|e| [e.3, e.4]).filter(here).collect()),
        ("was to have a child", (0..y.people as u32).filter(|k| y.known(*k) && after(y.born(*k))).flat_map(|k| y.parents(k).collect::<Vec<_>>()).filter(here).collect()),
        ("was to move", all.iter().copied().filter(|p| y.alive(*p) && y.home(*p) != a.home(*p) && usual[0].home(*p) == a.home(*p)).collect()),
        ("was to begin somewhere", (0..y.jobs as u32).map(spell).filter(|x| x.who != NONE && after(x.from)).map(|x| x.who).filter(here).collect()),
        ("was to open a business", (0..y.jobs as u32).map(spell).filter(|x| x.who != NONE && x.boss && after(x.from) && y.shop(x.firm).from == x.from).map(|x| x.who).filter(here).collect()),
        ("was to die anyway", all.iter().copied().filter(|p| !y.alive(*p) && after(y.died(*p))).collect()),
        ("was to fall ill", (0..y.cases as u32).map(|c| y.case(c)).filter(|c| after(c.day)).map(|c| c.who).filter(here).collect()),
        ("was to buy or sell a house", (0..y.homes as u32).flat_map(|h| { let l = y.deals_of(h); (1..l.len()).filter(|i| l[*i].how == Got::Bought && after(l[*i].day)).flat_map(|i| [l[i].to, l[i - 1].to]).collect::<Vec<_>>() }).filter(|p| *p != NONE && here(p)).collect()),
        ("leads a business", (0..a.firms as u32).map(|f| (a.shop(f), head(&a, f, day - 1))).filter(|f| f.0.to == ALIVE).filter_map(|f| f.1).filter(here).collect()),
        ("has houses to let", (0..a.homes as u32).map(|h| a.held(h)).filter(|h| h.rent > 0.0 && h.owner != NONE).map(|h| h.owner).filter(here).collect()),
        ("has children and nobody else", all.iter().copied().filter(|p| { let l = a.lives(a.home(*p)); l.len() > 1 && grown(p) && l.iter().filter(|q| grown(q)).count() == 1 }).collect()),
        ("is a child", all.iter().copied().filter(|p| !grown(p)).collect()),
        ("is anybody", all.clone()),
    ];
    if let Ok(w) = std::env::var("KIND") { kinds.retain(|k| k.0.contains(&w)) }
    let (mut bad, n) = (false, many("MANY", 2));
    let say = |k: &str, l: &[u32]| println!("{k}: {}", l.iter().take(3).map(|p| format!("{} ({})", a.name(*p), a.age(*p, day))).collect::<Vec<_>>().join(", "));
    let mut rows: Vec<(String, Vec<u32>, bool)> = vec![];
    for (k, l) in &kinds {
        println!("{} of them {k}", l.len());
        l.iter().step_by((l.len() / n.max(1)).max(1)).take(n).enumerate().for_each(|(i, p)| rows.push((k.to_string(), vec![*p], i % 2 == 1)));
    }
    let crowd = many("ALL", 300);
    if crowd > 0 {
        let mut l: Vec<u32> = kinds.iter().flat_map(|k| k.1.iter().copied().step_by((k.1.len() * kinds.len() / crowd).max(1))).collect();
        l.sort();
        l.dedup();
        rows.push((format!("{} at once", l.len()), l, false));
    }
    for (k, who, late) in rows {
        say(&k, &who);
        let mut l = living().unwrap();
        who.iter().for_each(|p| l.fell(Fall { day, who: *p, how: By::Stranger, late }));
        let dead: std::collections::HashSet<u32> = who.iter().copied().collect();
        let gone = |p: u32| dead.contains(&p);
        let fell = |t: &str| t == "at the hands of a stranger";
        let cut = day + late as i32;
        let mut before = l.book(day).unwrap();
        let mut wrong: BTreeMap<&str, (usize, String)> = BTreeMap::new();
        let mut no = |what: &'static str, how: String| { let e = wrong.entry(what).or_insert((0, how)); e.0 += 1; };
        if before.ahead.weds.iter().any(|w| !late && (gone(w.0) || gone(w.1))) || before.ahead.moves.iter().any(|m| !late && gone(m.0)) { no("still has something to do today", String::new()) }
        bad |= gone_on(&a, &before);
        for (u, d) in usual.iter().zip(days) {
            let clock = std::time::Instant::now();
            let b = l.book(d).unwrap();
            let took = clock.elapsed().as_secs_f32();
            bad |= check(&b) | gone_on(&before, &b);
            for p in &who {
                if b.alive(*p) || b.died(*p) != day { no("is not dead, or died on another day", format!("{p} {}", b.died(*p) - day)) }
                if b.worked.of(*p).iter().map(|k| b.spell(*k)).any(|x| x.to > day || x.from >= cut) { no("works afterwards", format!("{p}")) }
                if b.kids.of(*p).iter().any(|k| b.known(*k) && b.born(*k) >= cut && (b.woman(*p) || b.born(*k) > day + 280)) { no("has a child afterwards", format!("{p}")) }
            }
            for e in (0..b.events as u32).map(|e| b.event(e)).filter(|e| e.0 as i32 >= cut && (gone(e.3) || e.4 != NONE && gone(e.4))) { no("something happens to them afterwards", format!("{e:?}")) }
            for h in 0..b.homes as u32 {
                if b.deals_of(h).iter().any(|d| d.day > day && gone(d.to)) { no("buys or rents afterwards", format!("{h}")) }
                if b.house(h).place != NONE && b.lives(h).iter().any(|p| gone(*p)) { no("still lives there", format!("{h}")) }
            }
            for f in 0..b.firms as u32 {
                if b.shop(f).place != NONE && b.shop(f).to == ALIVE && head(&b, f, d - 1).is_some_and(gone) { no("still leads a business", format!("{f}")) }
            }
            for c in (0..b.cases as u32).map(|c| b.case(c)).filter(|c| c.day >= cut && (gone(c.who) || gone(c.by))) { no("falls ill afterwards, or gives it to somebody", format!("{}", c.who)) }
            let k = b.past.as_ref().unwrap();
            // (whoever is called to them, buries them or wants a stone for them does so because they are dead: that is told of, and nothing else)
            let of_it = |t: &crate::people::book::past::Told| {
                let mut t = t;
                (0..60).any(|_| {
                    let it = gone(t.who) && t.day == day && fell(&k.texts[t.text as usize]);
                    if !it && t.because != NONE { t = &k.told[t.because as usize] }
                    it
                })
            };
            for t in k.told.iter().filter(|t| t.who != NONE && t.day >= cut) {
                let text = &k.texts[t.text as usize];
                if gone(t.who) && !fell(text) || (gone(t.by) || t.and != NONE && gone(t.and)) && !of_it(t) && b.pe(3, t.who) != NONE {
                    no("is told of afterwards", format!("day {}: {}: {text}", t.day - first, b.name(t.who)));
                }
            }
            if k.open.iter().any(|o| gone(o.who)) { no("still waits for help", String::new()) }
            // what was being built for them stays as it is, and is not finished
            for s in b.ahead.sites.iter().filter(|s| s.who.iter().any(|p| gone(*p))) {
                if s.over != day + 1 || s.begun > day { no("is still being built for them", format!("{s:?}")) }
            }
            let left = b.ahead.sites.iter().filter(|s| s.over != ALIVE).count();
            if left > 0 && who.len() == 1 { println!("    a building site is given up: {left}") }
            let life = |b: &Book, p: u32| if (p as usize) < b.people && b.known(p) { (b.died(p), b.home(p), b.pe(5, p), b.work(p, b.today - 1)) } else { (0, 0, 0, None) };
            let other = all.iter().filter(|p| !gone(**p) && life(u, **p) != life(&b, **p)).count();
            println!("  day {}: {other} others live another life ({took:.1} s)", d - first);
            if d == day + 1 && who.len() == 1 {
                for x in k.told.iter().filter(|t| t.who != NONE && t.day == day && gone(t.by)).take(4) { println!("    {}: {}", b.name(x.who), k.texts[x.text as usize].replace("{by}", &b.name(x.by))) }
                for x in (0..b.deals as u32).map(|k| b.deal(k)).filter(|x| x.day == day && x.how == Got::Left).take(3) { println!("    {} is left house {}", if x.to == NONE { "nobody".into() } else { b.name(x.to) }, x.home) }
                for x in b.worked.of(who[0]).iter().map(|k| b.spell(*k)).filter(|x| x.to == day) { let f = b.shop(x.firm); println!("    {}{}: {}", if x.boss { "led " } else { "worked at " }, b.firm(x.firm), if f.to != ALIVE { "closed".into() } else { head(&b, x.firm, day).map_or("nobody leads it".into(), |p| format!("{} leads it", b.name(p))) }) }
            }
            before = b;
        }
        bad |= tell(&wrong);
    }
    assert!(!bad, "see above");
}
// what was known one morning is still so on a later one, and nothing of what comes is known
pub(in crate::people) fn gone_on(a: &Book, b: &Book) -> bool {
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
            let came = b.happened.of(p).iter().map(|e| b.event(*e)).find(|e| e.1 == Kind::Came as u32).map(|e| e.0);
            if came.is_some_and(|d| d < a.today || d >= b.today) || came.is_none() && b.born(p) < a.today { no("born before today, but nobody knew", format!("{p} {}", b.born(p) - a.today)) }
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
    // (in the city a business has rooms: it goes elsewhere when it has outgrown them, or when the house comes down or burns, but not many of them do)
    let city = (0..b.places.len()).max_by_key(|p| b.places[*p].pop).unwrap() as u32;
    let (mut went, mut there) = (0, 0);
    for f in 0..b.firms as u32 {
        let (x, new) = (b.shop(f), f as usize >= a.firms || a.shop(f).place == NONE);
        if !new && x.place == city && x.to == ALIVE {
            went += (x.at != a.shop(f).at || x.way != a.shop(f).way || x.half != a.shop(f).half) as i32;
            there += 1;
            continue;
        }
        opened += (new && x.place != NONE) as usize;
        shut += (!new && a.shop(f).to == ALIVE && x.to != ALIVE) as usize;
        if x.place != NONE && (x.from >= b.today || x.to != ALIVE && x.to >= b.today) { no("a business of days to come", format!("{f}")) }
        if !new && (x.at != a.shop(f).at || x.way != a.shop(f).way) { no("a business has moved", format!("{f}")) }
        if !new && x.half != a.shop(f).half { no("a business has grown larger", format!("{f}")) }
    }
    // (at New Year houses come down and businesses look for more room: how many of these mornings lie between the two)
    let years = (b.today - 1) / YEAR - (a.today - 1) / YEAR;
    let burnt: i32 = b.news[a.news.len().min(b.news.len())..].iter().filter(|n| n.place == city).filter_map(|n| n.text.split_once(" to look for other rooms")?.0.split(' ').rev().nth(2)?.parse::<i32>().ok()).sum();
    if went > if a.today == b.today { 0 } else { 3 + burnt + there * years / 5 } { no("half the businesses of the city have moved", format!("{went} of {there}, {burnt} have lost their rooms in a fire")) }
    // (at the turn of a decade it is forgotten what nobody remembers)
    let forgets = (a.years + 1..=b.years).any(|y| y % 10 == 1);
    if let (Some(k), Some(l)) = (&a.past, &b.past) {
        // (by what it says: what is written down at the end of a year can stand in another place)
        let mut there: HashMap<(i32, u32, &str), i32> = HashMap::new();
        l.told.iter().filter(|h| h.who != NONE).for_each(|h| *there.entry((h.day, h.who, &l.texts[h.text as usize])).or_default() += 1);
        for h in k.told.iter().filter(|h| h.who != NONE) {
            // (how it went for those who live from gambling and the like is worked out when the year is over, by how everything stands then)
            if crate::people::doings::cards::ways().all.iter().any(|w| w.says == k.texts[h.text as usize]) { continue }
            let n = there.entry((h.day, h.who, &k.texts[h.text as usize])).or_default();
            *n -= 1;
            if *n < 0 && !forgets { no("something else has happened", format!("{}, day {}: {}", b.name(h.who), h.day, k.texts[h.text as usize])) }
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
pub(in crate::people) fn check(b: &Book) -> bool {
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
    // what the news says has burnt has burnt
    let mut fires: BTreeMap<(i32, u32), i32> = BTreeMap::new();
    b.news.iter().filter_map(|n| Some(((n.year, n.place), n.text.strip_prefix("Fire destroys ")?.split(' ').next()?.parse::<i32>().ok()?))).for_each(|(at, n)| *fires.entry(at).or_default() += n);
    let told: i32 = fires.values().sum();
    for h in 0..b.homes as u32 {
        for d in b.deals_of(h).iter().filter(|d| d.how == crate::people::homes::Got::Burnt) {
            *fires.entry((year(d.day), b.house(h).place)).or_default() -= 1;
        }
    }
    println!("{told} homes have burnt down");
    if let Some((at, n)) = fires.iter().find(|f| *f.1 > 0) { no("a fire that burnt less than is told", format!("{at:?}: {n}")) }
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
    let Ok(w) = std::env::var("WORLD") else { return println!("SKIPPED: no WORLD") };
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
