// The world goes on while the game is played. At midnight the people of the land are looked up again as they stand on the new morning: who has died,
// been born, married, moved, found work or lost it. The simulation does that (worldsim/src/people/living.rs), a year at a time, and shows of it what
// has been so far. It takes some seconds on a thread of its own; until it is done everybody still knows what they knew yesterday.
//   What is built or pulled down is seen on the ground the next time the world is loaded (towns.rs); in the books it stands at once.
// What the player does for somebody (`did`) is known from the next morning on: the rest of the year is worked out again with it. A saved game holds
// these deeds and nothing else of the world: everything that came of them follows.
// Whoever is killed (`fell`) is dead at once: this day is worked out again without them, and what hung on them does not happen.
// Who is played is one of them (worldsim/src/lineage): whatever they do goes in as an act (`does`), and what became of it is known when the day has been
// worked out again. Whatever takes a year to be known is found out on a thread too: whoever asks gets None and asks again with the next picture.
// A world from before 0.13 has no living.bin: there it always stays the first day.
use crate::towns;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;
use worldsim::people::book::Book;
use worldsim::people::fallen::{By, Fall};
use worldsim::people::lineage::{Act, Habits, How, Line, Mine, Now, Played, What, FACE};
use worldsim::people::lives::Deed;

static DAY: AtomicI32 = AtomicI32::new(0); // which day of the game it is, from 0
static SHOWN: AtomicI32 = AtomicI32::new(0); // and which one the books are of
static SINCE: AtomicI32 = AtomicI32::new(worldsim::people::YEARS * 365); // the New Year before the first of them, in the days of the books
static BUSY: AtomicBool = AtomicBool::new(false);
static LIFE: Mutex<Option<Played>> = Mutex::new(None);
static DEEDS: Mutex<Vec<Deed>> = Mutex::new(vec![]); // of this game, all of them
static FALLS: Mutex<Vec<Fall>> = Mutex::new(vec![]); // and who was killed in it
static AGAIN: AtomicBool = AtomicBool::new(false); // the day the books are of is not as it was any more
static MANY: AtomicUsize = AtomicUsize::new(0); // so many begin a family when the world is loaded
static FAMILY: Mutex<Family> = Mutex::new(Family { line: None, todo: vec![], mine: vec![], refused: vec![], dir: None, asked: None, years: None, book: None, tales: vec![], plates: vec![] });

// what is known of whoever is played
struct Family {
    line: Option<Line>, // all of it, as far as the books have it. None: nobody is played
    todo: Vec<Asks>,    // what they have not heard of yet
    mine: Vec<Mine>,
    refused: Vec<(Act, &'static str)>, // this year
    dir: Option<PathBuf>, // the saved game it comes from: the world as of its last New Year is there
    asked: Option<(Act, Option<Result<(), &'static str>>)>,
    years: Option<Years>,
    book: Option<(i32, Option<String>)>, // all their lives, as told on that day
    tales: Vec<(u32, String)>, // what is still told of the dead among them, and where
    plates: Vec<(u32, String)>, // and what is written on the houses they had
}
#[derive(Clone)]
enum Asks {
    Act(Act),
    After(usize, u32), // that player goes on as this one
    Goes(usize, i32),  // time passes for them from that day on, and they live as they do
    Stays(u32, i32),   // and it has stopped
    So(u32, Habits),   // how they live
    Joins,             // one more plays
}
// The years in which nobody could be played, as they go by
#[derive(Clone, Default, Debug)]
pub struct Years {
    pub told: Vec<(i32, String)>, // what the news of each were; when it is over, how whoever is played now came to be 21
    pub over: Option<i32>, // the first day of the game on which they are played
}
fn is<T>(l: &Mutex<T>) -> MutexGuard<'_, T> {
    l.lock().unwrap_or_else(|e| e.into_inner())
}

// before the world is loaded: how far the game has come that goes on, in hours since the midnight before its first day, and what the
// player has done in it, and who has been killed. In a new one nobody is played until somebody says so (`family`, `starts`)
pub fn begin(clock: f64, deeds: &[Deed], falls: &[Fall]) {
    *is(&FALLS) = falls.to_vec();
    DAY.store(clock.div_euclid(24.0) as i32, Relaxed);
    *is(&DEEDS) = deeds.to_vec();
    MANY.store(0, Relaxed);
    *is(&FAMILY) = Family { line: None, todo: vec![], mine: vec![], refused: vec![], dir: None, asked: None, years: None, book: None, tales: vec![], plates: vec![] };
}
// The family of a saved game, and its folder
pub fn family(text: &str, dir: &Path) {
    match text.parse() {
        Ok(l) => {
            let mut f = is(&FAMILY);
            (f.line, f.dir) = (Some(l), Some(dir.into()));
        }
        Err(e) => eprintln!("the family of this game cannot be read, it goes on without: {e}"),
    }
}
// So many players begin in this world as somebody who lives there
pub fn starts(many: usize) {
    // (somebody who could be the one the creator has made)
    if let Some(sex) = std::fs::read_to_string("characters/last.txt").ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("sex ")?.trim().parse::<f32>().ok())) {
        worldsim::people::lineage::begins_as(sex < 0.5);
    }
    MANY.store(many, Relaxed);
}
// A second player is somebody of this world from now on, if the first one is and they are not yet. Who that is is known in a moment
pub fn joins() {
    let mut f = is(&FAMILY);
    if f.line.as_ref().is_some_and(|l| l.now.len() == 1) && !f.todo.iter().any(|a| matches!(a, Asks::Joins)) {
        f.todo.push(Asks::Joins);
        AGAIN.store(true, Relaxed);
    }
}
pub fn deeds() -> Vec<Deed> {
    is(&DEEDS).clone()
}
pub fn falls() -> Vec<Fall> {
    is(&FALLS).clone()
}
// Is dead, whatever the book of this morning says
pub fn fallen(who: u32) -> bool {
    if is(&FALLS).iter().any(|f| f.who == who) {
        return true;
    }
    let (f, shown) = (is(&FAMILY), date(SHOWN.load(Relaxed)));
    let killed = |a: &Act| matches!(a.what, What::Kills(q, ..) if q == who);
    f.todo.iter().any(|a| matches!(a, Asks::Act(a) if killed(a))) || f.line.as_ref().is_some_and(|l| l.acts.iter().rev().take_while(|a| a.day >= shown - 1).any(killed))
}
// Nobody sees them in the street: they are dead, or the player is them
pub fn gone(who: u32) -> bool {
    fallen(who) || is(&FAMILY).line.as_ref().is_some_and(|l| l.now.contains(&Now::Plays(who)))
}
// the day on which something is done now, as the books count them: shortly after midnight they are still those of yesterday. A year that is over does
// not change any more
fn on() -> i32 {
    let (now, shown) = (DAY.load(Relaxed), SHOWN.load(Relaxed));
    let year = |d: i32| worldsim::people::book::year(date(d));
    date(if year(now) != year(shown) { now } else { shown })
}
// Somebody has been killed, at that hour. What was to be before it on that day has been
pub fn fell(who: u32, how: By, hour: f32) {
    let day = on();
    let mut l = is(&FALLS);
    if !l.iter().any(|f| f.who == who) {
        l.push(Fall { day, who, how, late: hour >= NOON });
        AGAIN.store(true, Relaxed);
    }
}
// That player has done it with their hands. If anybody has seen it, everybody will know who it was. Whoever plays nobody is a stranger
pub fn killed(player: usize, who: u32, seen: bool, hour: f32) {
    if !fallen(who) && !does(player, What::Kills(who, How::Killed, BLOOD | if seen { FACE } else { 0 }), hour) {
        fell(who, By::Stranger, hour);
    }
}
const BLOOD: u16 = 1 << 7; // as cards::PIECES counts them: it tells more to whoever comes to look, the later the year
const NOON: f32 = 14.0; // weddings and burials are over by then, and whoever moves house has begun
// The player has seen to this trouble of somebody, on the day the books are of: shortly after midnight that can still be yesterday
pub fn did(who: u32, what: u64, since: i32) {
    let d = Deed { day: date(SHOWN.load(Relaxed)), who, what, since };
    let mut l = is(&DEEDS);
    if !l.iter().any(|o| (o.who, o.what, o.since) == (who, what, since)) {
        l.push(d);
    }
}
pub fn seen_to(who: u32, what: u64, since: i32) -> bool {
    is(&DEEDS).iter().any(|o| (o.who, o.what, o.since) == (who, what, since))
}

// ---- Whoever is played
// who this player is right now. None: nobody, or they have died and nobody can go on yet
pub fn me(player: usize) -> Option<u32> {
    let (f, shown) = (is(&FAMILY), date(SHOWN.load(Relaxed)));
    let l = f.line.as_ref()?;
    let Now::Plays(p) = *l.now.get(player)? else { return None };
    // (whoever died today is somebody else tomorrow)
    let dead = |a: &Act| a.who == p && matches!(a.what, What::Dies(_));
    let gone = f.todo.iter().any(|a| matches!(a, Asks::Act(a) if dead(a))) || l.acts.iter().rev().take_while(|a| a.day >= shown).any(dead);
    (!gone).then_some(p)
}
pub fn day() -> i32 {
    DAY.load(Relaxed)
}
// and as whom, or for whom they wait
pub fn now(player: usize) -> Option<Now> {
    is(&FAMILY).line.as_ref()?.now.get(player).copied()
}
pub fn played() -> bool {
    is(&FAMILY).line.is_some()
}
// how they stand: what they have, who comes after them, what comes next. As of the last time the day was worked out
pub fn mine(player: usize) -> Option<Mine> {
    is(&FAMILY).mine.iter().find(|m| m.player == player).cloned()
}
// They do something, now. Whether anything comes of it is known a moment later (`would` asks before, `refused` says it afterwards)
pub fn does(player: usize, what: What, hour: f32) -> bool {
    let (Some(who), day) = (me(player), on()) else { return false };
    let mut f = is(&FAMILY);
    f.todo.push(Asks::Act(Act { day, late: hour >= NOON, who, what }));
    f.asked = None;
    AGAIN.store(true, Relaxed);
    true
}
// What would come of it if they did it now: None as long as nobody knows
pub fn would(player: usize, what: What, hour: f32) -> Option<Result<(), &'static str>> {
    let Some(who) = me(player) else { return Some(Err("is nobody")) };
    let a = Act { day: on(), late: hour >= NOON, who, what };
    let mut f = is(&FAMILY);
    if let Some((_, known)) = f.asked.as_ref().filter(|x| x.0 == a) {
        return *known;
    }
    f.asked = Some((a, None));
    drop(f);
    let work = move || {
        let r = is(&LIFE).as_ref().map_or(Err("is nobody"), |l| worldsim::threads(2).install(|| l.would(a)));
        if let Some(x) = is(&FAMILY).asked.as_mut().filter(|x| x.0 == a) {
            x.1 = Some(r);
        }
    };
    let _ = std::thread::Builder::new().name("would".into()).spawn(work);
    None
}
// what came of nothing today, and why
pub fn refused(player: usize) -> Vec<(Act, &'static str)> {
    let (who, day) = (me(player), on());
    is(&FAMILY).refused.iter().filter(|r| r.0.day == day && Some(r.0.who) == who).copied().collect()
}
// Whoever this player was has died, and that one shall go on. It is as if their will had said so
pub fn goes_on_as(player: usize, heir: u32) {
    is(&FAMILY).todo.push(Asks::After(player, heir));
    AGAIN.store(true, Relaxed);
}
// Time passes for this player from that morning of the game on, and they go on as they live. What comes of that is in the books once the day is `known`
pub fn goes_by(player: usize, day: i32) {
    is(&FAMILY).todo.push(Asks::Goes(player, date(day)));
    AGAIN.store(true, Relaxed);
}
// and it stops on that one: what they would have done from then on by themselves they do not do
pub fn stays(who: u32, day: i32) {
    let mut f = is(&FAMILY);
    f.todo.push(Asks::Stays(who, date(day)));
    if let Some(l) = &mut f.line {
        l.stays(who, date(day));
    }
}
pub fn lives_so(player: usize, h: Habits) {
    let Some(who) = me(player) else { return };
    let mut f = is(&FAMILY);
    f.todo.push(Asks::So(who, h));
    if let Some(l) = &mut f.line {
        l.lives_so(who, h);
    }
    f.mine.iter_mut().filter(|m| m.who == who).for_each(|m| m.habits = h);
}
// Nobody can be played: the years go by, on a thread. `years` says how far they are
pub fn passes(player: usize) {
    if me(player).is_some() || years().is_some_and(|y| y.over.is_none()) {
        return;
    }
    is(&FAMILY).years = Some(Years::default());
    let work = move || {
        let mut life = is(&LIFE);
        let Some(l) = life.as_mut() else { return };
        // (all of the computer may be used: nothing else happens on the screen)
        let n = std::thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(1)).clamp(2, 12);
        let mut told = |p: &worldsim::people::living::Passed| {
            if let Some(y) = is(&FAMILY).years.as_mut() {
                y.told.push((p.ad, p.news.first().map_or(String::new(), |n| n.to_string())));
            }
            true
        };
        worldsim::threads(n).install(|| l.waits(player, &mut told));
        // now it is known whose childhood it was
        let life = l.line.lives.len().saturating_sub(1);
        let grew = l.grew_up(life).unwrap_or_default();
        let mut f = is(&FAMILY);
        f.line = Some(l.line.clone());
        let from = f.years.as_ref().and_then(|y| y.told.first()).map_or(0, |t| t.0);
        f.years = Some(Years { told: grew.into_iter().filter(|g| g.0 >= from).collect(), over: Some(l.living.new_year() - date(0)) });
    };
    let _ = std::thread::Builder::new().name("years".into()).spawn(work);
}
pub fn years() -> Option<Years> {
    is(&FAMILY).years.clone()
}
// All the lives there have been, as they are told today
pub fn told() -> Option<String> {
    let day = SHOWN.load(Relaxed);
    let mut f = is(&FAMILY);
    if let Some((_, t)) = f.book.as_ref().filter(|b| b.0 == day) {
        return t.clone();
    }
    f.book = Some((day, None));
    drop(f);
    let work = move || {
        let t = is(&LIFE).as_ref().and_then(|l| l.family_book()).unwrap_or_default();
        is(&FAMILY).book = Some((day, Some(t)));
    };
    let _ = std::thread::Builder::new().name("book".into()).spawn(work);
    None
}
// Those who were played and are dead, the last one first
pub fn before() -> Vec<u32> {
    is(&FAMILY).line.as_ref().map_or(vec![], |l| l.lives.iter().rev().filter(|l| l.to < date(SHOWN.load(Relaxed))).map(|l| l.who).collect())
}
// What is written on the houses of those who were played, by the number the books have for the house
pub fn plates() -> Vec<(u32, String)> {
    is(&FAMILY).plates.clone()
}
// What somebody in that place still tells of one of them, if anything
pub fn tale(place: u32, who: u32) -> Option<String> {
    let f = is(&FAMILY);
    let l: Vec<&String> = f.tales.iter().filter(|t| t.0 == place).map(|t| &t.1).take(6).collect();
    Some(l.get(worldsim::grid::hash(who) as usize % l.len().max(1))?.to_string())
}
// ---- What a saved game holds of them: this text, and in its folder the world as it was on the last New Year. That is written by whoever writes the
// game down, on their own thread: it can take a second. Whatever is not in the books yet is in the text
pub fn text() -> String {
    let f = is(&FAMILY);
    let Some(mut line) = f.line.clone() else { return String::new() };
    f.todo.iter().for_each(|a| if let Asks::Act(a) = a { line.does(*a) });
    line.to_string()
}
pub fn keeps(dir: &Path) -> std::io::Result<()> {
    is(&LIFE).as_mut().filter(|l| !l.line.now.is_empty()).map_or(Ok(()), |l| l.keeps(dir).map_err(|e| std::io::Error::other(format!("{e:?}"))))
}

// in the days of the book
pub fn date(day: i32) -> i32 {
    SINCE.load(Relaxed) + crate::start_day() as i32 + day
}
// the first day of the game in the year after that one
pub fn new_year(day: i32) -> i32 {
    ((date(day) - SINCE.load(Relaxed)).div_euclid(365) + 1) * 365 - crate::start_day() as i32
}
// which day of the week one of the book is: 0 Monday .. 6 Sunday, as folk.rs counts them
pub fn week(day: i32) -> i32 {
    (day - date(0)).rem_euclid(7)
}
// is it known by now how that day is, with all that was done on it?
pub fn known(day: i32) -> bool {
    SHOWN.load(Relaxed) >= day && !BUSY.load(Relaxed) && !AGAIN.load(Relaxed)
}
fn look_up(l: &mut Played, day: i32, threads: usize) -> Option<Book> {
    let t0 = Instant::now();
    let b = loop {
        let (l0, f0, todo) = (deeds(), falls(), is(&FAMILY).todo.clone());
        l0.iter().for_each(|d| l.living.did(*d));
        f0.iter().for_each(|f| l.living.fell(*f));
        for a in &todo {
            match *a {
                Asks::Act(a) => l.does(a),
                Asks::After(player, heir) => {
                    l.goes_on_as(player, heir);
                }
                Asks::Goes(player, from) => l.goes_by(player, from),
                Asks::Stays(who, from) => l.line.stays(who, from),
                Asks::So(who, h) => l.line.lives_so(who, h),
                Asks::Joins => {
                    l.joins(date(day));
                }
            }
        }
        let b = worldsim::threads(threads).install(|| l.morning(date(day)));
        let mut f = is(&FAMILY);
        f.todo.drain(..todo.len());
        if f.line.is_some() {
            f.line = Some(l.line.clone());
        }
        // (somebody was helped while this was worked out: again, or they would hear tomorrow that nobody came)
        if f.todo.is_empty() && (is(&DEEDS).len(), is(&FALLS).len()) == (l0.len(), f0.len()) {
            break b.map(|(b, m)| {
                (f.mine, f.refused, f.tales, f.plates, f.asked) = (m.mine, m.refused, m.tales, m.plates, None);
                b
            });
        }
    };
    println!("people: day {day} of the game, {}, after {:.1} s", worldsim::people::book::date(date(day)), t0.elapsed().as_secs_f32());
    SHOWN.store(day, Relaxed);
    b
}
// when the world is loaded, for the first time
pub fn first(dir: &Path, threads: usize) -> Option<Book> {
    let new = Played::goes_on(None, dir, "library".as_ref(), Line::default(), 0)?;
    // (the calendar is that of the world, however far the game has come)
    SINCE.store(new.living.new_year(), Relaxed);
    let today = date(DAY.load(Relaxed));
    let (line, home) = { let f = is(&FAMILY); (f.line.clone(), f.dir.clone()) };
    let mut l = match (line, MANY.load(Relaxed)) {
        (Some(line), _) => Played::goes_on(home.as_deref(), dir, "library".as_ref(), line, today)?,
        (None, 0) => new,
        (None, many) => {
            let nobody = Played::goes_on(None, dir, "library".as_ref(), Line::default(), 0)?;
            worldsim::threads(threads).install(|| Played::begins(new.living, many, today)).unwrap_or(nobody)
        }
    };
    is(&FAMILY).line = (!l.line.now.is_empty()).then(|| l.line.clone());
    let b = look_up(&mut l, DAY.load(Relaxed), threads)?;
    *is(&LIFE) = Some(l);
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
        let mut life = is(&LIFE);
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
