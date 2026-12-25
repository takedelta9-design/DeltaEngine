// Whether people live like people. Whoever adds a card or changes a rule and makes everybody starve, wash forty times a day or sleep at work finds it here.
use super::books::Town;
use super::sums::{self, count, Sums};
use super::*;
use std::sync::OnceLock;

fn use_of(s: &[f32; 16], w: &str) -> f32 {
    s[USES.iter().position(|u| *u == w).unwrap()]
}
// a month of 1,000 households, lived once for all the tests that ask about it
fn month() -> &'static Sums {
    of_old(2027)
}
// and three weeks of fewer in other years
const YEARS: [i32; 5] = [2027, 1800, 1890, 1925, 1955];
fn of_old(year: i32) -> &'static Sums {
    static M: [OnceLock<Sums>; 5] = [const { OnceLock::new() }; 5];
    M[YEARS.iter().position(|y| *y == year).unwrap()].get_or_init(|| {
        let s = if year == 2027 { count(&mut Life::new(&Town::made_up(7, 1000)), 30) } else { count(&mut Life::new(&Town::made_up_in(7, 400, year)), 21) };
        println!("{year}: {}", s.text());
        s
    })
}
#[test]
fn nobody_starves_beside_a_full_fridge() {
    let s = month();
    assert!(s.hungry < 0.01, "{} % of all hours somebody starves", s.hungry * 100.0);
    assert!(s.silly < 0.0005, "{} % of all hours somebody starves with food in the house", s.silly * 100.0);
    assert!(s.neglected < 0.01, "small children are hungry {} % of the time", s.neglected * 100.0);
}
#[test]
fn nobody_is_stuck() {
    let s = month();
    assert!(s.stuck.is_empty(), "{:?}", s.stuck);
    assert!(s.idle < 1.0, "{} hours a day with nothing to do", s.idle);
}
#[test]
fn people_sleep_wash_and_go_to_work() {
    let s = month();
    let at = |p: f32| s.slept[((s.slept.len() - 1) as f32 * p) as usize];
    assert!((7.0..9.0).contains(&at(0.5)), "half sleep less than {} h", at(0.5));
    assert!(at(0.05) > 4.5 && at(0.95) < 10.5, "one in twenty sleeps less than {} h, one in twenty more than {} h", at(0.05), at(0.95));
    assert!(s.dirty < 0.01 && s.tired < 0.02, "dirty {} %, dead tired {} %", s.dirty * 100.0, s.tired * 100.0);
    assert!(s.missed as f32 <= 0.002 * s.shifts as f32, "{} of {} shifts missed", s.missed, s.shifts);
    assert!(s.late < 0.05, "late for {} % of all shifts", s.late * 100.0);
    assert!((7.0..9.0).contains(&use_of(&s.works, "work")), "{} h of work on a working day", use_of(&s.works, "work"));
}
// the same rules, other cards
#[test]
fn they_live_in_every_year() {
    for y in &YEARS[1..] {
        let s = of_old(*y);
        let at = |p: f32| s.slept[((s.slept.len() - 1) as f32 * p) as usize];
        // (who carried bricks for eleven hours in 1800 was hungry before noon, and washed on Sundays)
        let (hungry, dirty) = match y { ..=1850 => (0.03, 0.06), 1851..=1900 => (0.015, 0.03), _ => (0.015, 0.02) };
        assert!(s.hungry < hungry && s.silly < 0.0005 && s.neglected < 0.01, "{y}: {} % starve, {} % with food in the house, {} % of the small children", s.hungry * 100.0, s.silly * 100.0, s.neglected * 100.0);
        assert!(s.stuck.is_empty() && s.idle < 1.0, "{y}: {} h a day with nothing to do; {:?}", s.idle, s.stuck);
        assert!((6.5..9.0).contains(&at(0.5)) && at(0.05) > 4.5, "{y}: half sleep less than {} h, one in twenty less than {} h", at(0.5), at(0.05));
        assert!(s.dirty < dirty && s.tired < 0.03, "{y}: dirty {} %, dead tired {} %", s.dirty * 100.0, s.tired * 100.0);
        assert!(s.missed as f32 <= 0.002 * s.shifts as f32 && s.late < 0.05, "{y}: {} of {} shifts missed, late for {} %", s.missed, s.shifts, s.late * 100.0);
    }
    let work = |y| use_of(&of_old(y).works, "work");
    assert!(work(1800) > work(1890) + 0.5 && work(1890) > work(1955) + 0.8, "{} h of work on a working day in 1800, {} in 1890, {} in 1955", work(1800), work(1890), work(1955));
    assert!(use_of(&of_old(1890).hours, "housework") > 1.3 * use_of(&month().hours, "housework"));
    assert!(use_of(&of_old(1890).hours, "screen") == 0.0);
}
// Whatever the year: there is something to cook on, to wash at, to sleep in, and nothing that has not been thought of yet
#[test]
fn a_home_of_every_year_has_what_it_needs() {
    let c = cards();
    for year in (1727..2100).step_by(3) {
        let l = Life::new(&Town::made_up_in(year as u32, 60, year));
        for h in &l.homes {
            let has = |f: &dyn Fn(&Offer) -> bool| h.offers.iter().any(|o| f(&c.offers[o.0 as usize]));
            let what = || h.things.iter().map(|q| c.all[q.card as usize].name.as_str()).collect::<Vec<_>>().join(", ");
            for (w, there) in [("cook", has(&|o| o.does == As::Cook)), ("sleep", has(&|o| o.does == As::Sleep)), ("wash", has(&|o| o.gives[WASH] >= 0.5)), ("relieve themselves", has(&|o| o.gives[TOILET] > 0.5)),
                ("wash up", has(&|o| o.all[cards::DISHES])), ("wash clothes", has(&|o| o.all[cards::LAUNDRY] || o.home[cards::LAUNDRY] < -5.0)), ("have breakfast", has(&|o| o.gives[FOOD] > 0.3 && o.does == As::Plain)),
                ("clean", has(&|o| o.home[cards::DIRT] < -0.1)), ("get rid of the rubbish", has(&|o| o.all[cards::RUBBISH]))] {
                assert!(there, "{year}: nobody can {w} in a home (rich {:.2}) with {}", h.rich, what());
            }
            let stands = |w: &str| h.things.iter().any(|q| c.all[q.card as usize].name == w);
            assert!(stands("sink") || has(&|o| o.home[cards::WATER] > 0.5), "{year}: no water, with {}", what());
            assert!(stands("cooker") || has(&|o| o.home[cards::FUEL] > 0.5), "{year}: nothing to burn, with {}", what());
        }
        assert!(l.homes.iter().flat_map(|h| &h.offers).chain(&l.town).all(|o| c.known(o.0 as usize, year)));
    }
}
// Beside what is known of real people (surveys of how people spend their time, see docs/DAILY_LIFE.md): wide bounds, but nothing silly fits in
#[test]
fn the_day_is_spent_like_a_real_one() {
    let s = month();
    for (w, lo, hi) in [("eating", 0.9, 2.2), ("washing", 0.5, 1.5), ("cooking", 0.3, 1.2), ("housework", 0.4, 1.6), ("shopping", 0.1, 0.9), ("screen", 1.5, 4.5), ("way", 0.5, 2.2), ("sport", 0.1, 0.8), ("rest", 0.1, 1.3)] {
        let h = use_of(&s.hours, w);
        assert!((lo..hi).contains(&h), "{w}: {h} h a day, but real people spend {lo} to {hi}");
    }
}
// a card nobody ever uses is a mistake in the card, and so is one that eats up the day
#[test]
fn every_card_has_its_place() {
    let c = cards();
    let mut bad = vec![];
    for (k, o) in c.offers.iter().enumerate() {
        if YEARS.iter().all(|y| of_old(*y).times[k] == 0.0) {
            bad.push(format!("`{}`: whatever the year, in weeks of hundreds of households nobody did it once", o.id));
        }
        for y in YEARS {
            let (times, mins) = (of_old(y).times[k], of_old(y).mins[k]);
            if matches!(o.does, As::Plain | As::Idle | As::Mend | As::Shop | As::Cook) && (mins > 130.0 || times > if o.gives[TOILET] > 0.5 { 7.0 } else { 3.0 }) {
                bad.push(format!("`{}`: in {y} everybody does it {times:.1} times a day, {mins:.0} minutes. What makes it so much better than everything else?", o.id));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
#[test]
fn the_same_seed_gives_the_same_days() {
    let days = |seed| {
        let mut l = Life::new(&Town::made_up(seed, 60));
        l.watched.iter_mut().for_each(|w| *w = true);
        l.run(l.now + 4 * DAY);
        l.days(None)
    };
    let one = days(3);
    assert!(one.len() > 10_000 && one == days(3));
    assert!(one != days(4));
}
// however it is cut into pieces: the game asks every few seconds
#[test]
fn it_does_not_matter_how_often_one_asks() {
    let days = |step: T| {
        let mut l = Life::new(&Town::made_up(5, 40));
        l.watched[3] = true;
        (0..2 * DAY / step).for_each(|k| l.run(180 + (300 * 365 + 135) * DAY + (k + 1) * step));
        (l.days(None), l.souls.iter().map(|s| s.need).collect::<Vec<_>>())
    };
    assert!(days(DAY) == days(1));
}
// the same person in the same home with another character lives differently
#[test]
fn character_shows() {
    let lives = |mind: [f32; 5]| {
        let mut t = Town::made_up(11, 60);
        t.houses.iter_mut().flat_map(|h| &mut h.who).for_each(|p| p.mind = mind);
        count(&mut Life::new(&t), 28)
    };
    let (a, b) = (lives([-0.7, 0.0, 0.9, 0.8, -0.3]), lives([0.8, 0.5, -0.9, -0.6, 0.4]));
    let of = |s: &Sums, l: &[&str]| l.iter().map(|w| use_of(&s.hours, w)).sum::<f32>();
    let (house, books, screen) = (["housework"], ["reading"], ["screen"]);
    println!("careful, hard-working, curious: housework {:.2}, reading {:.2}, screen {:.2}; bold, easy-going, set in their ways: {:.2}, {:.2}, {:.2}", of(&a, &house), of(&a, &books), of(&a, &screen), of(&b, &house), of(&b, &books), of(&b, &screen));
    assert!(of(&a, &house) > 1.2 * of(&b, &house));
    assert!(of(&a, &books) > 2.0 * of(&b, &books));
    assert!(of(&b, &screen) > 1.2 * of(&a, &screen));
    let apart: f32 = (0..16).map(|k| (a.hours[k] - b.hours[k]).abs()).sum();
    assert!(apart > 2.0, "their days differ by only {apart} h");
}
#[test]
fn they_eat_before_work() {
    let mut l = Life::new(&Town::made_up(9, 300));
    let work = cards().work as u16;
    let (mut fed, mut all) = (0, 0);
    for _ in 0..7 * 24 * 6 {
        l.run(l.now + 10);
        for s in l.souls.iter().filter(|s| s.doing.step.offer == work && s.doing.from >= l.now - 10 && l.now - s.up < 300) {
            all += 1;
            fed += (s.need[FOOD] > 0.4) as i32;
        }
    }
    assert!(all > 500 && fed as f32 > 0.93 * all as f32, "{fed} of {all} had eaten");
}
// what was broken off is gone on with
#[test]
fn they_go_on_with_what_they_were_at() {
    let mut l = Life::new(&Town::made_up(9, 200));
    let film = cards().id("watch television") as u16;
    let (mut off, mut on) = (0, 0);
    for _ in 0..5 * DAY {
        l.run(l.now + 1);
        off += l.souls.iter().filter(|s| s.plan.last().is_some_and(|p| p.offer == film && p.done > 0.0)).filter(|s| s.doing.from == l.now - 1).count();
        on += l.souls.iter().filter(|s| s.doing.step.offer == film && s.doing.step.done > 0.0 && s.doing.from == l.now - 1).count();
    }
    assert!(off > 20 && on as f32 > 0.6 * off as f32, "broken off {off} times, gone on with {on} times");
}
#[test]
fn a_day_of_a_thousand_people_is_cheap() {
    let mut l = Life::new(&Town::made_up(2, 500));
    let (n, start) = (l.souls.len(), l.now);
    l.run(start + DAY);
    // (the cheapest of six days: whatever else keeps the computer busy is not theirs)
    let ms = (1..7).map(|d| {
        let t = sums::busy();
        l.run(start + (d + 1) * DAY);
        (sums::busy() - t) * 1000.0 / n as f64 * 1000.0
    }).fold(f64::MAX, f64::min);
    println!("a day of 1,000 people: {ms:.1} ms");
    // (the aim is 100 on a computer that does nothing else; those that run the tests are slow and busy)
    // (165 to 190 on a computer with nothing else to do, half as much again on one that others keep busy)
    assert!(cfg!(debug_assertions) || ms < 300.0, "{ms} ms");
}
#[test]
fn a_bad_card_is_told_what_is_wrong_with_it() {
    let good: Vec<(String, String)> = LIFE.iter().map(|f| (f.0.to_string(), f.1.to_string())).collect();
    assert!(Cards::read(&good).is_ok());
    for (card, word) in [
        (r#"{ "thing": "x", "looks": "x", "room": "attic", "about": "x", "price": 1, "lasts": 1, "offers": [{ "id": "q", "says": "does it", "counts": "rest", "takes": [1, 2], "joy": 1 }] }"#, "one of: kitchen"),
        (r#"{ "thing": "x", "looks": "x", "room": "hall", "about": "x", "price": 1, "lasts": 1, "offers": [{ "id": "q", "says": "does it", "counts": "rest", "takes": [2, 1], "joy": 1 }] }"#, "the smaller one first"),
        (r#"{ "thing": "x", "looks": "x", "room": "hall", "about": "x", "price": 1, "lasts": 1, "offers": [{ "id": "q", "says": "does it", "counts": "rest", "takes": [1, 2] }] }"#, "Nobody would ever do it"),
        (r#"{ "thing": "x", "looks": "x", "room": "hall", "about": "x", "price": 1, "lasts": 1, "offers": [{ "id": "sleep", "says": "does it", "counts": "rest", "takes": [1, 2], "joy": 1 }] }"#, "already called"),
        (r#"{ "thing": "x", "looks": "x", "room": "hall", "about": "x", "price": 1, "lasts": 1, "offers": [{ "id": "q", "says": "does it", "counts": "rest", "takes": [1, 2], "joy": 1, "gifes": {} }] }"#, "nobody knows what `gifes` means"),
        (r#"{ "thing": "x", "looks": "x", "room": "nursery", "about": "x", "price": 1, "lasts": 1, "offers": [{ "id": "q", "says": "feeds {child}", "counts": "children", "takes": [1, 2], "tends": { "food": 0.5 } }] }"#, "can tend one"),
        (r#"{ "thing": "x", "looks": "x", "room": "hall", "about": "x", "price": 1, "lasts": 1, "offers": [{ "id": "q", "says": "does it", "counts": "rest", "takes": [1, 2], "joy": 1, "then": "r" }, { "id": "r", "says": "does it", "counts": "rest", "takes": [1, 2], "joy": 1, "then": "q" }] }"#, "leads back to where"),
        (r#"{ "place": "x", "about": "x", "offers": [{ "id": "q", "says": "does it", "counts": "rest", "takes": [1, 2], "joy": 1 }] }"#, "a place is either"),
    ] {
        let mut l = good.clone();
        l.push(("x".into(), card.into()));
        let bad = Cards::read(&l).err().expect(word).join("\n");
        assert!(bad.contains(word), "{word}: {bad}");
    }
}
// the nearest shop is some villages away
#[test]
fn a_village_without_a_shop_does_not_starve() {
    let mut t = Town::made_up(21, 60);
    let shop = t.firms.iter().position(|f| f.trade == crate::people::trades::SHOP).unwrap() as u32;
    t.firms.retain(|f| f.trade != crate::people::trades::SHOP || f.firm == shop);
    t.firms.iter_mut().filter(|f| f.firm == shop).for_each(|f| f.at = (5800.0, 0.0));
    let s = count(&mut Life::new(&t), 21);
    assert!(s.hungry < 0.02 && s.neglected < 0.02, "{} % of all hours somebody starves, small children {} %", s.hungry * 100.0, s.neglected * 100.0);
}
// whoever cannot do it themselves has somebody come
#[test]
fn a_broken_toilet_is_mended() {
    let c = cards();
    let mut l = Life::new(&Town::made_up(22, 200));
    let is = |k: u16, w: &str| c.all[k as usize].name == w;
    let homes: Vec<usize> = (0..l.homes.len()).filter(|h| l.homes[*h].things.iter().all(|q| !is(q.card, "toolbox"))).collect();
    assert!(homes.len() > 10);
    for h in &homes {
        l.homes[*h].things.iter_mut().filter(|q| is(q.card, "toilet")).for_each(|q| q.broken = true);
    }
    l.run(l.now + 3 * DAY);
    let still = homes.iter().filter(|h| l.homes[**h].things.iter().any(|q| is(q.card, "toilet") && q.broken)).count();
    assert!(still * 20 <= homes.len(), "{still} of {} still have a broken toilet", homes.len());
}
// a night is not over because the baby was hungry at ten past four, and one of the two is enough for that
#[test]
fn parents_go_back_to_bed_and_take_turns() {
    let c = cards();
    let mut t = Town::made_up(23, 400);
    t.houses.iter_mut().for_each(|h| h.who.iter_mut().filter(|p| p.age < 8).for_each(|p| p.age = 0));
    let mut l = Life::new(&t);
    let (mut woken, mut back, mut twice, mut meals) = (0, 0, 0, 0);
    let mut wait: Vec<(usize, T)> = vec![];
    for _ in 0..14 * DAY / 5 {
        let was: Vec<bool> = (0..l.souls.len()).map(|i| l.asleep(i)).collect();
        l.run(l.now + 5);
        let t = l.now;
        for i in (0..l.souls.len()).filter(|i| was[*i] && !l.asleep(*i)) {
            let free = l.due(i, t).is_none_or(|d| d.from - t > 300);
            if (245..400).contains(&t.rem_euclid(DAY)) && l.souls[i].need[SLEEP] < 0.65 && free && l.home(i).children.iter().any(|k| k.age == 0) { woken += 1; wait.push((i, t + 60)) }
        }
        wait.retain(|(i, till)| { let slept = l.asleep(*i); back += slept as i32; !slept && t < *till });
        for h in &l.homes {
            let at: Vec<u16> = h.who.iter().map(|i| l.souls[*i as usize].doing).filter(|d| d.from >= t - 5 && c.offers[d.step.offer as usize].kids && c.offers[d.step.offer as usize].tends[..3].iter().any(|n| *n > 0.0)).map(|d| d.step.offer).collect();
            meals += at.len();
            twice += (at.len() == 2 && at[0] == at[1]) as usize;
        }
    }
    println!("woken after four {woken} times, back in bed within the hour {back} times; tended children {meals} times, both the same {twice} times");
    assert!(woken > 8 && back as f32 > 0.8 * woken as f32, "{back} of {woken} went back to bed");
    assert!(meals > 200 && twice * 200 < meals, "{twice} of {meals} times both did the same for the children");
}
// a pot has as many portions in it as it has
#[test]
fn one_portion_does_not_feed_nine() {
    let c = cards();
    let mut l = Life::new(&Town::made_up(7, 1000));
    let h = (0..l.homes.len()).find(|h| l.homes[*h].who.len() >= 7).unwrap();
    let who = l.homes[h].who.clone();
    l.run(l.now + 9 * 60);
    let made = l.now;
    l.homes[h].stock[GROCERIES] = 0.0;
    l.homes[h].meals = vec![home::Meal { offer: c.id("cook a meal") as u16, what: 0, left: 1.0, good: 0.5, made, by: who[0] }];
    who.iter().for_each(|i| l.souls[*i as usize].need[FOOD] = 0.2);
    let mut ate = 0.0;
    for _ in 0..60 {
        l.run(l.now + 1);
        ate = who.iter().filter_map(|i| l.souls[*i as usize].plate).filter(|m| m.made == made).map(|m| m.left).sum::<f32>().max(ate);
    }
    assert!(ate <= 1.001, "{ate} portions out of a pot with one");
}
