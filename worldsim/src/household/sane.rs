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
    static M: OnceLock<Sums> = OnceLock::new();
    M.get_or_init(|| {
        let s = count(&mut Life::new(&Town::made_up(7, 1000)), 30);
        println!("{}", s.text());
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
// Beside what is known of real people (surveys of how people spend their time, see docs/DAILY_LIFE.md): wide bounds, but nothing silly fits in
#[test]
fn the_day_is_spent_like_a_real_one() {
    let s = month();
    for (w, lo, hi) in [("eating", 0.9, 2.2), ("washing", 0.5, 1.5), ("cooking", 0.3, 1.2), ("housework", 0.4, 1.6), ("shopping", 0.1, 0.9), ("screen", 1.5, 4.5), ("way", 0.5, 1.7), ("sport", 0.1, 0.8), ("rest", 0.1, 1.3)] {
        let h = use_of(&s.hours, w);
        assert!((lo..hi).contains(&h), "{w}: {h} h a day, but real people spend {lo} to {hi}");
    }
}
// a card nobody ever uses is a mistake in the card, and so is one that eats up the day
#[test]
fn every_card_has_its_place() {
    let (s, c) = (month(), cards());
    let mut bad = vec![];
    for (k, o) in c.offers.iter().enumerate() {
        let (times, mins) = (s.times[k], s.mins[k]);
        if times == 0.0 && o.does != As::Mend {
            bad.push(format!("`{}`: in a month of 1,000 households nobody did it once", o.id));
        }
        if matches!(o.does, As::Plain | As::Idle | As::Mend | As::Shop | As::Cook) && (mins > 130.0 || times > if o.gives[TOILET] > 0.5 { 7.0 } else { 3.0 }) {
            bad.push(format!("`{}`: everybody does it {times:.1} times a day, {mins:.0} minutes. What makes it so much better than everything else?", o.id));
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
    let t = sums::busy();
    l.run(start + 6 * DAY);
    let ms = (sums::busy() - t) * 1000.0 / 5.0 / n as f64 * 1000.0;
    println!("a day of 1,000 people: {ms:.1} ms");
    // (the aim is 100 on a computer that does nothing else; those that run the tests are slow and busy)
    assert!(cfg!(debug_assertions) || ms < 200.0, "{ms} ms");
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
        (r#"{ "place": "x", "about": "x", "offers": [{ "id": "q", "says": "does it", "counts": "rest", "takes": [1, 2], "joy": 1 }] }"#, "a place is either"),
    ] {
        let mut l = good.clone();
        l.push(("x".into(), card.into()));
        let bad = Cards::read(&l).err().expect(word).join("\n");
        assert!(bad.contains(word), "{word}: {bad}");
    }
}
