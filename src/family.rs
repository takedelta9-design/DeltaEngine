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
use glam::{DVec2, Vec2};
use worldsim::people::book::{count, crowns, CROWNS};
use worldsim::people::lineage::{why_not, Habits, How, Mine, Money, Now, What, AGE, MONEYS};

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
    Lives, // all there have been
    Live,  // how they live while time passes
    Passes(Option<i32>), // time, until that day or until something happens
    Wakes,
    Locked(i32), // up, until that day of the game
    Dead,
    Night, // the next morning is worked out
    Years,
}
pub struct Family {
    pub open: bool,
    whose: usize, // which player looks at the book. All that comes after a death is the first one's
    page: Page,
    at: usize,
    show: f32,
    mouse: (f32, f32),
    now: Option<Mine>, // whoever is played, as they stood this morning
    was: Option<Mine>, // whoever has died, as they stood then
    how: Option<(How, f32)>, // of what and at what hour, as long as the books have not heard of it
    chosen: u32,       // as whom they want to go on
    asked: bool,
    kept: bool,
    day: i32, // of the game: the morning that is waited for
    from: i32, // since when time passes
    inside: bool, // they are locked up while it passes: nothing is worth stopping for
    begun: i32, // the New Year until which it is known what they will do by themselves
    so: Habits, // how they live, while it is being changed
    halt: Option<(i32, String)>, // the morning on which there is something to say to them, and what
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
        Family { open: false, whose: 0, page: Page::Book, at: 0, show: 0.0, mouse: (-1.0, -1.0), now: None, was: None, how: None, chosen: NONE, asked: false, kept: true, day: 0, from: 0, inside: false, begun: 0, so: Habits::default(), halt: None }
    }
    pub fn turn(&mut self, day: i32, whose: usize) {
        (self.open, self.whose) = (today::me(whose).is_some(), whose);
        (self.page, self.at, self.day) = (Page::Book, 0, day);
    }
    // Once a picture: has whoever is played died in the night, of an illness or their age? Then somebody else has their place in the books already
    pub fn died(&mut self) -> bool {
        if self.was.is_some() {
            return false;
        }
        let now = today::now(0);
        if let Some(m) = self.now.take_if(|m| now != Some(Now::Plays(m.who))) {
            today::stays(m.who, self.day);
            self.was = Some(m);
            return true;
        }
        self.now = today::mine(0).or(self.now.take());
        false
    }
    // A court has sent them to prison: true if the page for it is open now
    pub fn put_away(&mut self, day: i32) -> bool {
        let Some(until) = self.now.as_ref().filter(|m| self.was.is_none() && Some(m.who) == today::me(0)).and_then(|m| m.locked).map(|d| d - today::date(0)).filter(|d| *d > day) else { return false };
        (self.open, self.whose, self.page, self.at, self.day) = (true, 0, Page::Locked(until), 0, day);
        true
    }
    // Whoever is played is dead. `mourns` opens the page, once the picture has shown it. False: nobody is played
    pub fn dies(&mut self, how: How, hour: f32) -> bool {
        if self.was.is_none() {
            self.was = self.now.take();
            self.how = self.was.as_ref().map(|_| (how, hour));
        }
        self.was.is_some()
    }
    pub fn mourns(&mut self, day: i32) {
        (self.open, self.whose, self.page, self.at, self.day, self.chosen, self.asked) = (true, 0, Page::Dead, 0, day + self.how.is_some() as i32, NONE, false);
    }
    // there is no way back from a death
    fn ends(&self) -> bool {
        matches!(self.page, Page::Dead | Page::Night | Page::Years | Page::Locked(_)) || self.inside
    }
    // ---- What is on the page
    fn shows(&self) -> Shown {
        match self.page {
            Page::Book => today::mine(self.whose).map_or(Shown { head: "NOBODY".into(), text: vec![(false, "The day is still being worked out.".into())], lines: vec!["Back".into()] }, |m| book(&m, &today::refused(self.whose).iter().map(|r| why_not(r.0.what, r.1)).collect::<Vec<_>>())),
            Page::Lives => Shown { head: "THOSE BEFORE YOU".into(), text: today::told().map_or(vec![(false, "...".into())], |t| t.lines().map(|l| (false, l.to_string())).collect()), lines: vec!["Back".into()] },
            Page::Live => today::mine(self.whose).map_or(Shown::default(), |m| lives(self.so, &m)),
            Page::Passes(_) => Shown { head: date(self.day), text: vec![(false, "Time goes by.".into())], lines: vec![] },
            Page::Locked(until) => locked_up(until, self.now.as_ref()),
            Page::Wakes => wakes_up(self.day, self.halt.as_ref().filter(|h| h.0 <= self.day).map(|h| h.1.as_str()), self.now.as_ref()),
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
            Page::Passes(until) => {
                today::tick(self.day);
                if !today::known(self.day) {
                    return None;
                }
                // (they have died while it passed)
                if self.died() {
                    self.mourns(self.day);
                    return None;
                }
                let arrived = self.day > self.from && (until.is_some_and(|u| self.day >= u) || !self.inside && (self.halt.as_ref().is_some_and(|h| h.0 <= self.day) || self.day >= self.from + 2 * 365));
                if arrived {
                    (self.page, self.at) = (Page::Wakes, 0);
                    (0..2).filter_map(today::me).for_each(|who| today::stays(who, self.day));
                    return None;
                }
                // (what they will do by themselves this year comes first: it can change what happens)
                let year = today::new_year(self.day);
                if self.begun != year && !self.inside && until != Some(self.day + 1) {
                    self.begun = year;
                    (0..2).filter(|k| today::me(*k).is_some()).for_each(|k| today::goes_by(k, self.day));
                    return None;
                }
                // (what counts for one of them counts for both)
                self.halt = (0..2).filter_map(|k| today::mine(k).and_then(|m| Some((m.stop?, m.name)))).min_by_key(|s| s.0.day).map(|(s, name)| (s.day - today::date(0), if Some(s.who) == today::me(1) { format!("{name}: {}", s.text) } else { s.text }));
                let stops = [self.halt.as_ref().map(|h| h.0), Some(self.from + 2 * 365)].map(|d| d.filter(|_| !self.inside));
                let next = [until, stops[0], stops[1], Some(today::new_year(self.day))];
                self.day = next.into_iter().flatten().min().unwrap().max(self.day + 1);
                None
            }
            _ => None,
        }
    }
    fn takes(&mut self, k: usize, s: &Shown) -> Do {
        match self.page {
            Page::Book => {
                (self.from, self.at, self.inside, self.begun) = (self.day, 0, false, 0);
                match s.lines.get(k).map_or("", |l| l.as_str()) {
                    SEES => {
                        today::does(self.whose, What::Heeds, 0.0);
                    }
                    MORNING => self.page = Page::Passes(Some(self.day + 1)),
                    SATURDAY => self.page = Page::Passes(Some(self.day + 1 + (4 - today::week(today::date(self.day))).rem_euclid(7))),
                    HAPPENS => self.page = Page::Passes(None),
                    LIVES => self.page = Page::Lives,
                    LIVE => (self.page, self.so) = (Page::Live, today::mine(self.whose).map_or(Habits::default(), |m| m.habits)),
                    _ => self.open = false,
                }
                Do::Stay
            }
            Page::Lives => {
                self.page = Page::Book;
                Do::Stay
            }
            Page::Live => {
                match today::mine(self.whose).filter(|_| k + 1 < s.lines.len()) {
                    Some(m) => self.so = other(self.so, k, &m),
                    None => {
                        today::lives_so(self.whose, self.so);
                        (self.page, self.at) = (Page::Book, 0);
                    }
                }
                Do::Stay
            }
            Page::Locked(until) => {
                (self.page, self.from, self.at, self.inside) = (Page::Passes(Some(until)), self.day, 0, true);
                Do::Stay
            }
            Page::Wakes => {
                (self.open, self.inside) = (false, false);
                Do::Wakes(self.day as f64 * 24.0 + WAKES)
            }
            Page::Passes(_) => Do::Stay,
            Page::Dead => {
                self.chosen = self.was.as_ref().and_then(|m| m.after.get(k)).map_or(NONE, |h| h.0.who);
                // (their last word, and then the end: the books hear of both at once)
                if let Some((how, hour)) = self.how.take() {
                    if self.chosen != NONE {
                        today::does(0, What::Names([self.chosen, NONE, NONE]), hour);
                    }
                    today::does(0, What::Dies(how), hour);
                }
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
            match self.page {
                Page::Lives => self.page = Page::Book,
                Page::Live => return self.takes(n - 1, &s),
                Page::Wakes => return self.takes(0, &s),
                Page::Passes(_) => {} // (it stops by itself)
                _ => self.open = false,
            }
            return Do::Stay;
        }
        if n > 0 && (k.ok || clicked && over == Some(self.at)) { self.takes(self.at, &s) } else { Do::Stay }
    }
}
// The second player is somebody of the books as well. They have no page for what comes after a death: they leave the game, and the next time they join it
// is as whoever came after them, once that one is 21
#[derive(Default)]
pub struct Second {
    who: Option<u32>,
}
impl Second {
    // once a picture: have they died in the night?
    pub fn died(&mut self) -> bool {
        let now = today::me(1);
        if self.who.is_some() && now != self.who {
            self.who = None;
            return true;
        }
        self.who = now;
        false
    }
    pub fn dies(&mut self, how: How, hour: f32) {
        if self.who.take().is_some() {
            today::does(1, What::Dies(how), hour);
        }
    }
    // until which day they are locked up, in words
    pub fn locked(&self) -> Option<String> {
        today::mine(1).and_then(|m| m.locked).filter(|d| *d > today::date(today::day())).map(worldsim::people::book::date)
    }
}
const SEES: &str = "See to it";
const MORNING: &str = "Let time pass until tomorrow";
const SATURDAY: &str = "Until Saturday";
const HAPPENS: &str = "Until something happens";
const LIVE: &str = "How you live";
const LIVES: &str = "All the lives there have been";
fn date(day: i32) -> String {
    worldsim::people::book::date(today::date(day)).to_uppercase()
}
fn wakes_up(day: i32, said: Option<&str>, m: Option<&Mine>) -> Shown {
    let mut text: Vec<(bool, String)> = said.map(|t| (true, format!("{}.", upper(t)))).into_iter().collect();
    if let Some(m) = m {
        text.push((false, format!("{} in the purse, {} in all.", upper(&sum(m.purse)), sum(m.riches))));
        text.push((false, after(m)));
    }
    Shown { head: date(day), text, lines: vec!["Get up".into()] }
}
// What goes on by itself while time passes, a line for each
fn lives(h: Habits, m: &Mine) -> Shown {
    let named = |l: &[(u32, String)], k: u32| l.iter().find(|x| x.0 == k).map(|x| x.1.clone());
    let with = |k: u32| if k == NONE { "at home".into() } else { named(&m.company, k).map_or("with somebody".into(), |n| format!("with {n}")) };
    let mut lines = vec![format!("Evenings: {}", with(h.evenings[0])), format!("Other evenings: {}", with(h.evenings[1]))];
    lines.push(format!("What is left over: {}", match h.money { Money::Purse => "stays in the purse", Money::Houses => "goes into houses", Money::Business => "goes into the business" }));
    lines.push(format!("On the side: {}", named(&m.sides, h.side).unwrap_or("nothing".into())));
    lines.push(format!("How often: {}", if h.often { "whenever there is something" } else { "now and then" }));
    lines.push("Back".into());
    Shown { head: "HOW YOU LIVE".into(), text: vec![(false, "This goes on by itself while time passes. Nobody marries, moves or sells anything without you.".into())], lines }
}
// the next one there is to choose, for that line
fn other(mut h: Habits, line: usize, m: &Mine) -> Habits {
    let next = |l: &[(u32, String)], k: u32, none: u32| l.get(l.iter().position(|x| x.0 == k).map_or(0, |i| i + 1)).map_or(none, |x| x.0);
    match line {
        0 | 1 => {
            h.evenings[line] = next(&m.company, h.evenings[line], NONE);
            if h.evenings[line] == h.evenings[1 - line] && h.evenings[line] != NONE {
                h.evenings[line] = next(&m.company, h.evenings[line], NONE);
            }
        }
        2 => h.money = MONEYS[(h.money as usize + 1) % MONEYS.len()],
        3 => h.side = next(&m.sides, h.side, 0),
        _ => h.often = !h.often,
    }
    h
}
fn locked_up(until: i32, m: Option<&Mine>) -> Shown {
    let mut text = vec![(true, format!("You are locked up. The doors open again on {}.", worldsim::people::book::date(today::date(until))))];
    if m.is_some_and(|m| !m.after.is_empty()) {
        text.push((false, "At home they have to do without you.".into()));
    }
    Shown { head: m.map_or(String::new(), |m| m.name.to_uppercase()), text, lines: vec!["Let the time pass".into()] }
}
// `no`: why nothing came of what they wanted today
fn book(m: &Mine, no: &[String]) -> Shown {
    let mut text = vec![(true, format!("{}, with {} in the purse.", upper(&years(m.age as f32)), sum(m.purse)))];
    let owes = if m.owes > 0.0 { format!(", less {} still owed", sum(m.owes)) } else { String::new() };
    text.push((false, format!("In all {}{owes}: the {} richest of {}.", sum(m.riches), place_of(m.rank.0), m.rank.1)));
    if let Some(t) = m.warned {
        text.push((true, format!("Take care: {} {t}.", m.name)));
    }
    text.extend(no.iter().map(|t| (false, format!("{t}."))));
    text.push((true, after(m)));
    // (there is one clock, and the first player has it)
    let time: &[&str] = if m.player == 0 { &[MORNING, SATURDAY, HAPPENS] } else { &[] };
    let mut lines: Vec<String> = time.iter().chain(&[LIVE, LIVES, "Back"]).map(|l| l.to_string()).collect();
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
// what is written on a house somebody who was played has had, for whoever stands before it and looks at it
pub fn plate(at: DVec2, look: Vec2) -> Option<String> {
    let l = today::plates();
    if l.is_empty() {
        return None;
    }
    let (numbers, towns) = (folk::numbers(), towns::get()?);
    let near = l.into_iter().filter_map(|(home, text)| {
        let s = &towns.solids[*numbers.0.get(&home)? as usize];
        let to = towns::off(at, s.at);
        (to.length() < s.half.max_element() + 3.0 && to.dot(look) > to.length() * 0.7).then_some((to.length(), text))
    });
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1)
}
// the person they are, as text: with the face they have had in the street all along (folk.rs makes them by the same numbers)
pub fn looks(sc: &mut Scene, who: u32) -> Option<String> {
    let b = towns::people()?;
    let l = Looks { woman: b.is_woman(who), age: b.age(who, b.today) as f32, kin: worldsim::grid::hash(b.family_of(who)) };
    Some(Scene::from_stock(&sc.stock(), worldsim::grid::hash(who ^ 0x7ea1), Some(l)).text())
}

#[cfg(test)]
mod tests {
    use super::*;
    use worldsim::people::lineage::{Goes, Heir};
    fn mine(after: Vec<(Heir, String)>) -> Mine {
        Mine { player: 0, who: 7, name: "Ada Holt".into(), age: 52, home: 3, job: NONE, pay: 0.0, habits: Habits::default(), company: vec![(3, "Tom Reed".into()), (9, "Ann Lisle".into())], sides: vec![(5, "burglary".into())], locked: None, purse: 0.05, owes: 0.0, riches: 1.5, rank: (22, 6100), warned: None, after, lost_to: "her cousin".into(), stop: None }
    }
    fn heir(who: u32, years: f32, name: &str) -> (Heir, String) {
        (Heir { who, by: Goes::Children, years, gets: 1.5 }, name.into())
    }
    #[test]
    fn family_says_who_comes_after() {
        let m = mine(vec![heir(9, 24.3, "Tom Holt"), heir(10, 7.9, "Mary Holt")]);
        assert_eq!(after(&m), "After you: Tom Holt, 24 years old.");
        assert_eq!(after(&mine(vec![heir(10, 7.9, "Mary Holt")])), "After you: Mary Holt, 7 years old, who has to grow up first.");
        assert_eq!(after(&mine(vec![])), "After you: nobody. 9,000 crowns would go to her cousin.");
        let b = book(&m, &[why_not(What::Works(3), "takes nobody on")]);
        assert!(b.text.iter().any(|t| t.1 == "In all 9,000 crowns: the 22nd richest of 6100.") && b.text.iter().any(|t| t.1.contains("takes nobody on")), "{b:?}");
        assert!(!b.lines.contains(&SEES.to_string()) && b.lines.last().unwrap() == "Back");
        let b = book(&Mine { warned: Some("coughs"), ..m }, &[]);
        assert!(b.lines[0] == SEES && b.text.iter().any(|t| t.1 == "Take care: Ada Holt coughs."), "{b:?}");
    }
    // what can be chosen after a death: everybody who could go on, in their order, else only that the years go by
    #[test]
    fn family_after_a_death() {
        let d = dead(&mine(vec![heir(9, 24.3, "Tom Holt"), heir(10, 7.9, "Mary Holt")]));
        assert_eq!(d.lines, ["Go on as Tom Holt, 24 years old", "Go on as Mary Holt, 7 years old, once grown up"]);
        let d = dead(&mine(vec![]));
        assert!(d.lines == ["The years go by"] && d.text.iter().any(|t| t.1.contains("9,000 crowns go to her cousin. Nothing is kept.")), "{d:?}");
        let told: Vec<(i32, String)> = (0..21).map(|k| (1900 + k, if k % 5 == 4 { "A quiet year.".into() } else { format!("something of year {k}") })).collect();
        let on = childhood(&told[..9], false, None, None);
        assert!(on.head == "1908" && on.lines.is_empty() && on.text.len() == 8, "{on:?}");
        let m = mine(vec![]);
        let over = childhood(&told, true, Some(Now::Plays(7)), Some(&m));
        assert!(over.head == "ADA HOLT" && over.lines == ["Go on as Ada Holt, 52 years old"] && over.text.len() == 12 && over.text[0].1.starts_with("1900"), "{over:?}");
    }
    // Every line goes round through all there is and comes back to where it was, and nobody has both evenings
    #[test]
    fn family_says_how_they_live() {
        let m = mine(vec![]);
        let l = lives(Habits::default(), &m).lines;
        assert!(l.len() == 6 && l[0] == "Evenings: at home" && l[3] == "On the side: nothing", "{l:?}");
        for (line, many) in [(0, 3), (1, 3), (2, 3), (3, 2), (4, 2)] {
            let mut h = Habits::default();
            for k in 1..=many {
                h = other(h, line, &m);
                assert_eq!(h == Habits::default(), k == many, "line {line} after {k}: {h:?}");
            }
        }
        let h = other(other(Habits::default(), 0, &m), 1, &m);
        assert!(h.evenings == [3, 9] && lives(h, &m).lines[1] == "Other evenings: with Ann Lisle", "{h:?}");
    }
    #[test]
    fn family_counts() {
        assert_eq!([1, 2, 3, 4, 11, 12, 13, 21, 102, 111].map(place_of), ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "102nd", "111th"]);
    }
    // The whole of it in the world that is there: somebody begins, time passes, they die and go on as whoever is left, or are born again. It is
    // saved and goes on on the same morning. It takes all there is of today.rs, so it runs alone: FAMILY=1
    #[test]
    fn family_is_played() {
        let Some(dir) = begun() else { return };
        let mut f = Family::new();
        assert!(!f.died() && f.now.is_some(), "somebody is played");
        let (at, way, high) = wakes(today::me(0).unwrap()).expect("they have a home to wake up in");
        println!("RESULT {} at {at:.1?} looking {way:.2}, {high:.1} high", f.now.as_ref().unwrap().name);
        let run = |f: &mut Family, most: u64| {
            let t0 = Instant::now();
            loop {
                let n = f.goes_on();
                if n.is_some() || matches!(f.page, Page::Wakes | Page::Dead) || f.page == Page::Years && !f.shows().lines.is_empty() {
                    return n;
                }
                assert!(t0.elapsed().as_secs() < most, "{:?} does not end", f.page);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        let choose = |f: &mut Family, what: &str| {
            let s = f.shows();
            let k = s.lines.iter().position(|l| l.starts_with(what)).unwrap_or_else(|| panic!("no {what} in {s:?}"));
            f.takes(k, &s)
        };
        let mut day = 0;
        let (mut lives, mut born) = (1, 0);
        for step in 0..14 {
            f.turn(day, 0);
            choose(&mut f, if step % 3 == 0 { SATURDAY } else { HAPPENS });
            assert_eq!(run(&mut f, 200), None);
            if f.page == Page::Wakes {
                let s = f.shows();
                println!("RESULT {} | {}", s.head, s.text.iter().map(|t| t.1.as_str()).collect::<Vec<_>>().join(" | "));
                let Do::Wakes(clock) = choose(&mut f, "Get up") else { panic!() };
                assert!(clock > day as f64 * 24.0 + 24.0);
                day = (clock / 24.0) as i32;
                if step % 5 != 4 {
                    continue;
                }
                assert!(f.dies(How::Hunger, 9.0));
                f.mourns(day);
            }
            // dead: on as the first one, or as nobody
            let before = f.was.clone().unwrap();
            let s = f.shows();
            println!("RESULT {} | {} -> {}", s.head, s.text.iter().map(|t| t.1.as_str()).collect::<Vec<_>>().join(" | "), s.lines[0]);
            f.takes(0, &s);
            let next = run(&mut f, 600).unwrap_or_else(|| {
                let s = f.shows();
                println!("RESULT {} | {}", s.head, s.text.iter().map(|t| t.1.as_str()).collect::<Vec<_>>().join(" | "));
                match choose(&mut f, "Go on as") { Do::Next(n) => n, d => panic!("{d:?}") }
            });
            assert_eq!(Some(next.who), today::me(0));
            let m = today::mine(0).unwrap();
            assert!(m.who != before.who && m.age >= AGE && next.day > day, "{m:?}");
            assert_eq!(next.kept, !before.after.is_empty());
            (lives, born) = (lives + 1, born + !next.kept as i32);
            // saved, and loaded by the program that starts then
            let out = std::env::temp_dir().join(format!("family-{}", std::process::id()));
            let text = today::text();
            today::keeps(&out).unwrap();
            today::begin(next.clock(), &[], &[]);
            today::family(&text, &out);
            assert!(today::first(std::path::Path::new(&dir), 2).is_some());
            let again = today::mine(0).unwrap();
            std::fs::remove_dir_all(&out).unwrap();
            assert_eq!(again, m, "it is not the same after it was saved");
            (f, day) = (Family::new(), next.day);
            f.died();
        }
        println!("RESULT {lives} lives, {born} of them born again, until {}", date(day));
    }
    // a new game with one player, in the world that is there
    fn begun() -> Option<String> {
        let dir = crate::landmap::dir();
        if !std::path::Path::new(&dir).join("living.bin").is_file() || std::env::var("FAMILY").is_err() {
            println!("SKIPPED: needs FAMILY=1 and living.bin in {dir}");
            return None;
        }
        crate::world::set_world(&crate::params::Params::default());
        today::begin(8.2, &[], &[]);
        today::starts(1);
        towns::load(&|_| {});
        Some(dir)
    }
    // A second one joins and is somebody else. When they die, whoever comes after them is there the next morning or later, and the first one is who they
    // were. (Runs alone as well)
    #[test]
    fn family_of_two() {
        if begun().is_none() {
            return;
        }
        let known = |day: i32| {
            let t0 = Instant::now();
            loop {
                today::tick(day);
                if today::known(day) { return }
                assert!(t0.elapsed().as_secs() < 200, "day {day} is not known");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        let one = today::me(0).unwrap();
        let mut two = Second::default();
        assert!(!two.died() && today::me(1).is_none());
        today::joins();
        known(0);
        let first = today::me(1).expect("the second one is nobody");
        assert!(first != one && !two.died() && today::mine(1).unwrap().age >= AGE && two.locked().is_none());
        today::does(1, What::Names([one, NONE, NONE]), 9.0);
        known(1);
        two.dies(How::Accident, 10.0);
        assert!(today::me(1).is_none() && today::me(0) == Some(one));
        known(2);
        println!("RESULT {first} was the second player, now it is {:?}; the first is {:?}", today::now(1), today::now(0));
        assert!(today::me(0) == Some(one) && !matches!(today::now(1), Some(Now::Plays(p)) if p == one || p == first));
        // both go on for a while, and what is saved knows them both
        for day in [40, 200, 400] {
            (0..2).filter(|k| today::me(*k).is_some()).for_each(|k| today::goes_by(k, day));
            known(day);
        }
        assert_eq!(today::text().lines().filter(|l| l.starts_with("now ")).count(), 2);
    }
    use std::time::Instant;
}
