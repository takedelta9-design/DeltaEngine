// A small world on level land, by the same rules as every other: one town that began in 1857, looked at in 1890
use super::line::{a_year, the_year, until};
use super::*;
use crate::people::book::sane::{check, gone_on};
use crate::people::book::Book;
use crate::people::doings::cards::key;
use std::path::Path;
use std::sync::OnceLock;

fn land() -> &'static Land {
    static L: OnceLock<Land> = OnceLock::new();
    L.get_or_init(|| {
        let n = 4096;
        let height = ((40.0 - crate::ground::LW_LOW) / crate::ground::LW_STEP) as u16;
        let all = |n: usize, v: f32| Field { n, v: vec![v; n * n] };
        Land { high: all(n, 40.0), wet: all(n, 0.0), crop: all(N, 0.6), site: all(N, 1.0), coast: vec![false; N * N], river: vec![true; N * N], warm: all(N, 11.0), rain: all(N, 800.0), tint: vec![[0.1, 0.2, 0.05, 0.5]; N * N], way: all(1024, 1.0), steep: all(N, 0.0), dug: vec![0; N * N], seed: 7, levels: vec![[height, 0]; n * n], nodes: vec![0; n * n] }
    })
}
// how it stands on the evening before New Year 1890
fn world() -> Sim<'static> {
    static W: OnceLock<Vec<u8>> = OnceLock::new();
    let kept = W.get_or_init(|| {
        let mut s = Sim::new(land());
        s.year = 1857 - FIRST + 1;
        s.regions.push(Region { at: (900.0, 1200.0), folk: 0, first: 0, pop: 0, wealth: 1.0, harvest: 1.0 });
        let day = s.now() + 120;
        let id = s.found((900.0, 1200.0), 0, NONE, 0, day);
        let mut d = s.dice(0x1a2d, 0, 0);
        s.ship(id, 0, 150, day, &mut d);
        // (it burns in their very first year)
        s.lives.minds.resize(s.all.len(), crate::people::lives::Mind::new());
        // (of the years before there is nothing to count)
        (s.pops, s.hits) = (vec![vec![]; s.year as usize - 1], vec![vec![]; s.year as usize - 1]);
        s.this_year();
        while s.year < 1890 - FIRST { s.goes_on() }
        s.keep()
    });
    Sim::again(land(), kept).unwrap()
}
// one year of it, with everything done before that day
struct Year { was: Sim<'static>, laid: town::Laid, first: i32 }
impl Year {
    fn new(was: Sim<'static>) -> Year {
        let mut then = was.clone();
        then.goes_on();
        let laid = town::Laid::of(&mut was.clone(), &then);
        let first = then.now();
        Year { was, laid, first }
    }
    fn then(&self, line: &Line, today: i32) -> Sim<'static> {
        a_year(&self.was, (&[], &[]), line, today)
    }
    fn book(&self, then: &Sim<'static>, today: i32) -> Book {
        let laid = self.laid.later(then);
        let mut now = then.clone().morning(&self.was, today);
        now.places.iter_mut().zip(&laid.at).for_each(|(p, q)| p.at = *q);
        living::Living::shown(&now, &laid, [0.0, 0.0, 4000.0], today).unwrap()
    }
}
fn begins(s: &Sim, day: i32) -> (Line, u32) {
    let mut line = Line::default();
    line.first(s, (&[], &[]), 1, day);
    let Some(Now::Plays(p)) = line.now.first().copied() else { panic!("nobody to begin with") };
    (line, p)
}
fn refused(s: &Sim, a: Act) -> Option<&'static str> {
    s.line.said.iter().find(|x| x.0 == a).map(|x| x.1)
}
// a day on which whatever has been known until then is what was known before, and what the act changes
fn goes_in(y: &Year, line: &Line, a: Act) -> (Sim<'static>, Option<&'static str>) {
    let before = y.then(line, a.day);
    let mut with = line.clone();
    with.does(a);
    let after = y.then(&with, a.day + 1);
    let no = refused(&after, a);
    let (m, n) = (y.book(&before, a.day), y.book(&after, a.day));
    assert!(!gone_on(&m, &n), "{a}: the morning before is another one");
    for d in [a.day + 1, y.first + YEAR] {
        let b = y.book(&after, d.min(y.first + YEAR));
        assert!(!check(&b) && !gone_on(&n, &b), "{a}: what cannot be, {} days later", d - a.day);
    }
    assert!(after.line.odd <= after.may_be_odd(), "{a}: {} came from nowhere", after.line.odd);
    if no.is_some() {
        // (but for what else they do on that day)
        let that = |s: &Sim| s.line.paid.iter().filter(|p| p.0 == a.day).copied().collect::<Vec<_>>();
        assert!(that(&after) == that(&y.then(line, a.day + 1)), "{a} was refused, and money moved");
    }
    (after, no)
}

#[test]
fn a_small_world() {
    let t = std::time::Instant::now();
    let s = world();
    println!("{} people in {} homes, {} businesses, {:.0} years' pay, {:.1} s", s.living.len(), s.homes.iter().filter(|h| h.to == ALIVE).count(), s.firms.iter().filter(|f| f.to == ALIVE).count(), s.money(), t.elapsed().as_secs_f32());
    assert!(s.living.len() > 100, "{} people", s.living.len());
    let y = Year::new(s);
    for day in [0, 90, 200] {
        let (line, p) = begins(&y.was, y.first + day);
        let then = y.then(&line, y.first + day + 1);
        let q = &then.all[p as usize];
        println!("day {day}: {} ({p}), {:.1}, {:.2} in the purse, {} at home, works: {}", then.called(p), then.age(p, y.first + day), then.purse_on(p, y.first + day), then.homes[q.home as usize].who.len(), q.job != NONE);
        assert!(then.line.said.is_empty(), "{:?}", then.line.said);
        assert!((21.0..27.0).contains(&then.age(p, y.first + day)) && q.owns.is_empty() && q.partner == NONE && q.died == ALIVE);
    }
}

// Each kind of thing one can do, on a day in the middle of the year: it is in the books from then on, the mornings before stay as they were, and money
// only goes from one to another
#[test]
fn what_is_done_goes_into_the_year() {
    use What::*;
    let y = Year::new(world());
    let (mut line, p) = begins(&y.was, y.first + 60);
    let day = y.first + 120;
    // (somebody with some money, so that there is something to be done with it)
    let then = y.then(&line, day);
    let now = then.clone().morning(&y.was, day);
    let place = now.place(p);
    let near: Vec<u32> = now.living.iter().copied().filter(|q| *q != p && then.all[*q as usize].died == ALIVE && now.place(*q) == place && now.age(*q, day) > 25.0).collect();
    let rich = near.iter().copied().max_by(|a, b| now.all[*a as usize].purse.total_cmp(&now.all[*b as usize].purse)).unwrap();
    let much = then.purse_on(rich, day) * 0.5;
    assert!(much > 0.5, "nobody has any money");
    let (s, no) = goes_in(&y, &line, Act::new(day, rich, Pays(Side::Person(p), much)));
    assert_eq!(no, None);
    // (whoever has more lives a little better all year long)
    assert!((s.purse_on(p, day) - then.purse_on(p, day) - much).abs() < 1e-3 + much * 0.03);
    line.does(Act::new(day, rich, Pays(Side::Person(p), much)));
    let mut seen: HashMap<&str, (usize, Vec<&str>)> = HashMap::new();
    let mut tries = |line: &mut Line, what: What, keep: bool| -> Option<Sim<'static>> {
        let a = Act::new(day + 3, p, what);
        let (s, no) = goes_in(&y, line, a);
        let t = a.to_string();
        let e = seen.entry(Box::leak(t.split(' ').nth(2).unwrap().to_string().into_boxed_str())).or_default();
        e.0 += no.is_none() as usize;
        e.1.extend(no);
        if no.is_none() && keep { line.does(a) }
        no.is_none().then_some(s)
    };
    // ---- people
    let single = near.iter().copied().find(|q| { let x = &now.all[*q as usize]; let me = &now.all[p as usize]; x.partner == NONE && x.same == me.same && (x.woman != me.woman) != me.same && !now.kin(p, *q) && then.all[*q as usize].partner == NONE });
    let tie = |s: &Sim, k: usize| s.lives.minds[near[k] as usize].tie(p);
    let before = y.then(&line, day + 4);
    let s = tries(&mut line, Helps(near[0]), true).unwrap();
    assert!(tie(&s, 0) > tie(&before, 0) + 0.1);
    let s = tries(&mut line, Wrongs(near[1]), true).unwrap();
    assert!(tie(&s, 1) < tie(&before, 1) - 0.1);
    if let Some(q) = single {
        assert!(tries(&mut line, Weds(q), false).is_none() || then.lives.minds[q as usize].tie(p) >= 0.3, "married somebody who hardly knew them");
        let mut l = line.clone();
        (0..3).for_each(|_| l.does(Act::new(day + 1, p, Helps(q))));
        let s = tries(&mut l, Weds(q), true).expect("no wedding");
        assert!(s.all[p as usize].partner == q && s.all[q as usize].partner == p && s.all[p as usize].home == s.all[q as usize].home);
        tries(&mut l, Child, false);
    }
    // ---- work
    let open: Vec<u32> = (0..then.firms.len() as u32).filter(|f| { let f = &then.firms[*f as usize]; f.to == ALIVE && f.from < day && f.place == place }).collect();
    let got: Vec<u32> = open.iter().copied().filter(|f| tries(&mut line, Works(*f), false).is_some_and(|s| { assert!(s.all[p as usize].job == *f && s.firms[*f as usize].staff.contains(&p)); true })).take(3).collect();
    println!("{} of {} businesses would have them", got.len(), open.len());
    if let Some(f) = got.first() { line.does(Act::new(day + 1, p, Works(*f))) }
    let s = tries(&mut line, Quits, false);
    assert!(s.is_none_or(|s| s.all[p as usize].job == NONE));
    // ---- a business
    let mut opened = None;
    for k in 0..trades::TRADES.len() {
        if opened.is_none() { opened = tries(&mut line, Opens(k as u8), true) }
    }
    let s = opened.expect("nothing can be opened here");
    let f = s.all[p as usize].job;
    assert!(s.firms[f as usize].owner == p && s.firms[f as usize].founder == p && s.firms[f as usize].from == day + 3);
    let a = Act::new(day + 5, p, Puts(f, 0.1));
    let (s2, no) = goes_in(&y, &line, a);
    assert!(no.is_some() || (s2.firms[f as usize].money - s.firms[f as usize].money - 0.1).abs() < 1e-3);
    let (s2, no) = goes_in(&y, &line, Act::new(day + 6, p, SellsFirm(f)));
    println!("the business is sold: {no:?}");
    assert!(no.is_some() || s2.firms[f as usize].owner != p);
    for f in open.iter().copied().filter(|f| then.leader(*f, day + 3).is_ok()).take(12) { tries(&mut line, BuysFirm(f), false); }
    // ---- a house
    let mut homes: Vec<(f32, u32)> = (0..then.homes.len() as u32).filter(|h| then.homes[*h as usize].place == place).filter_map(|h| then.price_asked(h, p, day + 3).ok().map(|v| (v, h))).collect();
    homes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    println!("{} houses for sale, from {:.2} on; {:.2} in the purse", homes.len(), homes.first().map_or(0.0, |h| h.0), s.purse_on(p, day + 3));
    for (_, h) in homes.iter().take(4) {
        if let Some(s) = tries(&mut line, Buys(*h), false) {
            assert!(s.homes[*h as usize].owner == p && s.all[p as usize].owns.contains(h));
            let mut l = line.clone();
            l.does(Act::new(day + 3, p, Buys(*h)));
            let (s, no) = goes_in(&y, &l, Act::new(day + 9, p, Moves(*h)));
            assert!(no.is_some() || s.all[p as usize].home == *h && s.homes[*h as usize].rent == 0.0);
            let (s, no) = goes_in(&y, &l, Act::new(day + 12, p, Sells(*h)));
            assert!(no.is_some() || s.homes[*h as usize].owner != p);
        }
    }
    for h in (0..then.homes.len() as u32).filter(|h| then.homes[*h as usize].place == place && then.homes[*h as usize].who.is_empty()).take(6) { tries(&mut line, Moves(h), false); }
    // ---- money, and what is not theirs
    let had = then.purse_on(near[2], day + 3);
    if let Some(s) = tries(&mut line, Takes { way: key("burglary"), of: Side::Person(near[2]), much: 0.05, left: FACE }, false) {
        assert!((had - s.purse_on(near[2], day + 3) - had.min(0.05)).abs() < 1e-3 && s.doings.cases.iter().any(|c| c.by == p) && s.lives.minds[near[2] as usize].tie(p) < 0.0);
    }
    tries(&mut line, Takes { way: key("burglary"), of: Side::Firm(open[0]), much: 0.05, left: 0 }, false);
    if let Some(s) = tries(&mut line, Borrows(Side::Person(rich), 0.2), true) { assert!((s.in_debt(p) - 0.2).abs() < 1e-4) }
    tries(&mut line, Repays(Side::Person(rich), 0.1), false);
    tries(&mut line, Gets { what: 7, worth: 0.1, price: 0.05, of: Side::Firm(open[0]) }, true);
    tries(&mut line, Gives { what: 7, price: 0.0, to: Side::Person(near[0]) }, false);
    tries(&mut line, Names([near[0], NONE, NONE]), true);
    let s = tries(&mut line, Kills(near[3], How::Killed, FACE), false).unwrap();
    assert!(s.all[near[3] as usize].died == day + 3);
    let s = tries(&mut line, Dies(How::Accident), false).unwrap();
    assert!(s.all[p as usize].died == day + 3 && !s.holds(p));
    let e = s.line.ends.last().unwrap();
    assert!(e.who == p && e.next == near[0] && e.to == [near[0]] && e.goes == Goes::Will);
    let mut l: Vec<_> = seen.into_iter().collect();
    l.sort();
    for (what, (n, no)) in &l { println!("{what}: {n} times; {no:?}") }
    for what in ["helps", "wrongs", "weds", "works", "opens", "takes", "names", "kills", "dies", "gets", "gives", "borrows", "repays"] {
        assert!(l.iter().any(|x| x.0 == what && x.1.0 > 0), "{what} never came to anything");
    }
}

// What is not theirs, by hand: whoever it is taken from has exactly that much less, nobody under 18 can be meant, and in the end somebody comes and
// asks. Whoever is locked up does nothing until they are free, and their business waits for them
#[test]
fn what_is_done_against_the_law_comes_up() {
    use What::*;
    let y = Year::new(world());
    let day = y.first + 20;
    let (line, p) = begins(&y.was, day);
    let then = a_year(&y.was, (&[], &[]), &line, day + 1);
    let way = key("burglary");
    let grown = |k: &u32| *k != p && then.all[*k as usize].died == ALIVE && then.age(*k, day) >= 25.0;
    let rich = then.living.iter().copied().filter(|k| grown(k)).max_by(|a, b| then.all[*a as usize].purse.total_cmp(&then.all[*b as usize].purse)).unwrap();
    let child = then.living.iter().copied().find(|k| (5.0..16.0).contains(&then.age(*k, day)) && then.all[*k as usize].died == ALIVE).unwrap();
    let (_, no) = goes_in(&y, &line, Act::new(day + 3, p, Takes { way, of: Side::Person(child), much: 0.1, left: 0 }));
    assert_eq!(no, Some("is a child"));
    assert!(goes_in(&y, &line, Act::new(day + 3, p, Takes { way: key("smuggling"), of: Side::Person(rich), much: 0.1, left: 0 })).1.is_some());
    // ---- nothing was left behind: the money is with them, and there is no case
    let had = |s: &Sim, k: u32| s.purse_on(k, day + 4);
    let (s, no) = goes_in(&y, &line, Act::new(day + 3, p, Takes { way, of: Side::Person(rich), much: 0.1, left: 0 }));
    let got = had(&s, p) - had(&then, p);
    assert!(no.is_none() && got > 0.01 && (had(&then, rich) - had(&s, rich) - got).abs() < 1e-3, "{no:?} {got}");
    assert!(s.doings.cases.iter().all(|c| c.by != p) && s.line.odd <= s.may_be_odd());
    // ---- a thing: they have it, and whom it is missing to has bought another
    let (s, no) = goes_in(&y, &line, Act::new(day + 3, p, Steals { way, what: 41, worth: 0.1, of: Side::Person(rich), left: 0 }));
    assert!(no.is_none() && s.line.things.iter().any(|t| t.who == p && t.what == 41 && (t.worth - got).abs() < 1e-4) && had(&then, rich) - had(&s, rich) > got * 0.9);
    // ---- seen, again and again, until somebody does something about it
    let mut line = line;
    for k in 0..8 {
        line.does(Act::new(day + 3 + k * 9, p, Takes { way, of: Side::Person(rich), much: 0.1, left: 0b1001001 }));
    }
    let mut s = y.was.clone();
    let mut locked = None;
    for _ in 0..6 {
        let was = std::mem::replace(&mut s, Sim::new(land()));
        s = the_year(&was, (&[], &[]), &mut line);
        assert_eq!(auto::wrong(&line, &was, &s), Vec::<String>::new());
        locked = (s.now()..s.now() + YEAR).find_map(|d| s.locked(p, d).map(|until| (d, until)));
        if locked.is_some() { break }
    }
    let cases: Vec<_> = s.doings.cases.iter().filter(|c| c.by == p).collect();
    println!("{} cases, {} of them settled; locked up: {locked:?}", cases.len(), cases.iter().filter(|c| c.to != ALIVE).count());
    let (from, until) = locked.expect("eight burglaries with a face, a hand and the goods, and nobody was ever punished");
    assert!(until > from + 60 && s.has_record(p, from + 1) && s.all[p as usize].job == NONE);
    let t = s.halts(p, from);
    assert!(t.iter().any(|t| t.text.contains("prison")) && (until > s.now() + YEAR - 1 || t.iter().any(|t| t.day == until && t.text.contains("free"))), "{:?}", t.iter().map(|t| &t.text).collect::<Vec<_>>());
    // (the same year once more, with something they would do in there)
    let f = (0..s.firms.len() as u32).find(|f| s.firms[*f as usize].to == ALIVE).unwrap();
    let mut l2 = line.clone();
    let a = Act::new(from + 2, p, Works(f));
    l2.does(a);
    let mut before = y.was.clone();
    let mut l3 = Line { now: vec![Now::Plays(p)], lives: line.lives[..1].to_vec(), acts: l2.acts.clone(), ..Default::default() };
    while before.now() + 2 * YEAR <= from { before = the_year(&before, (&[], &[]), &mut l3) }
    assert!(a_year(&before, (&[], &[]), &l2, from + 3).line.said.contains(&(a, "is locked up")));
}

// The other ways: what they bring comes from those who buy, from the place or from outside, more by whoever knows more of it, and less and less for
// doing it every day
#[test]
fn other_ways_by_hand() {
    use What::*;
    let y = Year::new(world());
    let day = y.first + 20;
    let (line, p) = begins(&y.was, day);
    let then = a_year(&y.was, (&[], &[]), &line, day + 1);
    let mut n = 0;
    for w in crate::people::doings::cards::ways().all.iter().filter(|w| !w.victims() && w.there_in(then.year)) {
        let mut line = line.clone();
        let rich = then.living.iter().copied().max_by(|a, b| then.all[*a as usize].purse.total_cmp(&then.all[*b as usize].purse)).unwrap();
        line.does(Act::new(day + 1, rich, Pays(Side::Person(p), (w.stake.0 * 1.5 + 0.1).min(then.all[rich as usize].purse * 0.4))));
        let start = a_year(&y.was, (&[], &[]), &line, day + 5);
        let mut has = vec![start.purse_on(p, day + 5)];
        for k in 0..30 {
            let (s, no) = goes_in(&y, &line, Act::new(day + 5 + k, p, Does { way: w.key, stake: w.stake.0, went: 200, left: 0 }));
            if no.is_some() { break }
            line.does(Act::new(day + 5 + k, p, Does { way: w.key, stake: w.stake.0, went: 200, left: 0 }));
            has.push(s.purse_on(p, day + 6 + k));
            assert!(s.line.odd <= s.may_be_odd() && s.ledger.odd <= y.was.ledger.odd, "{}: {}", w.way, s.line.odd);
        }
        println!("{}: {} times, {:.3} and in the end {:.3}", w.way, has.len() - 1, has.get(2).map_or(0.0, |b| b - has[1]), has[has.len() - 1] - has[0]);
        if has.len() > 25 {
            n += 1;
            let (first, last) = (has[2] - has[1], has[has.len() - 1] - has[has.len() - 2]);
            assert!(first.abs() < 1e-3 || last < first.max(0.0) + 1e-3, "{}: {first} and then {last}", w.way);
        }
    }
    assert!(n >= 2, "only {n} of them can be done here");
}

// While time passes they go on as they did. It is what they did on their own days, or what was said by hand, and it never decides what only the player
// decides
#[test]
fn time_passes_as_they_live() {
    use What::*;
    let y = Year::new(world());
    let day = y.first + 95;
    let (mut line, p) = begins(&y.was, day);
    assert_eq!(line.habits(p, day), Habits::default());
    let s = &y.was;
    let friend = s.living.iter().copied().find(|k| *k != p && s.place(*k) == s.place(p) && s.age(*k, day) >= 20.0 && s.all[*k as usize].died == ALIVE).unwrap();
    (0..3).for_each(|k| line.does(Act::new(day + k * 7, p, Meets(friend))));
    let h = line.habits(p, day + 20);
    assert!(h.evenings == [friend, NONE] && h.side == 0, "{h:?}");
    // ---- the acts of the rest of the year, and what is left of them when time stops
    let today = Act::new(day + 20, p, Quits);
    line.does(today);
    line.goes_by(&y.was, p, day + 20);
    assert!(line.acts.contains(&today) && line.acts.iter().any(|a| a.what == Plays), "what was done by hand is gone");
    line.acts.retain(|a| *a != today);
    let own = |l: &Line| l.acts.iter().filter(|a| a.day >= day + 20).copied().collect::<Vec<Act>>();
    assert!(own(&line).len() > 5 && own(&line).iter().all(|a| a.who == p && a.what == Meets(friend) && a.day < y.first + YEAR), "{:?}", own(&line));
    line.stays(p, day + 90);
    assert!(own(&line).iter().all(|a| a.day < day + 90) && !own(&line).is_empty());
    // ---- by hand: everything there is, for somebody who can pay for it
    let rich = s.living.iter().copied().filter(|k| s.all[*k as usize].died == ALIVE && (25.0..50.0).contains(&s.age(*k, day))).max_by(|a, b| s.all[*a as usize].purse.total_cmp(&s.all[*b as usize].purse)).unwrap();
    for w in crate::people::doings::cards::ways().all.iter().filter(|w| w.there_in(s.year + 1)) {
        for money in MONEYS {
            let l = s.by_habit(rich, Habits { evenings: [friend, NONE], money, side: w.key, often: true }, day, y.first + YEAR);
            assert!(l.iter().all(|a| a.day >= day && a.day < y.first + YEAR && matches!(a.what, Meets(_) | Repays(..) | Buys(_) | Puts(..) | Takes { .. } | Does { .. })), "{}: {l:?}", w.way);
            assert!(l.iter().any(|a| matches!(a.what, Takes { way, .. } | Does { way, .. } if way == w.key)), "{}: nothing of it", w.way);
        }
    }
    // ---- and a saved game keeps how they live
    line.lives_so(p, h);
    assert_eq!(line.to_string().parse::<Line>().unwrap().habits(p, day), h);
}

// The first life begins on the first morning of the game, not at New Year, and nobody who was up before that notices
#[test]
fn a_life_begins_on_its_first_day() {
    let y = Year::new(world());
    let day = y.first + 95;
    let (line, p) = begins(&y.was, day);
    assert!(line.lives[0].from == day && line.acts == [Act::new(day, p, What::Plays)]);
    let (before, after) = (y.then(&line, day), y.then(&line, day + 1));
    assert!(!before.holds(p) && after.holds(p) && after.line.said.is_empty());
    let m = y.book(&before, day);
    assert!(!gone_on(&m, &y.book(&after, day)));
    // (what they are is what the book of that morning says)
    let q = &before.clone().morning(&y.was, day).all[p as usize];
    assert!((q.home, q.job) == { let q = &after.clone().morning(&y.was, day + 1).all[p as usize]; (q.home, q.job) });
}
// Whoever takes work in January has a year's pay for it at the end, and whoever gives it up has none from then on; a business is paid for once
#[test]
fn money_comes_from_the_day_on() {
    use What::*;
    let mut y = Year::new(world());
    let (line, p) = begins(&y.was, y.first);
    // (they have something put by: whoever runs out of money lives on less, and there would be nothing to measure it by)
    y.was.all[p as usize].purse += 0.6;
    let end = |line: &Line| y.then(line, y.first + YEAR);
    let none = { let mut l = line.clone(); if y.then(&l, y.first + 1).all[p as usize].job != NONE { l.does(Act::new(y.first, p, Quits)) } l };
    let (idle, place) = (end(&none), y.was.place(p));
    assert!(idle.all[p as usize].job == NONE && idle.line.said.is_empty(), "{:?}", idle.line.said);
    let open = (0..idle.firms.len() as u32).filter(|f| { let g = &idle.firms[*f as usize]; g.to == ALIVE && g.from < y.first && g.place == place });
    let day = y.first + 2;
    let (l, works, f) = open.map(|f| { let mut l = none.clone(); l.does(Act::new(day, p, Works(f))); let s = end(&l); (l, s, f) }).find(|x| x.1.line.said.is_empty()).expect("nobody takes them on");
    let rate = |s: &Sim, job: u32| s.day_of(p, job).left;
    // (as good at it as they were on that day: a year of it makes them better)
    let much = (rate(&idle, f) - rate(&idle, NONE)) * (YEAR - 2) as f32;
    let got = works.all[p as usize].purse - idle.all[p as usize].purse;
    println!("a year at {}: {got:.3} more, and by the day {much:.3}", works.firm(f));
    assert!(much > 0.05 && got > 0.05 && (got - much).abs() < 0.05 * much, "{got} and {much}");
    // half of it by the middle of the year, nothing on the first day
    let has = |s: &Sim, d: i32| s.purse_on(p, y.first + d);
    assert!((has(&works, 2) - has(&idle, 2)).abs() < 0.01 && ((has(&works, 184) - has(&idle, 184)) / got - 0.5).abs() < 0.05);
    // and no more of it from the day on which they stop
    let mut l2 = l.clone();
    l2.does(Act::new(y.first + 184, p, Quits));
    let s = end(&l2);
    assert!(s.line.said.is_empty() && ((s.all[p as usize].purse - idle.all[p as usize].purse) / got - 0.5).abs() < 0.05);
    // ---- a business
    let rich = idle.living.iter().copied().filter(|q| *q != p && idle.all[*q as usize].died == ALIVE).max_by(|a, b| idle.purse_on(*a, day).total_cmp(&idle.purse_on(*b, day))).unwrap();
    let opens = |much: f32| (0..trades::TRADES.len()).map(|k| {
        let mut l = none.clone();
        l.does(Act::new(day, rich, Pays(Side::Person(p), much)));
        let had = y.then(&l, day + 1).purse_on(p, day);
        l.does(Act::new(day, p, Opens(k as u8)));
        (had, y.then(&l, day + 1))
    }).find(|x| x.1.line.said.is_empty());
    let (had, s) = opens(0.6).expect("nothing can be opened");
    let f = s.all[p as usize].job;
    let stake = had - s.purse_on(p, day);
    println!("a business costs {stake:.3} of {had:.3}, and {:.3} are in the till", s.firms[f as usize].money);
    assert!((stake - (had * 0.6).min(0.5)).abs() < 0.01 && (s.firms[f as usize].money - 0.5).abs() < 0.01 && s.line.odd <= s.may_be_odd());
    assert!(has(&idle, 2) > 0.25 || opens(0.01).is_none(), "a business without any money");
}

// ---- A death, and who comes after it
struct After { y: Year, line: Line, p: u32, with: u32, day: i32 }
// somebody who is played, with money, a house, a business and somebody they are married to, in April
fn somebody() -> After {
    use What::*;
    let y = Year::new(world());
    let (mut line, p) = begins(&y.was, y.first + 10);
    let day = y.first + 20;
    let then = y.then(&line, day);
    let now = then.clone().morning(&y.was, day);
    let (place, me) = (now.place(p), &now.all[p as usize]);
    let near: Vec<u32> = now.living.iter().copied().filter(|q| *q != p && then.all[*q as usize].died == ALIVE && now.place(*q) == place && now.age(*q, day) > 19.0).collect();
    let mut rich = near.clone();
    rich.sort_by(|a, b| then.purse_on(*b, day).total_cmp(&then.purse_on(*a, day)).then(a.cmp(b)));
    rich.iter().take(4).for_each(|q| line.does(Act::new(day, *q, Pays(Side::Person(p), then.purse_on(*q, day) * 0.9))));
    let with = near.iter().copied().find(|q| { let x = &now.all[*q as usize]; !rich[..4].contains(q) && x.partner == NONE && x.same == me.same && (x.woman != me.woman) != me.same && !now.kin(p, *q) && then.all[*q as usize].partner == NONE && now.age(*q, day) < 40.0 }).expect("nobody to marry");
    (0..3).for_each(|k| line.does(Act::new(day + k, p, Helps(with))));
    line.does(Act::new(day + 5, p, Weds(with)));
    let k = (0..trades::TRADES.len()).find(|k| { let mut l = line.clone(); let a = Act::new(day + 6, p, Opens(*k as u8)); l.does(a); refused(&y.then(&l, day + 7), a).is_none() }).expect("nothing can be opened");
    line.does(Act::new(day + 6, p, Opens(k as u8)));
    let then = y.then(&line, day + 7);
    let mut homes: Vec<(f32, u32)> = (0..then.homes.len() as u32).filter_map(|h| then.price_asked(h, p, day + 7).ok().map(|v| (v, h))).collect();
    homes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    line.does(Act::new(day + 7, p, Buys(homes[0].1)));
    let then = y.then(&line, day + 8);
    assert!(then.line.said.is_empty(), "{:?}", then.line.said);
    After { y, line, p, with, day: day + 60 }
}
#[test]
fn everything_goes_to_whoever_comes_after() {
    use What::*;
    let a = somebody();
    let before = a.y.then(&a.line, a.day);
    let (riches, purse) = (before.riches(a.p), before.purse_on(a.p, a.day));
    let firm = before.all[a.p as usize].job;
    let owns = before.all[a.p as usize].owns.clone();
    println!("{} has {riches:.2}, {purse:.2} of it in the purse, {} houses", before.called(a.p), owns.len());
    assert!(!owns.is_empty() && before.firms[firm as usize].owner == a.p);
    let stranger = before.living.iter().copied().find(|q| *q != a.p && *q != a.with && before.age(*q, a.day) > 30.0 && before.all[*q as usize].died == ALIVE && before.place(*q) == before.place(a.p)).unwrap();
    // without a will: whom they are married to. With one: whoever stands in it
    for (will, next) in [(None, a.with), (Some(stranger), stranger)] {
        let mut line = a.line.clone();
        line.does(Act::new(a.day - 3, a.p, Borrows(Side::Place(before.place(a.p)), 0.01)));
        if let Some(k) = will { line.does(Act::new(a.day - 2, a.p, Names([k, NONE, NONE]))) }
        let heir = a.y.then(&line, a.day);
        let had = heir.purse_on(next, a.day);
        line.does(Act { late: true, ..Act::new(a.day, a.p, Dies(How::Accident)) });
        let then = until(&a.y.was, (&[], &[]), &mut line, a.day + 1);
        assert_eq!(line.now, [Now::Plays(next)]);
        let e = then.line.ends.last().unwrap();
        assert!(e.who == a.p && e.day == a.day && e.to == [next] && e.next == next && e.houses as usize == owns.len() && e.firms == 1, "{} {:?} {}", e.next, e.goes, e.houses);
        assert!(owns.iter().all(|h| then.homes[*h as usize].owner == next), "a house has gone elsewhere");
        assert!(then.firms[firm as usize].to == ALIVE && then.firms[firm as usize].owner == next, "the business has gone elsewhere: {} until {}, led by {}, for {:?}, next has {} and works at {}", then.firm(firm), then.firms[firm as usize].to, then.firms[firm as usize].owner, then.line.trust, then.age(next, a.day), then.all[next as usize].job);
        let q = &then.all[a.p as usize];
        assert!(q.purse == 0.0 && q.owns.is_empty() && then.line.debts.iter().all(|d| d.who != a.p));
        // (they are played from the next morning on, with all of it in their purse)
        assert!((then.purse_on(next, a.day + 1) - had - e.purse).abs() < 0.02 + e.purse * 1e-3, "{} and {} are not {}", had, e.purse, then.purse_on(next, a.day + 1));
        let year = a.y.then(&line, a.y.first + YEAR);
        assert!(auto::wrong(&line, &a.y.was, &year).is_empty(), "{:?}", auto::wrong(&line, &a.y.was, &year));
        for d in [a.day, a.day + 1, a.day + 30, a.y.first + YEAR] {
            assert!(!check(&a.y.book(&year, d)));
        }
        // ---- somebody else is chosen, and it is as if the will had said so
        let mut l = line.clone();
        let other = if next == a.with { stranger } else { a.with };
        assert!(l.goes_on_as(0, other, a.y.first));
        let then = until(&a.y.was, (&[], &[]), &mut l, a.day + 1);
        assert_eq!(l.now, [Now::Plays(other)]);
        assert!(l.lives.len() == 2 && then.line.ends.len() == 1 && owns.iter().all(|h| then.homes[*h as usize].owner == other));
    }
}
#[test]
fn a_child_grows_up_first_and_has_all_of_it() {
    let a = somebody();
    // a child of their own, and another one later
    let mut line = a.line.clone();
    let mut s = a.y.was.clone();
    let mut tries = 0;
    let kids = |s: &Sim| s.heirs_of_body(a.p, s.now() + YEAR);
    while kids(&s).len() < 2 {
        let start = s.now() + YEAR;
        for d in [70, 100, 130] { line.does(Act::new(start + d, a.p, What::Child)) }
        s = the_year(&s, (&[], &[]), &mut line);
        tries += 1;
        assert!(tries < 25 && s.holds(a.p), "no children in {tries} years, {:?}", s.line.said);
    }
    let l = kids(&s);
    println!("{} children after {tries} years: {:?}", l.len(), l.iter().map(|k| s.called(*k)).collect::<Vec<_>>());
    // both parents die: the other one first
    let day = s.now() + YEAR + 40;
    line.does(Act::new(day, a.with, What::Dies(How::Fever)));
    line.does(Act::new(day + 20, a.p, What::Dies(How::Fever)));
    let owns = { let t = a_year(&s, (&[], &[]), &line, day + 20); assert!(t.all[a.with as usize].died == day); t.all[a.p as usize].owns.clone() };
    s = the_year(&s, (&[], &[]), &mut line);
    assert_eq!(line.now, [Now::Waits(l[0])], "the eldest comes first: {:?}, they like them {:.2}", l.iter().map(|k| (s.called(*k), s.all[*k as usize].born, s.all[*k as usize].died)).collect::<Vec<_>>(), s.lives.minds[l[0] as usize].tie(a.p));
    assert!(owns.iter().all(|h| s.homes[*h as usize].owner == l[0]), "without a will all of it goes to one");
    let e = s.line.ends.last().unwrap().clone();
    assert!(e.to == [l[0]] && e.goes == Goes::Children);
    let purse = s.all[l[0] as usize].purse;
    let mut years = 0;
    while line.now == [Now::Waits(l[0])] {
        assert!(s.all[l[0] as usize].owns.len() >= owns.len(), "a house of a child is gone");
        s = the_year(&s, (&[], &[]), &mut line);
        assert!(auto::wrong(&line, &s, &s).is_empty(), "{:?}", auto::wrong(&line, &s, &s));
        years += 1;
        assert!(years < 25);
    }
    println!("after {years} years: {:?}, {:.2} in the purse then, {:.2} now; {}", line.now, purse, s.all[l[0] as usize].purse, s.tells_life(&line, 0, s.now() + YEAR));
    // (a child can die, too. Then it is the next one)
    let Now::Plays(k) = line.now[0] else { return assert!(matches!(line.now[0], Now::Unborn { .. } | Now::Waits(_))) };
    let start = s.now() + YEAR;
    assert!((21.0..22.1).contains(&s.age(k, start)));
    let own = a_year(&s, (&[], &[]), &line, start + 1).purse_on(k, start);
    // (they have lived on it since their birthday)
    assert!(k != l[0] || own >= e.purse * 0.9, "of {} only {own} is left", e.purse);
}
// A life of its own accord until its end, with some money all the time: the New Year before the year they died in, the line, who, and what was left
fn dies_of_itself() -> (Sim<'static>, Line, u32, Passing) {
    let mut s = world();
    let (mut line, p) = begins(&s, s.now() + YEAR);
    loop {
        s.all[p as usize].purse = s.all[p as usize].purse.max(12.0);
        let was = s.clone();
        s = the_year(&s, (&[], &[]), &mut line);
        if let Some(e) = s.line.ends.last().cloned() {
            line.now[0] = Now::Plays(p);
            return (was, line, p, e);
        }
        assert!(s.age(p, s.now()) < 110.0, "they never die");
    }
}
// Nobody who is played dies out of the blue: it can be seen days before, on every one of those mornings, and something can be done about it
#[test]
fn there_is_a_warning() {
    let (was, mut line, p, e) = dies_of_itself();
    let start = was.now() + YEAR;
    let year = |line: &Line, day: i32| a_year(&was, (&[], &[]), line, day);
    let sign = year(&line, e.day).halts(p, start).into_iter().find(|h| h.text.starts_with("Take care"));
    println!("{} dies on day {} of the year, {sign:?}", was.called(p), e.day - start);
    // (none this year: it was there on New Year's Day)
    let from = sign.map_or(start, |h| h.day);
    assert!(e.day >= from + 2 || from == start);
    for d in [from, e.day - 1, e.day] {
        assert!(d < from || year(&line, d).signs(d).any(|o| o.who == p && !o.tried), "nothing can be seen {} days before", e.day - d);
    }
    assert!(!year(&line, e.day + 1).signs(e.day + 1).any(|o| o.who == p));
    // ---- it helps, or it does not: either way it is known the next day, and they are told so
    line.does(Act::new(e.day, p, What::Heeds));
    let then = year(&line, e.day + 1);
    assert!(then.line.said.is_empty(), "{:?}", then.line.said);
    assert_eq!(then.all[p as usize].died == e.day, then.signs(e.day).any(|o| o.who == p && o.tried));
}
// And nobody can tell from their purse that they are going to die this year: it holds what will be left
#[test]
fn a_purse_gives_nothing_away() {
    let (was, line, p, e) = dies_of_itself();
    assert!(e.purse > 1.0, "there is nothing to see it by");
    // (on the last day, and the days before)
    for day in [e.day, e.day - 1, e.day - 20] {
        let then = a_year(&was, (&[], &[]), &line, day);
        let shown = then.clone().morning(&was, day).all[p as usize].purse;
        println!("{:.3} and {shown:.3} in the purse {} days before, {:.3} left", then.purse_on(p, day), e.day - day, e.purse);
        // (they live on it from day to day, as in any other year)
        assert!((then.purse_on(p, day) - shown).abs() < e.purse * 0.01 && (shown - e.purse).abs() < e.purse * 0.03);
    }
}
// Whoever is played stops working when they say so, but nobody employs them past the age at which everybody else stops
#[test]
fn nobody_is_employed_for_ever() {
    let s = world();
    let start = s.now() + YEAR;
    let old: Vec<u32> = s.living.iter().copied().filter(|p| { let q = &s.all[*p as usize]; q.job != NONE && s.firms[q.job as usize].owner != *p && (64.5..66.0).contains(&s.age(*p, start)) }).collect();
    let mut seen = 0;
    for p in old.into_iter().take(4) {
        let mut line = Line { now: vec![Now::Plays(p)], ..Line::default() };
        line.begins(0, p, super::line::Came::First, start);
        let mut s = s.clone();
        while line.now[0] == Now::Plays(p) && s.age(p, s.now() + YEAR - 1) <= 67.0 {
            s = the_year(&s, (&[], &[]), &mut line);
        }
        if line.now[0] != Now::Plays(p) { continue }
        assert!(s.all[p as usize].job == NONE, "{} is {} and employed", s.called(p), s.age(p, s.now() + YEAR));
        let day = s.now() + YEAR + 30;
        let open: Vec<u32> = (0..s.firms.len() as u32).filter(|f| s.firms[*f as usize].to == ALIVE && s.place(p) == s.firms[*f as usize].place).collect();
        open.iter().take(10).for_each(|f| line.does(Act::new(day, p, What::Works(*f))));
        let then = a_year(&s, (&[], &[]), &line, day + 1);
        assert!(then.line.said.len() == open.len().min(10) && then.all[p as usize].job == NONE, "{:?}", then.line.said);
        seen += 1;
    }
    println!("{seen} of them have come to that age");
    assert!(seen > 0, "nobody has come to that age");
}
// What it says something has cost is what was asked for it, and what costs nothing costs nothing
#[test]
fn what_it_cost_was_paid() {
    let a = somebody();
    let mut g = play::Game::on(a.y.was.clone(), a.line.clone(), a.day);
    for w in ["child", &format!("names {}", a.with), "quits"] {
        let l = g.says(w);
        // (whoever gives up a business of their own has what is in the till)
        assert!(l[0] == "Done." || w == "quits" && l[0].starts_with("Done. You got "), "{w}: {l:?}");
    }
    let l = g.says("for sale");
    let (nr, rest) = l.iter().find(|t| !t.contains("too dear")).expect("nothing they can pay").strip_prefix("buys ").unwrap().split_once(": a house for ").unwrap();
    let price = rest.split(" crowns").next().unwrap();
    let said = g.says(&format!("buys {nr}"));
    assert!(said[0].starts_with(&format!("Done. It cost {price} crowns; you have ")), "{price}: {said:?}");
}
#[test]
fn nobody_is_left_and_somebody_is_born() {
    let a = somebody();
    let mut line = a.line.clone();
    line.does(Act::new(a.day, a.with, What::Dies(How::Fever)));
    line.does(Act::new(a.day + 1, a.p, What::Dies(How::Fever)));
    let mut s = the_year(&a.y.was, (&[], &[]), &mut line);
    let e = s.line.ends.last().unwrap().clone();
    assert!(e.next == NONE && matches!(e.goes, Goes::Law | Goes::Nobody) && matches!(line.now[0], Now::Unborn { .. }));
    let mut years = 0;
    while matches!(line.now[0], Now::Unborn { .. }) {
        s = the_year(&s, (&[], &[]), &mut line);
        years += 1;
        assert!(s.line.held.is_empty() || !matches!(line.now[0], Now::Unborn { .. }));
        assert!(years < 24, "nobody was born");
    }
    let Now::Plays(p) = line.now[0] else { panic!() };
    let q = &s.all[p as usize];
    println!("{years} years later: {} born {} days after, {:.2} in the purse, {} houses", s.called(p), q.born - e.day, q.purse, q.owns.len());
    assert!(q.born > e.day && q.born <= e.day + YEAR && (21.0..23.1).contains(&s.age(p, s.now() + YEAR)) && q.mother != NONE);
    let grew = s.grew_up(&line, 1);
    assert!(grew.len() >= 21 && grew.iter().all(|y| !y.1.is_empty()));
    grew.iter().for_each(|(y, t)| println!("{y}: {t}"));
    assert!(s.family_book(&line, s.now() + YEAR).contains(&s.called(a.p)), "the first life is forgotten");
    // (whatever they had still says so)
    let l = s.plates(&line, s.now() + YEAR);
    assert!(l.iter().all(|x| s.homes[x.0 as usize].to == ALIVE) && l.iter().any(|x| x.1.contains(&s.called(a.p))), "{l:?}");
}
// ---- The same every time, whatever is saved and read in between, and with however many hands
#[test]
fn a_line_is_the_same_every_time() {
    let ways = [auto::Ways::of(3), auto::Ways::of(8)];
    let plays = |s: Sim<'static>, years: i32| auto::plays(s, &ways, years, &mut |_, _| {});
    let (line, bad, kept) = plays(world(), 12);
    assert_eq!(bad, 0, "see above");
    let one = crate::threads(1).install(|| plays(world(), 12));
    assert!(one.2 == kept && one.0.to_string() == line.to_string(), "another line with one hand");
    // as text and back
    let read: Line = line.to_string().parse().unwrap();
    assert_eq!(read.to_string(), line.to_string());
    // half of it, put away and read again, and the other half with the same acts
    let mut l = Line { habits: vec![(5, Habits { evenings: [7, NONE], money: Money::Houses, side: 9, often: true })], ..Default::default() };
    let mut s = world();
    let start = s.now() + YEAR;
    l.first(&s, (&[], &[]), 2, start);
    for k in 0..12 {
        let then = start + (k + 1) * YEAR;
        l.acts = line.acts.iter().filter(|a| a.day < then).copied().collect();
        s = Sim::again(land(), &the_year(&s, (&[], &[]), &mut l).keep()).unwrap();
        l = l.to_string().parse().unwrap();
    }
    assert!(s.keep() == kept, "another line when it is read again every year");
}
#[test]
fn by_simple_rules_for_sixty_years() {
    let mut lives = 0;
    for way in 1..=4 {
        let (line, bad, _) = auto::plays(world(), &[auto::Ways::of(way)], 60, &mut |_, _| {});
        assert_eq!(bad, 0, "way {way}: see above");
        lives += line.lives.len();
    }
    assert!(lives > 5, "nobody ever died");
}
// Two in one world: never the same person, and each goes on by themselves whatever becomes of the other
#[test]
fn two_by_simple_rules() {
    let mut both = 0;
    let (line, bad, _) = auto::plays(world(), &[auto::Ways::of(1), auto::Ways::of(1002)], 60, &mut |_, l| {
        assert!(l.now.len() == 2 && l.now[0] != l.now[1], "{:?}", l.now);
        both += l.now.iter().all(|n| matches!(n, Now::Plays(_))) as i32;
    });
    assert_eq!(bad, 0, "see above");
    for k in 0..2 {
        let l: Vec<&Life> = line.lives.iter().filter(|l| l.player == k).collect();
        assert!(!l.is_empty() && l.windows(2).all(|w| w[0].to < w[1].from), "player {k}: {l:?}");
    }
    assert!(both > 20, "only {both} of 60 years with both of them");
}
// Where nobody is played nothing is written down, and all that is done to look for something to do changes nothing: not a single byte
#[test]
fn a_world_nobody_plays_in() {
    let (mut s, mut asked) = (world(), world());
    for _ in 0..5 {
        let start = s.now() + YEAR;
        s.goes_on();
        // (somebody who is not there, and somebody who is not played)
        let p = asked.living[asked.living.len() / 2];
        asked.line.acts = vec![Act::new(start, p, What::Quits), Act::new(start + 100, u32::MAX - 1, What::Meets(p)), Act { late: true, ..Act::new(start + 300, p, What::Names([p, NONE, NONE])) }];
        asked.goes_on();
        assert_eq!(asked.line.said.len(), 3);
        assert!(s.keep() == asked.keep(), "another world");
    }
    let mut o = vec![];
    (s.line.put(&mut o), Books::default().put(&mut o));
    assert!(o[..o.len() / 2] == o[o.len() / 2..], "something is written down");
}
// As the game asks for it, in a real world: who am I, who comes after me, what happens when I die; and it is put away and read again
#[test]
fn asked_as_the_game_does() {
    let Ok(w) = std::env::var("WORLD") else { return println!("SKIPPED: no WORLD") };
    let library = std::env::var("LIBRARY").unwrap_or("../library".into());
    let (w, library) = (Path::new(&w), Path::new(&library));
    let Some(living) = living::Living::read(w, library) else { return println!("SKIPPED: no living.bin") };
    let day = living.new_year() + 95;
    // ---- who am I
    let mut g = Played::begins(living, 1, day).unwrap();
    let Now::Plays(me) = g.line.now[0] else { panic!("nobody to begin with") };
    let (book, m) = g.morning(day).unwrap();
    assert!(m.signs.is_empty() && m.refused.is_empty() && book.purse(me) >= 0.0);
    // ---- how long time can be let run: from one thing to the next, never back, and never past New Year
    let (mut from, mut stops) = (day, vec![]);
    while let Some(s) = g.next_stop(from) {
        assert!(s.day >= from && s.day < g.living.new_year() + YEAR && (s.who == me || s.who == NONE) && !s.text.is_empty(), "{s:?}, asked on {from}");
        from = s.day + 1;
        stops.push(s.text);
    }
    println!("until New Year: {stops:?}");
    // ---- who comes after me: nobody, until there is a will
    assert!(g.after(me, day).is_empty());
    assert!(g.would(Act::new(day, me, What::Names([me, NONE, NONE]))).is_err());
    let place = book.house(book.home(me)).place;
    // (somebody who is going to be there: whoever dies this year comes after nobody)
    let heir = g.living.at_new_year(|s| { let then = a_year(s, (&[], &[]), &g.line, day); then.living.iter().copied().find(|p| *p != me && then.place(*p) == place && (25.0..40.0).contains(&then.age(*p, day)) && then.all[*p as usize].died == ALIVE) }).flatten().unwrap();
    let names = Act::new(day, me, What::Names([heir, NONE, NONE]));
    assert_eq!(g.would(names), Ok(()));
    g.does(names);
    let l = g.after(me, day + 1);
    assert!(l.len() == 1 && l[0].who == heir && l[0].by == Goes::Will);
    // ---- what happens when I die: on the next morning it says as whom I go on
    g.does(Act { late: true, ..Act::new(day + 5, me, What::Dies(How::Accident)) });
    g.morning(day + 6).unwrap();
    assert_eq!(g.line.now, [Now::Plays(heir)]);
    // ---- away, and back
    let dir = std::env::temp_dir().join(format!("worldsim_played_{}", std::process::id()));
    g.keeps(&dir).unwrap();
    let mut again = Played::goes_on(Some(&dir), w, library, g.line.to_string().parse().unwrap(), day + 6).unwrap();
    // ---- and with nobody: the years go by until somebody can be played again, and nothing is forgotten
    for g in [&mut g, &mut again] {
        g.does(Act::new(day + 20, heir, What::Names([NONE; 3])));
        g.does(Act { late: true, ..Act::new(day + 20, heir, What::Dies(How::Fever)) });
        g.morning(day + 21).unwrap();
        assert!(matches!(g.line.now[0], Now::Unborn { .. }), "{:?}", g.line.now);
        assert_eq!(g.waits(0, &mut |_| true), Some(true));
    }
    assert!(g.line.to_string() == again.line.to_string() && g.living.kept == again.living.kept, "another life after reading it again");
    let Now::Plays(p) = g.line.now[0] else { panic!() };
    assert!(p != me && p != heir && g.line.lives.len() == 3);
    let t = g.family_book().unwrap();
    println!("{t}");
    assert!((0..3).all(|k| t.contains(g.tells(k).unwrap().lines().next().unwrap())) && g.grew_up(2).unwrap().len() > 20);
    assert_eq!(g.goes_to(book::ad(g.living.new_year()) + 1, &mut |_| true), Some(true));
    let _ = std::fs::remove_dir_all(&dir);
}
// ---- In words
#[test]
fn the_same_words_tell_the_same_story() {
    let play = |words: &str| {
        let s = world();
        let day = s.now() + YEAR + 95;
        let mut g = play::Game::begins(s, day).unwrap();
        let mut o = String::new();
        for w in words.lines() {
            let l = g.says(w);
            assert!(w == "family" || l.len() <= 8, "{w}: {} lines", l.len());
            o += &format!("> {w}\n{}\n", l.join("\n"));
        }
        (o, g.line)
    };
    let words = "me\nafter me\nlook for work\nfor sale\nwho is near\ntrades\nday\nweek\nwait\nwait\nyear\nmarries nobody\nplays\nweds 1\nbook\ndies 1\nday\nwait\nme\nwait\nyear\nbook\nfamily";
    let (one, line) = play(words);
    println!("{one}");
    assert!(one == play(words).0, "another story");
    assert!(line.lives.len() == 2, "{:?}", line.lives);
    assert!(one.contains("After you: nobody"));
}
// Whoever stops and comes back another day finds everything as it was, also when the last New Year cannot be read any more
#[test]
fn a_family_is_put_away_and_goes_on() {
    let dir = std::env::temp_dir().join(format!("worldsim_line_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let family = dir.join("families/one");
    std::fs::create_dir_all(&dir).unwrap();
    let living = || { let s = world(); let mut then = s.clone(); then.goes_on(); living::Living { dir: dir.clone(), library: "".into(), year: s.year, kept: s.keep(), laid: town::Laid::of(&mut s.clone(), &then), view: [0.0, 0.0, 4000.0], deeds: vec![], falls: vec![], acts: vec![], city: None } };
    living().write(&dir.join(living::FILE)).unwrap();
    let s = world();
    let day = s.now() + YEAR + 95;
    let mut g = play::Game::begins(s, day).unwrap();
    g.disk = Some(play::Disk { living: living(), dir: family.clone(), year: 0 });
    let again = |f: &Path| play::Game::again(land(), &dir, "".as_ref(), f).expect("it cannot be read");
    for w in ["look for work", "year", "child", "month", "year", "dies 1", "day", "wait", "month"] {
        g.says(w);
        g.is_kept().unwrap();
        let (one, two) = (again(&family).says("me"), g.says("me"));
        assert!(one == two, "after {w}: another life: {one:#?} and {two:#?}");
    }
    std::fs::write(family.join(living::FILE), "nothing").unwrap();
    assert!(again(&family).says("me") == g.says("me"), "from the year before: another life");
    std::fs::remove_file(family.join("before.bin")).unwrap();
    let mut h = again(&family);
    for w in ["me", "family"] {
        let (one, two) = (h.says(w), g.says(w));
        assert!(one == two, "from the beginning: another life: {one:#?} and {two:#?}");
    }
    // and both go on alike
    h.says("wait");
    g.says("wait");
    assert!(h.says("me") == g.says("me") && h.line.to_string() == g.line.to_string());
    let _ = std::fs::remove_dir_all(&dir);
}
