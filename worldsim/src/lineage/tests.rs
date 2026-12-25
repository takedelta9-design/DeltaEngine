// A small world on level land, by the same rules as every other: one town that began in 1857, looked at in 1890
use super::line::{a_year, the_year, until};
use super::*;
use crate::people::book::sane::{check, gone_on};
use crate::people::book::Book;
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
        assert!(after.line.paid.iter().all(|p| p.0 != a.day), "{a} was refused, and money moved");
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
    let then = y.then(&line, day);
    let now = then.clone().morning(&y.was, day);
    let place = now.place(p);
    let near: Vec<u32> = now.living.iter().copied().filter(|q| *q != p && then.all[*q as usize].died == ALIVE && now.place(*q) == place && now.age(*q, day) > 19.0).collect();
    let mut seen: HashMap<&str, (usize, Vec<&str>)> = HashMap::new();
    let mut tries = |y: &Year, line: &mut Line, what: What, keep: bool| -> Option<Sim<'static>> {
        let a = Act::new(day + 3, p, what);
        let (s, no) = goes_in(y, line, a);
        let t = a.to_string();
        let e = seen.entry(Box::leak(t.split(' ').nth(2).unwrap().to_string().into_boxed_str())).or_default();
        e.0 += no.is_none() as usize;
        e.1.extend(no);
        if no.is_none() && keep { line.does(a) }
        no.is_none().then_some(s)
    };
    // ---- people
    let q = near.iter().copied().filter(|q| fits(&now, &then, p, *q)).min_by_key(|q| (unlike(&now, p, *q), *q)).expect("nobody to marry");
    assert!(tries(&y, &mut line, Weds(q), false).is_none() || then.lives.minds[q as usize].tie(p) >= 0.3, "married somebody who hardly knew them");
    let mut l = line.clone();
    (0..20).for_each(|k| l.does(Act::new(day - 20 + k, p, Meets(q))));
    if let Some(s) = tries(&y, &mut l, Weds(q), true) {
        assert!(s.all[p as usize].partner == q && s.all[q as usize].partner == p && s.all[p as usize].home == s.all[q as usize].home);
        tries(&y, &mut l, Child, false);
    }
    tries(&y, &mut line, Meets(near[0]), false);
    // ---- work
    let open: Vec<u32> = (0..then.firms.len() as u32).filter(|f| { let f = &then.firms[*f as usize]; f.to == ALIVE && f.from < day && f.place == place }).collect();
    let got: Vec<u32> = open.iter().copied().filter(|f| tries(&y, &mut line, Works(*f), false).is_some_and(|s| { assert!(s.all[p as usize].job == *f && s.firms[*f as usize].staff.contains(&p)); true })).take(3).collect();
    println!("{} of {} businesses would have them", got.len(), open.len());
    line.does(Act::new(day + 1, p, Works(*got.first().expect("nobody takes them on"))));
    let s = tries(&y, &mut line, Quits, false);
    assert!(s.is_none_or(|s| s.all[p as usize].job == NONE));
    // ---- a will, and the end
    tries(&y, &mut line, Names([near[0], NONE, NONE]), true);
    let s = tries(&y, &mut line, Dies(How::Accident), false).unwrap();
    assert!(s.all[p as usize].died == day + 3 && !s.holds(p));
    let e = s.line.ends.last().unwrap();
    assert!(e.who == p && e.next == near[0] && e.to == [near[0]] && e.goes == Goes::Will);
    // ---- a business and a house: for somebody who has put enough aside
    let y = with_money(y, p);
    let mut opened = None;
    for k in 0..trades::TRADES.len() {
        if opened.is_none() { opened = tries(&y, &mut line, Opens(k as u8), false) }
    }
    let s = opened.expect("nothing can be opened here");
    let f = s.all[p as usize].job;
    assert!(s.firms[f as usize].owner == p && s.firms[f as usize].founder == p && s.firms[f as usize].from == day + 3);
    let then = y.then(&line, day);
    let mut homes: Vec<(f32, u32)> = (0..then.homes.len() as u32).filter(|h| then.homes[*h as usize].place == place).filter_map(|h| then.price_asked(h, p, day + 3).ok().map(|v| (v, h))).collect();
    homes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    println!("{} houses for sale, from {:.2} on; {:.2} in the purse", homes.len(), homes.first().map_or(0.0, |h| h.0), then.purse_on(p, day + 3));
    for (price, h) in homes.iter().take(4) {
        if let Some(s) = tries(&y, &mut line, Buys(*h), false) {
            assert!(s.homes[*h as usize].owner == p && s.all[p as usize].owns.contains(h));
            assert!(s.line.paid.iter().filter(|x| x.1 == p).any(|x| x.0 == day + 3 && (x.2 + price).abs() < 1e-4), "it cost something else than {price}: {:?}", s.line.paid);
            let mut l = line.clone();
            l.does(Act::new(day + 3, p, Buys(*h)));
            let (s, no) = goes_in(&y, &l, Act::new(day + 9, p, Moves(*h)));
            assert!(no.is_some() || s.all[p as usize].home == *h && s.homes[*h as usize].rent == 0.0);
            let (s, no) = goes_in(&y, &l, Act::new(day + 12, p, Sells(*h)));
            assert!(no.is_some() || s.homes[*h as usize].owner != p);
        }
    }
    for h in (0..then.homes.len() as u32).filter(|h| then.homes[*h as usize].place == place && then.homes[*h as usize].who.is_empty()).take(6) { tries(&y, &mut line, Moves(h), false); }
    let mut l: Vec<_> = seen.into_iter().collect();
    l.sort();
    for (what, (n, no)) in &l { println!("{what}: {n} times; {no:?}") }
    for what in ["meets", "weds", "works", "opens", "buys", "names", "dies"] {
        assert!(l.iter().any(|x| x.0 == what && x.1.0 > 0), "{what} never came to anything");
    }
}
// could they marry?
fn fits(now: &Sim, then: &Sim, p: u32, q: u32) -> bool {
    let (x, me) = (&now.all[q as usize], &now.all[p as usize]);
    x.partner == NONE && x.same == me.same && (x.woman != me.woman) != me.same && !now.kin(p, q) && then.all[q as usize].partner == NONE && now.age(q, now.now() + YEAR) < 40.0
}
// how little two have in common: the less, the better they get on
fn unlike(now: &Sim, p: u32, q: u32) -> i32 {
    now.all[p as usize].traits.iter().zip(now.all[q as usize].traits).map(|(a, b)| (*a as i32 - b as i32).abs()).sum()
}
// the same year, and they have put something aside in the years before
fn with_money(y: Year, p: u32) -> Year {
    let mut was = y.was.clone();
    was.all[p as usize].purse += 12.0;
    Year::new(was)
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
// ---- A death, and who comes after it
struct After { y: Year, line: Line, p: u32, with: u32, day: i32 }
// somebody who is played, with money, a house, a business and somebody they are married to, in April
fn somebody() -> After {
    use What::*;
    let y = Year::new(world());
    let (mut line, p) = begins(&y.was, y.first + 10);
    let y = with_money(y, p);
    let day = y.first + 20;
    let then = y.then(&line, day);
    let now = then.clone().morning(&y.was, day);
    let place = now.place(p);
    let mut near: Vec<u32> = now.living.iter().copied().filter(|q| *q != p && then.all[*q as usize].died == ALIVE && now.place(*q) == place && now.age(*q, day) > 19.0 && fits(&now, &then, p, *q)).collect();
    near.sort_by_key(|q| (unlike(&now, p, *q), *q));
    let with = *near.first().expect("nobody to marry");
    (0..20).for_each(|k| line.does(Act::new(day + k, p, Meets(with))));
    line.does(Act::new(day + 21, p, Weds(with)));
    let k = (0..trades::TRADES.len()).find(|k| { let mut l = line.clone(); let a = Act::new(day + 22, p, Opens(*k as u8)); l.does(a); refused(&y.then(&l, day + 23), a).is_none() }).expect("nothing can be opened");
    line.does(Act::new(day + 22, p, Opens(k as u8)));
    let then = y.then(&line, day + 23);
    let mut homes: Vec<(f32, u32)> = (0..then.homes.len() as u32).filter_map(|h| then.price_asked(h, p, day + 23).ok().map(|v| (v, h))).collect();
    homes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    line.does(Act::new(day + 23, p, Buys(homes[0].1)));
    let then = y.then(&line, day + 24);
    assert!(then.line.said.is_empty(), "{:?}", then.line.said);
    After { y, line, p, with, day: day + 80 }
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
        assert!(q.purse == 0.0 && q.owns.is_empty());
        // (a purse on a day is its share of the whole year, so there is a little more in it than the morning before said: the doctor who would have come in
        // autumn is not sent for any more)
        assert!((-0.001..purse * 0.01).contains(&(e.purse - purse)), "{purse} and {}", e.purse);
        // (they are played from the next morning on, with all of it in their purse; and the rest of the year is another one for them as well: there are bills
        // they can pay now, and a business that brings something in)
        assert!(then.line.paid.iter().filter(|x| x.1 == next && x.0 == a.day).map(|x| x.2).sum::<f32>() == e.purse, "{:?} and {}", then.line.paid, e.purse);
        let has = then.purse_on(next, a.day + 1);
        assert!((has - had - e.purse).abs() < e.purse * 0.05, "{had} and {} are not {has}", e.purse);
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
    assert!(k != l[0] || own >= e.purse - 1e-3, "of {} only {own} is left", e.purse);
}
// A life of its own accord until its end, with some money from the beginning: the New Year before the year they died in, the line, who, and what was left
fn dies_of_itself() -> (Sim<'static>, Line, u32, Passing) {
    let mut s = world();
    let (mut line, p) = begins(&s, s.now() + YEAR);
    s.all[p as usize].purse += 12.0;
    loop {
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
        assert!((then.purse_on(p, day) - e.purse).abs() < 0.05 && (shown - e.purse).abs() < 0.05);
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
        assert!(l[0] == "Done.", "{w}: {l:?}");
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
    let mut l = Line::default();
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
