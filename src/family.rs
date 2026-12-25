// The family on the screen: how whoever is played stands and who comes after them; and what comes when they die: somebody goes on as them, or nobody is
// left and the years go by until somebody born since then is 21. It lies over the pause, so the world stands still. All it says is out of the books
// (today.rs). Nobody under 18 is ever seen here: a child has a name and an age.
//   Whoever goes on does so in the same world on a later morning. The program starts again for that (main.rs): what has been built since then only
//   stands once the world is loaded anew.
use super::creator::{Looks, Scene};
use super::front::{Keys, GREY, PAPER};
use super::pause::Do;
use super::ui_kit::{rgba, Rect, UiCtx};
use super::{folk, today, towns};
use glam::DVec2;
use worldsim::people::book::{count, crowns, CROWNS};
use worldsim::people::lineage::{How, Mine, Now, What, AGE};

const BRASS: [f32; 4] = super::ui_proto::BRASS;
const NONE: u32 = u32::MAX;
const WAKES: f64 = 7.2; // at that hour somebody new gets up
const MOST: usize = 6; // so many can be chosen from

// Who is played from now on, and from the morning of which day of the game. `kept`: what the last one had is theirs
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Next {
    pub who: u32,
    pub day: i32,
    pub kept: bool,
}
impl Next {
    pub fn clock(&self) -> f64 {
        self.day as f64 * 24.0 + WAKES
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Book,
    Dead,
    Night, // the next morning is worked out
    Years,
}
pub struct Family {
    pub open: bool,
    page: Page,
    at: usize,
    show: f32,
    mouse: (f32, f32),
    was: Option<Mine>, // whoever has died, as they stood then
    chosen: u32,       // as whom they want to go on
    asked: bool,
    kept: bool,
    day: i32, // of the game: the morning that is waited for
}
// what is on a page: its head, what it says, and what can be chosen
#[derive(Clone, Default, PartialEq, Debug)]
struct Shown {
    head: String,
    text: Vec<(bool, String)>, // bright?
    lines: Vec<String>,
}
fn sum(much: f32) -> String {
    crowns(much.max(0.0) * CROWNS)
}
// who comes after them, in one line
fn after(m: &Mine) -> String {
    match m.after.first() {
        Some((h, n)) if h.years < AGE as f32 => format!("After you: {n}, {}, who has to grow up first.", years(h.years)),
        Some((h, n)) => format!("After you: {n}, {}.", years(h.years)),
        None => format!("After you: nobody. {} would go to {}.", upper(&sum(m.riches)), if m.lost_to.is_empty() { "the town" } else { &m.lost_to }),
    }
}
fn years(n: f32) -> String {
    if n < 1.0 { "not a year old".into() } else { count(n as usize, "year old", "years old") }
}
fn upper(t: &str) -> String {
    worldsim::people::book::upper(t)
}
fn place_of(n: usize) -> String {
    let end = match (n % 10, n % 100) { (_, 11..=13) => "th", (1, _) => "st", (2, _) => "nd", (3, _) => "rd", _ => "th" };
    format!("{n}{end}")
}

impl Family {
    pub fn new() -> Family {
        Family { open: false, page: Page::Book, at: 0, show: 0.0, mouse: (-1.0, -1.0), was: None, chosen: NONE, asked: false, kept: true, day: 0 }
    }
    pub fn turn(&mut self, open: bool) {
        self.open = open && today::played();
        if open {
            (self.page, self.at) = (Page::Book, 0);
        }
    }
    // Whoever is played is dead: the books hear of it at once. `mourns` opens the page, once the picture has shown it. False: nobody is played
    pub fn dies(&mut self, how: How, hour: f32) -> bool {
        if self.was.is_none() {
            self.was = today::mine(0);
            if self.was.is_some() {
                today::does(0, What::Dies(how), hour);
            }
        }
        self.was.is_some()
    }
    pub fn mourns(&mut self, day: i32) {
        (self.open, self.page, self.at, self.day, self.chosen, self.asked) = (true, Page::Dead, 0, day + 1, NONE, false);
    }
    // there is no way back from a death
    fn ends(&self) -> bool {
        self.page != Page::Book
    }
    // ---- What is on the page
    fn shows(&self) -> Shown {
        match self.page {
            Page::Book => today::mine(0).map_or(Shown { head: "NOBODY".into(), text: vec![(false, "The day is still being worked out.".into())], lines: vec!["Back".into()] }, |m| book(&m)),
            Page::Dead => self.was.as_ref().map_or(Shown::default(), dead),
            Page::Night => Shown { head: self.was.as_ref().map_or(String::new(), |m| m.name.to_uppercase()), text: vec![(false, "The night goes by.".into())], lines: vec![] },
            Page::Years => {
                let y = today::years().unwrap_or_default();
                childhood(&y.told, y.over.is_some() && today::known(self.day), today::now(0), today::mine(0).as_ref())
            }
        }
    }
    // ---- What goes on behind it
    fn goes_on(&mut self) -> Option<Next> {
        match self.page {
            Page::Night => {
                today::tick(self.day);
                if !today::known(self.day) {
                    return None;
                }
                let next = match today::now(0) { Some(Now::Plays(p) | Now::Waits(p)) => p, _ => NONE };
                if self.chosen != NONE && next != self.chosen && !std::mem::replace(&mut self.asked, true) {
                    today::goes_on_as(0, self.chosen);
                    return None;
                }
                if let Some(who) = today::me(0) {
                    return Some(Next { who, day: self.day, kept: true });
                }
                self.kept = next != NONE;
                self.page = Page::Years;
                today::passes(0);
                None
            }
            Page::Years => {
                // (the books are of that morning only once it has been worked out)
                if let Some(day) = today::years().and_then(|y| y.over) {
                    self.day = day;
                    today::tick(day);
                }
                None
            }
            _ => None,
        }
    }
    fn takes(&mut self, k: usize, s: &Shown) -> Do {
        match self.page {
            Page::Book if s.lines.get(k).is_some_and(|l| l == SEES) => {
                today::does(0, What::Heeds, 0.0);
                Do::Stay
            }
            Page::Book => {
                self.open = false;
                Do::Stay
            }
            Page::Dead => {
                self.chosen = self.was.as_ref().and_then(|m| m.after.get(k)).map_or(NONE, |h| h.0.who);
                (self.page, self.at) = (Page::Night, 0);
                Do::Stay
            }
            Page::Years => today::me(0).filter(|_| !s.lines.is_empty()).map_or(Do::Stay, |who| Do::Next(Next { who, day: self.day, kept: self.kept })),
            Page::Night => Do::Stay,
        }
    }
    pub fn draw(&mut self, ui: &mut UiCtx, whole: Rect, k: Keys) -> Do {
        self.show += ((self.open as i32 as f32) - self.show) * (1.0 - (-ui.input.dt * 16.0).exp());
        let next = self.goes_on();
        let s = self.shows();
        let show = self.show;
        let dim = |c: [f32; 4], a: f32| [c[0], c[1], c[2], c[3] * a * show];
        let size = (whole.h / 900.0).clamp(0.62, 1.8);
        let (x, row) = (whole.x + (whole.w * 0.07).clamp(28.0, 140.0), 40.0 * size);
        let w = (640.0 * size).min(whole.w - 2.0 * (x - whole.x));
        let edge = x - whole.x + w + 40.0 * size;
        // (after a death the world is hardly to be seen any more)
        ui.rect(whole, 0.0, dim(rgba(8, 10, 9, 1.0), if self.ends() { 0.82 } else { 0.45 }));
        ui.rect_grad(Rect::new(whole.x, whole.y, edge, whole.h), 0.0, dim(rgba(9, 11, 10, 1.0), 0.86), dim(rgba(15, 18, 16, 1.0), 0.86), 0.0, [0.0; 4], 0.0);
        let top = whole.y + whole.h * 0.10;
        ui.text(x, top, 34.0 * size, true, &s.head, dim(PAPER, 1.0));
        ui.rect(Rect::new(x + 2.0, top + 50.0 * size, 40.0 * size, 2.0), 0.0, dim(BRASS, 0.8));
        let mut y = top + 76.0 * size;
        let low = whole.y + whole.h - (s.lines.len() as f32 + 1.0) * row;
        for (bright, t) in &s.text {
            for l in wrap(t, &mut |t| ui.measure(16.0 * size, false, t).0, w) {
                if y < low {
                    ui.text(x, y, 16.0 * size, false, &l, dim(if *bright { PAPER } else { GREY }, 1.0));
                }
                y += 23.0 * size;
            }
            y += 7.0 * size;
        }
        y = y.min(low) + 16.0 * size;
        let k = if self.open { k } else { Keys::default() };
        let clicked = self.open && ui.input.mouse_pressed;
        let moved = ui.input.mouse != self.mouse;
        self.mouse = ui.input.mouse;
        let n = s.lines.len();
        let over = (0..n).find(|i| Rect::new(x - 14.0, y + *i as f32 * row - 8.0 * size, w, row).contains(ui.input.mouse.0, ui.input.mouse.1));
        if let (true, Some(i)) = (moved || clicked, over) {
            self.at = i;
        }
        if n > 0 {
            self.at = (self.at.min(n - 1) + n + k.down as usize - k.up as usize) % n;
        }
        for (i, l) in s.lines.iter().enumerate() {
            let on = i == self.at;
            if on {
                ui.rect(Rect::new(x - 14.0, y - 8.0 * size, w, row - 4.0), 2.0, dim([1.0, 0.98, 0.94, 0.06], 1.0));
                ui.rect(Rect::new(x - 14.0, y - 8.0 * size, 2.0, row - 4.0), 0.0, dim(BRASS, 1.0));
            }
            ui.text(x + 4.0, y, 19.0 * size, on, l, dim(if on { PAPER } else { GREY }, 1.0));
            y += row;
        }
        if !self.open {
            return Do::Stay;
        }
        if let Some(n) = next {
            return Do::Next(n);
        }
        if k.back && !self.ends() {
            self.open = false;
            return Do::Stay;
        }
        if n > 0 && (k.ok || clicked && over == Some(self.at)) { self.takes(self.at, &s) } else { Do::Stay }
    }
}
const SEES: &str = "See to it";
fn book(m: &Mine) -> Shown {
    let mut text = vec![(true, format!("{}, with {} in the purse.", upper(&years(m.age as f32)), sum(m.purse)))];
    let owes = if m.owes > 0.0 { format!(", less {} still owed", sum(m.owes)) } else { String::new() };
    text.push((false, format!("In all {}{owes}: the {} richest of {}.", sum(m.riches), place_of(m.rank.0), m.rank.1)));
    if let Some(t) = m.warned {
        text.push((true, format!("Take care: {} {t}.", m.name)));
    }
    text.push((true, after(m)));
    let mut lines = vec!["Back".to_string()];
    if m.warned.is_some() {
        lines.insert(0, SEES.into());
    }
    Shown { head: m.name.to_uppercase(), text, lines }
}
fn dead(m: &Mine) -> Shown {
    let mut text = vec![(false, format!("Dead, {}.", years(m.age as f32)))];
    if m.after.is_empty() {
        text.push((true, format!("There is nobody. {} go to {}. Nothing is kept.", upper(&sum(m.riches)), if m.lost_to.is_empty() { "the town" } else { &m.lost_to })));
        text.push((false, "Somewhere in the city a child will be born.".into()));
        return Shown { head: m.name.to_uppercase(), text, lines: vec!["The years go by".into()] };
    }
    text.push((true, format!("All there was, {}, goes to whoever you go on as.", sum(m.riches))));
    let lines = m.after.iter().take(MOST).map(|(h, n)| if h.years < AGE as f32 { format!("Go on as {n}, {}, once grown up", years(h.years)) } else { format!("Go on as {n}, {}", years(h.years)) }).collect();
    Shown { head: m.name.to_uppercase(), text, lines }
}
// the years that nobody could be played in. `over`: somebody can again
fn childhood(told: &[(i32, String)], over: bool, now: Option<Now>, m: Option<&Mine>) -> Shown {
    let some: Vec<&(i32, String)> = told.iter().filter(|t| !t.1.is_empty() && t.1 != "A quiet year.").collect();
    // (while they go by the last ones, afterwards some from beginning to end)
    let shown: Vec<_> = if over { let step = (some.len() as f32 / 12.0).max(1.0); (0..some.len().min(12)).map(|i| some[(i as f32 * step) as usize]).collect() } else { some.iter().rev().take(12).rev().copied().collect() };
    let text = shown.into_iter().map(|(y, t)| (over, format!("{y}: {t}"))).collect();
    match (over, m) {
        (true, Some(m)) => Shown { head: m.name.to_uppercase(), text, lines: vec![format!("Go on as {}, {}", m.name, years(m.age as f32))] },
        _ => Shown { head: told.last().map_or(String::new(), |t| t.0.to_string()), text: if told.is_empty() { vec![(false, if matches!(now, Some(Now::Waits(_))) { "Somebody has to grow up first.".into() } else { "The years go by.".into() })] } else { text }, lines: vec![] },
    }
}
fn wrap(t: &str, wide: &mut dyn FnMut(&str) -> f32, most: f32) -> Vec<String> {
    let mut o = vec![String::new()];
    for w in t.split(' ') {
        let l = o.last().unwrap();
        let with = if l.is_empty() { w.to_string() } else { format!("{l} {w}") };
        if wide(&with) > most && !l.is_empty() { o.push(w.into()) } else { *o.last_mut().unwrap() = with }
    }
    o
}

// ---- Somebody of the books in the world
// about where they live, as the land counts: known before the world is loaded
pub fn lives_at(who: u32) -> Option<DVec2> {
    let b = towns::people()?;
    let at = b.house(b.home(who)).at;
    Some(DVec2::new(at.0 as f64, at.1 as f64))
}
// where they get up: beside a bed in their home, else on its floor. Which way they look, and how high it is there
pub fn wakes(who: u32) -> Option<(DVec2, f32, f32)> {
    let k = *folk::numbers().0.get(&towns::people()?.home(who))?;
    let s = &towns::get()?.solids[k as usize];
    let spots = folk::spots(k)?;
    let spot = spots.iter().find(|s| s.sort == folk::Sort::Bed).or(spots.first())?;
    let (at, way) = (s.at + s.turn(spot.stand).as_dvec2(), s.turn(spot.face));
    Some((at, way.x.atan2(way.y), s.floor() + spot.storey as f32 * s.inner?.high))
}
// the person they are, as text: with the face they have had in the street all along (folk.rs makes them by the same numbers)
pub fn looks(sc: &mut Scene, who: u32) -> Option<String> {
    let b = towns::people()?;
    let l = Looks { woman: b.is_woman(who), age: b.age(who, b.today) as f32, kin: worldsim::grid::hash(b.family_of(who)) };
    Some(Scene::from_stock(&sc.stock(), worldsim::grid::hash(who ^ 0x7ea1), Some(l)).text())
}
