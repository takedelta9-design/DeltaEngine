// The world goes on while the game is played. At midnight the people of the land are looked up again as they stand on the new morning: who has died,
// been born, married, moved, found work or lost it. The simulation does that (worldsim/src/people/living.rs), a year at a time, and shows of it what
// has been so far. It takes some seconds on a thread of its own; until it is done everybody still knows what they knew yesterday.
//   What is built or pulled down is seen on the ground the next time the world is loaded (towns.rs); in the books it stands at once.
// What the player does for somebody (`did`) is known from the next morning on: the rest of the year is worked out again with it. A saved game holds
// these deeds and nothing else of the world: everything that came of them follows.
// Whoever is killed (`fell`) is dead at once: this day is worked out again without them, and what hung on them does not happen.
// A world from before 0.13 has no living.bin: there it always stays the first day.
use crate::towns;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use worldsim::people::book::Book;
use worldsim::people::fallen::{By, Fall};
use worldsim::people::lives::Deed;
use worldsim::people::living::Living;

static DAY: AtomicI32 = AtomicI32::new(0); // which day of the game it is, from 0
static SHOWN: AtomicI32 = AtomicI32::new(0); // and which one the books are of
static SINCE: AtomicI32 = AtomicI32::new(worldsim::people::YEARS * 365); // the New Year before the first of them, in the days of the books
static BUSY: AtomicBool = AtomicBool::new(false);
static LIFE: Mutex<Option<Living>> = Mutex::new(None);
static DEEDS: Mutex<Vec<Deed>> = Mutex::new(vec![]); // of this game, all of them
static FALLS: Mutex<Vec<Fall>> = Mutex::new(vec![]); // and who was killed in it
static AGAIN: AtomicBool = AtomicBool::new(false); // the day the books are of is not as it was any more

// before the world is loaded: how far the game has come that goes on, in hours since the midnight before its first day, and what the
// player has done in it, and who has been killed
pub fn begin(clock: f64, deeds: &[Deed], falls: &[Fall]) {
    *FALLS.lock().unwrap_or_else(|e| e.into_inner()) = falls.to_vec();
    DAY.store(clock.div_euclid(24.0) as i32, Relaxed);
    *DEEDS.lock().unwrap_or_else(|e| e.into_inner()) = deeds.to_vec();
}
pub fn deeds() -> Vec<Deed> {
    DEEDS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
pub fn falls() -> Vec<Fall> {
    FALLS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
// Is dead, whatever the book of this morning says
pub fn fallen(who: u32) -> bool {
    FALLS.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|f| f.who == who)
}
// Somebody has been killed, at that hour. What was to be before it on that day has been
pub fn fell(who: u32, how: By, hour: f32) {
    let (now, shown) = (DAY.load(Relaxed), SHOWN.load(Relaxed));
    // (shortly after midnight the books are still those of yesterday. A year that is over does not change any more)
    let year = |d: i32| worldsim::people::book::year(date(d));
    let day = if year(now) != year(shown) { now } else { shown };
    let mut l = FALLS.lock().unwrap_or_else(|e| e.into_inner());
    if !l.iter().any(|f| f.who == who) {
        l.push(Fall { day: date(day), who, how, late: hour >= NOON });
        AGAIN.store(true, Relaxed);
    }
}
const NOON: f32 = 14.0; // weddings and burials are over by then, and whoever moves house has begun
// The player has seen to this trouble of somebody, on the day the books are of: shortly after midnight that can still be yesterday
pub fn did(who: u32, what: u64, since: i32) {
    let d = Deed { day: date(SHOWN.load(Relaxed)), who, what, since };
    let mut l = DEEDS.lock().unwrap_or_else(|e| e.into_inner());
    if !l.iter().any(|o| (o.who, o.what, o.since) == (who, what, since)) {
        l.push(d);
    }
}
pub fn seen_to(who: u32, what: u64, since: i32) -> bool {
    DEEDS.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|o| (o.who, o.what, o.since) == (who, what, since))
}
// in the days of the book
pub fn date(day: i32) -> i32 {
    SINCE.load(Relaxed) + crate::start_day() as i32 + day
}
// which day of the week one of the book is: 0 Monday .. 6 Sunday, as folk.rs counts them
pub fn week(day: i32) -> i32 {
    (day - date(0)).rem_euclid(7)
}
fn look_up(l: &mut Living, day: i32, threads: usize) -> Option<Book> {
    let t0 = Instant::now();
    let b = loop {
        let (l0, f0) = (deeds(), falls());
        l0.iter().for_each(|d| l.did(*d));
        f0.iter().for_each(|f| l.fell(*f));
        let b = worldsim::threads(threads).install(|| l.book(date(day)));
        // (somebody was helped while this was worked out: again, or they would hear tomorrow that nobody came)
        if (deeds().len(), falls().len()) == (l0.len(), f0.len()) {
            break b;
        }
    };
    println!("people: day {day} of the game, {}, after {:.1} s", worldsim::people::book::date(date(day)), t0.elapsed().as_secs_f32());
    SHOWN.store(day, Relaxed);
    b
}
// when the world is loaded, for the first time
pub fn first(dir: &std::path::Path, threads: usize) -> Option<Book> {
    let mut l = Living::read(dir, "library".as_ref())?;
    SINCE.store(l.new_year(), Relaxed);
    let b = look_up(&mut l, DAY.load(Relaxed), threads)?;
    *LIFE.lock().unwrap_or_else(|e| e.into_inner()) = Some(l);
    Some(b)
}
// now and then: is it another day, or not the same any more?
pub fn tick(day: i32) {
    DAY.store(day, Relaxed);
    if day <= SHOWN.load(Relaxed) && !AGAIN.load(Relaxed) || BUSY.swap(true, Relaxed) {
        return;
    }
    AGAIN.store(false, Relaxed);
    let day = day.max(SHOWN.load(Relaxed));
    let work = move || {
        let mut life = LIFE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(l) = life.as_mut() {
            // two at most: the pictures come first
            if let Some(b) = look_up(l, day, 2) {
                towns::now(Arc::new(b));
            }
        }
        SHOWN.store(day, Relaxed);
        BUSY.store(false, Relaxed);
    };
    if std::thread::Builder::new().name("today".into()).spawn(work).is_err() {
        BUSY.store(false, Relaxed);
    }
}
