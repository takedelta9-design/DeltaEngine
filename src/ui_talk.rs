// Talking to somebody of the town: what they said last, and what can be asked. E (or X) begins it, walking away ends it. Over the heads of
// others stands what they call out by themselves.
use super::folk::{self, Folk};
use super::npc::NpcManager;
use super::ui_kit::{rgba, InputMode, Rect, UiCtx, PLAYER_COLORS};
use crate::creator::Scene;
use worldsim::people::book::folk::{Ask, WHERE};
use worldsim::people::lineage::{Side, What};

const INK: [f32; 4] = [0.93, 0.90, 0.85, 1.0];
const INK_MUTED: [f32; 4] = [0.70, 0.68, 0.63, 1.0];
const INK_DIM: [f32; 4] = [0.50, 0.49, 0.46, 1.0];
const RULE: [f32; 4] = [0.92, 0.89, 0.84, 0.14];
fn soft(c: [f32; 4], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], c[3] * a]
}
const FIRST: [(&str, Option<Ask>); 12] = [
    ("Who are you?", Some(Ask::Who)),
    ("What do you do for a living?", Some(Ask::Work)),
    ("Do you have a family?", Some(Ask::Family)),
    ("Who does your house belong to?", Some(Ask::House)),
    ("Who are your friends?", Some(Ask::Friends)),
    ("Is there anybody you don't get along with?", Some(Ask::Feuds)),
    ("Tell me about this place.", Some(Ask::Town)),
    ("Any news?", Some(Ask::News)),
    ("Is anybody ill?", Some(Ask::Health)),
    ("Does anybody here need help?", Some(Ask::Help)),
    ("Where do I find ...", None),
    ("Goodbye.", None),
];
const OFFER: [&str; 2] = ["I will see to it.", "I can't help with that."];
const FETCH: &str = "I will get somebody to come."; // to what has to be learnt first
const SPEAK: &str = "I will talk to them for you."; // where it is not work that helps
const DARK: f32 = 3.4; // seconds the picture is away while the player is at work, with coming and going
#[derive(Clone, Copy, PartialEq, Default)]
enum Page { #[default] First, Places, Offer, Us } // what is asked, places to ask for, a trouble the player can see to, what the two could be to each other
// somebody's trouble, as today.rs wants to hear of it
#[derive(Clone, Copy)]
struct Job { who: u32, what: u64, since: i32, hours: f32, fetch: bool, speak: bool }
const WHERE_AT: usize = 10; // the line of FIRST that leads to the places
const US: &str = "About the two of us ..."; // before the last one, if somebody of the books is played
const EVENING: f32 = 2.5; // hours
// what whoever is played can want of somebody: what they say, the act it is in the books, and what the other one says if it can be
fn wants(b: &worldsim::people::book::Book, me: u32, who: u32) -> Vec<(String, What, &'static str)> {
    let mut o = vec![("Shall we spend the evening together?".to_string(), What::Meets(who), "Why not. Come in, sit down.")];
    if let Some((f, _)) = b.work(who, b.today).filter(|w| b.work(me, b.today).is_none_or(|m| m.0 != w.0)) {
        o.push((format!("Is there work for me at {}?", b.firm(f)), What::Works(f), "We can use somebody. Be there in the morning."));
    }
    o.push(if b.partners(me).contains(&who) { ("I would like us to have a child.".into(), What::Child, "So would I.") } else { ("Will you marry me?".into(), What::Weds(who), "Yes. I will.") });
    o.push(("If anything happens to me, all I have shall be yours.".into(), What::Names([who, u32::MAX, u32::MAX]), "Don't talk like that. But I will remember it."));
    o.push(("Could you lend me something?".into(), What::Borrows(Side::Person(who), LENT), "Here. I know that I will get it back."));
    o
}
const LENT: f32 = 0.02; // a week's pay
// why not, as they say it
fn no(why: &str) -> String {
    match why {
        "does not know them well enough" => "I hardly know you.",
        "does not see them that way" => "I don't see you that way. I am sorry.",
        "is married" => "One of us is married, have you forgotten?",
        "has other plans" | "does not trust them" => "I would rather not.",
        "is of the family" => "We are family.",
        "takes nobody on" => "We have nobody to spare the money for.",
        "will not have them back" => "Not you. Not again.",
        "is too far away" => "You live much too far away for that.",
        "has not that much to lend" => "I have nothing to spare myself.",
        "owes enough already" => "You owe enough already.",
        "has a small one, or one on the way" => "Not now. There is one already that keeps us awake.",
        _ => return format!("That cannot be: {why}."),
    }.into()
}
#[derive(Default)]
pub struct Talk {
    with: Option<u32>, // the number of their body (Npc::id)
    who: u32,
    name: String, // as far as the player knows it
    under: String,
    said: String,
    at: usize,
    page: Page,
    job: Option<Job>,
    busy: Option<f32>, // the player is at it, so many seconds
    pub warmth: f32, // and what company it was (daily.rs)
    pub passed: f32, // hours that have gone by over it; whoever keeps the time takes them
    asked: Vec<Ask>,
    pub player: usize, // who speaks with them
    wish: Option<(What, &'static str)>, // they think about it
    choice: Option<usize>,
    pub thing: Option<super::daily::Spot>, // not somebody but something they stand before (daily.rs)
    pub doing: Option<super::daily::Doing>, // and they are at it
    pub stops: bool, // they have had enough of it
    mouse: (f32, f32),
    pub show: f32,
}
impl Talk {
    pub fn open(&self) -> bool {
        self.with.is_some() || self.thing.is_some() || self.doing.is_some()
    }
    // what this thing is good for
    pub fn at(&mut self, s: super::daily::Spot) {
        *self = Talk { name: s.name.clone(), under: s.under.clone(), thing: Some(s), show: self.show, mouse: self.mouse, player: self.player, ..Default::default() };
    }
    pub fn chosen(&mut self) -> Option<usize> {
        self.choice.take()
    }
    pub fn closes(&mut self) {
        (self.thing, self.choice) = (None, None);
        self.name.clear();
    }
    fn lines(&self) -> Vec<String> {
        if let Some(s) = &self.thing {
            return s.offers.iter().map(|o| o.line.clone()).collect();
        }
        match self.page {
            Page::First => {
                let mut l: Vec<String> = FIRST.iter().map(|f| f.0.to_string()).collect();
                if self.me().is_some() {
                    l.insert(l.len() - 1, US.into());
                }
                l
            }
            Page::Us => self.wants().into_iter().map(|w| w.0).chain(["Something else.".to_string()]).collect(),
            Page::Places => WHERE.iter().map(|w| format!("Where do I find {}?", w.0)).chain(["Something else.".to_string()]).collect(),
            Page::Offer => vec![if self.job.is_some_and(|j| j.speak) { SPEAK } else if self.job.is_some_and(|j| j.fetch) { FETCH } else { OFFER[0] }.to_string(), OFFER[1].to_string()],
        }
    }
    fn me(&self) -> Option<u32> {
        crate::today::me(self.player).filter(|m| *m != self.who)
    }
    fn wants(&self) -> Vec<(String, What, &'static str)> {
        crate::towns::people().zip(self.me()).map_or(vec![], |(b, me)| wants(&b, me, self.who))
    }
    fn names(&mut self, folk: &Folk) {
        let Some(b) = folk.book() else { return };
        let known = folk.known.contains_key(&self.who);
        self.name = if known { b.name(self.who) } else if b.is_woman(self.who) { "A woman you don't know".into() } else { "A man you don't know".into() };
        let deed = folk.dweller(self.who).and_then(|d| d.now(folk.hour())).map(|n| n.deed.what);
        let title = b.title(self.who).map(|t| t.0.to_string());
        self.under = match (known, title, deed) { (true, Some(t), _) => t, (true, None, _) => "no work".into(), (false, Some(t), Some(folk::Do::Work)) => t, _ => String::new() };
    }
    pub fn begin(&mut self, folk: &mut Folk, npcs: &mut NpcManager, k: usize) {
        let n = &mut npcs.npcs[k];
        let (Some(f), Some(b)) = (n.folk.as_mut(), folk.book().cloned()) else { return };
        f.talk = true;
        let known = folk.known.contains_key(&f.who);
        let like = folk.like(f.who);
        // what the day is about for them comes first
        let mut said = b.hello(f.who, known, like, folk.hour());
        if let Some(t) = folk.dweller(f.who).and_then(|d| d.part.as_ref()).and_then(|p| crate::doings::said(&b, f.who, p, folk.hour())).filter(|_| like > -0.45) {
            said = format!("{said} {t}");
        }
        *self = Talk { with: Some(n.id), who: f.who, said, show: self.show, mouse: self.mouse, player: self.player, ..Default::default() };
        f.tell("", 3.0);
        if known {
            folk.feel(self.who, 0.02);
        }
        self.names(folk);
    }
    pub fn end(&mut self, npcs: &mut NpcManager) {
        (self.job, self.busy, self.wish) = (None, None, None);
        if let Some(f) = self.with.take().and_then(|id| npcs.npcs.iter_mut().find(|n| n.id == id)).and_then(|n| n.folk.as_mut()) {
            f.talk = false;
            // (what they call out, at being shoved, stays: only the movement of the hands that goes with an answer ends)
            f.say.take_if(|s| s.0.is_empty());
        }
    }
    // did the key mean something here?
    // again: it is held down. That goes through the lines, but chooses nothing
    pub fn key(&mut self, k: winit::keyboard::KeyCode, again: bool) -> bool {
        use winit::keyboard::KeyCode::*;
        if self.doing.is_some() {
            self.stops |= !again && matches!(k, KeyE | Escape);
            return matches!(k, KeyE | Escape);
        }
        let n = self.lines().len();
        let digits = [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
        if self.busy.is_some() {
            return digits.contains(&k) || matches!(k, Digit0 | ArrowUp | ArrowDown | KeyE | Enter | NumpadEnter | Escape); // there is nothing to choose now
        }
        match k {
            Digit0 if n > 9 => if !again { (self.at, self.choice) = (n - 1, Some(n - 1)) },
            ArrowUp => self.at = (self.at + n - 1) % n,
            ArrowDown => self.at = (self.at + 1) % n,
            KeyE | Enter | NumpadEnter | Escape if again => {}
            KeyE | Enter | NumpadEnter => self.choice = Some(self.at),
            Escape => self.choice = Some(n - 1),
            _ => match digits.iter().position(|d| *d == k).filter(|i| *i < n) {
                Some(_) if again => {}
                Some(i) => (self.at, self.choice) = (i, Some(i)),
                None => return false,
            },
        }
        true
    }
    pub fn step(&mut self, by: i32) {
        if self.busy.is_some() || self.doing.is_some() {
            return;
        }
        let n = self.lines().len() as i32;
        self.at = (self.at as i32 + by).rem_euclid(n) as usize;
    }
    pub fn choose(&mut self) {
        self.choice = Some(self.at).filter(|_| self.busy.is_none() && self.doing.is_none());
    }
    pub fn back(&mut self) {
        if self.doing.is_some() {
            self.stops = true;
            return;
        }
        self.choice = Some(self.lines().len() - 1).filter(|_| self.busy.is_none());
    }
    // once a frame: the answer to what was asked, and whether they still stand before each other
    pub fn tick(&mut self, folk: &mut Folk, npcs: &mut NpcManager, player: &Scene, dt: f32) {
        self.show = (self.show + if self.open() { dt } else { -dt } * 6.0).clamp(0.0, 1.0);
        let Some(id) = self.with else { return };
        let there = npcs.npcs.iter().find(|n| n.id == id && n.scene.place.distance(player.place) < 3.6 && (n.scene.on_their_feet() || n.scene.settle.is_some())).map(|n| n.scene.place);
        let (Some(at), Some(b)) = (there, folk.book().cloned()) else {
            self.end(npcs);
            return;
        };
        if let Some(t) = self.busy {
            // in the dark in between it gets done, and the hours are gone
            self.busy = (t + dt < DARK).then_some(t + dt);
            self.choice = None; // (a click in the dark)
            if let Some(j) = self.job.filter(|_| t <= DARK * 0.5 && t + dt > DARK * 0.5) {
                crate::today::did(j.who, j.what, j.since);
                self.passed += j.hours;
                folk.feel(self.who, 0.35);
                if j.who != self.who {
                    folk.feel(j.who, 0.35);
                }
                self.said = if j.who == self.who { "I don't know what to say. Nobody else would have come. Thank you. I will not forget it." } else { "That was good of you. We will not forget it, none of us in this house." }.into();
                if let Some(f) = npcs.npcs.iter_mut().find(|n| n.id == id).and_then(|n| n.folk.as_mut()) {
                    f.tell("", 5.0);
                }
            }
            if self.busy.is_none() {
                self.job = None;
            }
            return;
        }
        // (whether they can is worked out in the books: that takes a moment)
        if let Some((what, yes)) = self.wish {
            self.choice = None;
            let Some(r) = crate::today::would(self.player, what, folk.hour()) else { return };
            self.wish = None;
            self.said = match r {
                Ok(()) => {
                    crate::today::does(self.player, what, folk.hour());
                    folk.feel(self.who, 0.1);
                    if matches!(what, What::Meets(_)) {
                        self.passed += EVENING;
                        self.warmth += 0.6;
                    }
                    yes.into()
                }
                Err(why) => no(why),
            };
            return;
        }
        let Some(c) = self.choice.take() else { return };
        let last = self.lines().len() - 1;
        if self.page == Page::Us {
            if let Some((_, what, yes)) = self.wants().get(c) {
                (self.wish, self.said) = (Some((*what, *yes)), "...".into());
            } else {
                (self.page, self.at) = (Page::First, 0);
            }
            return;
        }
        if self.page == Page::First && self.me().is_some() && c + 1 == last {
            (self.page, self.at) = (Page::Us, 0);
            return;
        }
        let ask = if self.page == Page::Offer {
            (self.page, self.at) = (Page::First, 0);
            if c == 0 && self.job.is_some() {
                self.busy = Some(0.0);
            } else {
                (self.job, self.said) = (None, "No. Of course not. It was good of you to ask.".into());
            }
            return;
        } else if self.page == Page::Places {
            (self.page, self.at) = (Page::First, WHERE_AT);
            if c == last { return }
            Ask::Where(c as u8)
        } else {
            match FIRST.get(c).and_then(|f| f.1) {
                Some(a) => a,
                None if c == last => {
                    self.end(npcs);
                    return;
                }
                None => {
                    (self.page, self.at) = (Page::Places, 0);
                    return;
                }
            }
        };
        let abs = crate::world::to_abs2(at);
        self.hear(folk, &b, ask, (abs.x as f32, abs.y as f32));
        let secs = 2.0 + self.said.len() as f32 * 0.05;
        if let Some(f) = npcs.npcs.iter_mut().find(|n| n.id == id).and_then(|n| n.folk.as_mut()) {
            f.tell("", secs);
        }
    }
    fn hear(&mut self, folk: &mut Folk, b: &worldsim::people::book::Book, ask: Ask, at: (f32, f32)) {
        let like = folk.like(self.who);
        self.said = if ask == Ask::Help {
            let (said, own) = b.help(self.who, at, like, &|t| crate::today::seen_to(t.who, t.what, t.since));
            if let Some(t) = own {
                // half a day at most: what takes longer is begun, and they get through the rest
                self.job = Some(Job { who: t.who, what: t.what, since: t.since, hours: (t.days * 8.0).clamp(0.5, 4.0), fetch: t.taught, speak: t.why == worldsim::people::lives::OWES });
                (self.page, self.at) = (Page::Offer, 0);
            }
            said
        } else {
            // (and what is told there of whoever was played before)
            let tale = crate::today::tale(b.house(b.home(self.who)).place, self.who).filter(|_| ask == Ask::Town && !b.refuses(ask, like));
            b.answer(self.who, ask, at, like) + &tale.map_or(String::new(), |t| format!(" They still tell of {t}."))
        };
        // names are known once somebody has said theirs, and whoever is asked about themselves warms to one (and neither, if they would not answer)
        let warm = b.mind(self.who)[1];
        if !b.refuses(ask, like) && !self.asked.contains(&ask) {
            self.asked.push(ask);
            self.warmth += 0.05;
            if ask == Ask::Who {
                folk.meet_by_name(self.who);
            }
            if folk.known.contains_key(&self.who) {
                folk.feel(self.who, 0.03 + 0.02 * warm.max(0.0) + if ask == Ask::Who { 0.05 } else { 0.0 });
            }
        }
        self.names(folk);
    }
    pub fn draw(&mut self, ui: &mut UiCtx, p: usize, vp: Rect) {
        let a = self.show * self.show * (3.0 - 2.0 * self.show);
        if a < 0.02 || self.name.is_empty() {
            return;
        }
        let by_pad = ui.state.players[p].input_mode == InputMode::Gamepad;
        let acc = PLAYER_COLORS[p];
        let list = self.lines();
        let w = (vp.w - 32.0).min(880.0);
        let left = (w * 0.54).floor();
        let (rows, row) = (list.len(), 22.0);
        let said = wrapped(ui, 14.0, &self.said, left - 40.0);
        let high = (rows as f32 * row + 30.0).max(said.len() as f32 * 20.0 + 82.0);
        let r = Rect::new(vp.x + (vp.w - w) * 0.5, vp.y + vp.h - high - 28.0 + (1.0 - a) * 18.0, w, high);
        let dark = self.busy.map_or(0.0, |t| (t.min(DARK - t) / 0.7).clamp(0.0, 1.0));
        ui.scope_viewport(p, vp, |ui| {
            ui.capture_area(r);
            ui.rect_grad(r, 10.0, rgba(18, 20, 19, 0.92 * a), rgba(12, 13, 13, 0.94 * a), 1.0, soft(RULE, 0.9 * a), 18.0);
            ui.text(r.x + 20.0, r.y + 16.0, 16.0, true, &self.name, soft(INK, a));
            if !self.under.is_empty() {
                let x = r.x + 30.0 + ui.measure(16.0, true, &self.name).0;
                ui.text(x, r.y + 20.0, 12.0, false, &self.under, soft(INK_DIM, a));
            }
            ui.rect(Rect::new(r.x + 20.0, r.y + 42.0, 26.0, 2.0), 1.0, soft(acc, a));
            for (k, l) in said.iter().enumerate() {
                ui.text(r.x + 20.0, r.y + 54.0 + k as f32 * 20.0, 14.0, false, l, soft(INK, 0.95 * a));
            }
            ui.rect(Rect::new(r.x + left, r.y + 14.0, 1.0, r.h - 28.0), 0.0, soft(RULE, 0.8 * a));
            let x = r.x + left + 14.0;
            let (mx, my) = ui.input.mouse;
            let moved = (mx - self.mouse.0).abs() + (my - self.mouse.1).abs() > 0.5;
            self.mouse = (mx, my);
            for (k, l) in list.iter().enumerate() {
                let q = Rect::new(x, r.y + 15.0 + k as f32 * row, r.x + r.w - x - 12.0, row);
                if q.contains(mx, my) && !by_pad {
                    if moved {
                        self.at = k;
                    }
                    if ui.input.mouse_pressed && self.open() {
                        self.choice = Some(k);
                    }
                }
                let on = k == self.at;
                if on {
                    ui.rect(q, 5.0, soft(acc, 0.20 * a));
                }
                let old = self.page == Page::First && FIRST.get(k).and_then(|f| f.1).is_some_and(|a| self.asked.contains(&a));
                let n = if k > 8 { "0".to_string() } else { (k + 1).to_string() };
                if !by_pad && (k < 9 || k + 1 == rows) {
                    ui.text(q.x + 8.0, q.y + 3.5, 11.5, true, &n, soft(if on { acc } else { INK_DIM }, a));
                }
                ui.text(q.x + if by_pad { 10.0 } else { 26.0 }, q.y + 3.0, 13.0, false, l, soft(if on { INK } else if old { INK_DIM } else { INK_MUTED }, a));
            }
            if dark > 0.0 {
                ui.rect(vp, 0.0, [0.0, 0.0, 0.0, dark]);
                let t = if self.job.is_some_and(|j| j.speak) { "You go and talk to the landlord." } else if self.job.is_some_and(|j| j.fetch) { "You go and find somebody who can." } else { "You see to it." };
                let w = ui.measure(16.0, false, t).0;
                ui.text(vp.x + (vp.w - w) * 0.5, vp.y + vp.h * 0.48, 16.0, false, t, soft(INK, dark));
            }
        });
    }
}
// lines no wider than that
pub fn wrapped(ui: &mut UiCtx, px: f32, t: &str, wide: f32) -> Vec<String> {
    let mut o = vec![String::new()];
    for w in t.split_whitespace() {
        let l = o.last_mut().unwrap();
        let next = if l.is_empty() { w.to_string() } else { format!("{l} {w}") };
        if !l.is_empty() && ui.measure(px, false, &next).0 > wide {
            o.push(w.to_string());
        } else {
            *l = next;
        }
    }
    o
}
// what somebody calls out, over their head
pub fn call(ui: &mut UiCtx, (x, y): (f32, f32), t: &str, a: f32) {
    let l = wrapped(ui, 13.0, t, 230.0);
    let w = l.iter().map(|l| ui.measure(13.0, false, l).0).fold(0.0, f32::max) + 20.0;
    let h = l.len() as f32 * 17.0 + 10.0;
    let r = Rect::new(x - w * 0.5, y - h - 10.0, w, h);
    ui.rect_grad(r, 7.0, rgba(16, 17, 16, 0.78 * a), rgba(16, 17, 16, 0.78 * a), 1.0, soft(RULE, 0.8 * a), 6.0);
    for (k, l) in l.iter().enumerate() {
        let lw = ui.measure(13.0, false, l).0;
        ui.text(x - lw * 0.5, r.y + 5.0 + k as f32 * 17.0, 13.0, false, l, soft(INK, a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;
    // everything that can be asked, asked of some people; OUT=<folder> draws the panel there, without the graphics card
    #[test]
    fn talk_panel() {
        needs!(Assets);
        let out = std::env::var("OUT").ok();
        towns::load(&|_| {});
        let Some(b) = towns::people() else { return };
        let mut folk = Folk::with(b.clone());
        let gpu = if out.is_some() {
            let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
            desc.backends = wgpu::Backends::DX12;
            let instance = wgpu::Instance::new(desc);
            let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { force_fallback_adapter: true, ..Default::default() })).expect("the one of Windows");
            assert_eq!(adapter.get_info().device_type, wgpu::DeviceType::Cpu, "this would be a real card");
            let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_features: wgpu::Features::TEXTURE_COMPRESSION_BC, ..Default::default() })).unwrap();
            Gpu { instance, adapter, device, queue, name: "the processor".into() }
        } else {
            dry_run::ON.store(true, std::sync::atomic::Ordering::Relaxed);
            init_gpu()
        };
        let (w, h) = (1600u32, 900u32);
        let all = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let tex = |usage| gpu.device.create_texture(&wgpu::TextureDescriptor { label: None, size: all, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage, view_formats: &[] });
        let behind = tex(wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        let t = tex(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        let v = t.create_view(&Default::default());
        let mut ug = ui_gpu::UiRenderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm, &behind.create_view(&Default::default()), (w, h));
        let mut st = ui_kit::UiState::new();
        let pads = gamepad::Gamepads::new();
        let mut most = 0;
        let mut frame = |k: &mut Talk, name: &str| -> f32 {
            let ui_in = ui_kit::UiInput { dt: 1.0 / 60.0, now: 1.0, mouse: (-9.0, -9.0), ..Default::default() };
            let mut ctx = UiCtx::begin(&mut st, &mut ug, &pads, ui_in, w as f32, h as f32);
            let list = k.lines();
            let left = (880.0f32 * 0.54).floor();
            let high = (list.len() as f32 * 22.0 + 30.0).max(wrapped(&mut ctx, 14.0, &k.said, left - 40.0).len() as f32 * 20.0 + 82.0);
            k.draw(&mut ctx, 0, Rect::new(0.0, 0.0, w as f32, h as f32));
            call(&mut ctx, (400.0, 300.0), "What are you doing in here at this hour?", 1.0);
            let (quads, blur) = ctx.finish();
            assert!(quads.len() > 20);
            if let (Some(out), false) = (&out, name.is_empty()) {
                let bpr = (w * 4).next_multiple_of(256);
                let rb = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (bpr * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
                let mut e = gpu.device.create_command_encoder(&Default::default());
                let land = wgpu::Color { r: 0.25, g: 0.33, b: 0.24, a: 1.0 };
                e.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &v, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(land), store: wgpu::StoreOp::Store } })],
                    ..Default::default()
                });
                ug.render(&gpu, &mut e, &v, w, h, [1.0, 1.0, 1.0 / w as f32, 1.0 / h as f32], &quads, blur);
                e.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &rb, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: None } }, all);
                gpu.queue.submit(Some(e.finish()));
                rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
                gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                let px = rb.slice(..).get_mapped_range().unwrap().to_vec();
                studio::write_png(&format!("{out}/{name}.png"), &px, w, h);
            }
            high
        };
        let town = (0..b.places.len() as u32).max_by_key(|p| b.places[*p as usize].pop).unwrap();
        let folks: Vec<u32> = b.houses(town).iter().flat_map(|h| b.lives(*h).iter().copied()).filter(|p| b.alive(*p) && b.age(*p, b.today) >= 18).step_by(97).take(12).collect();
        let at = b.places[town as usize].at;
        for (n, who) in folks.iter().enumerate() {
            let mut k = Talk { with: Some(1), who: *who, said: b.hello(*who, false, 0.0, 9.0), show: 1.0, ..Default::default() };
            k.names(&folk);
            assert!(k.name.contains("don't know"));
            let first = frame(&mut k, if n == 0 { "talk_hello" } else { "" });
            let asks: Vec<Ask> = FIRST.iter().filter_map(|f| f.1).chain((0..WHERE.len()).map(|w| Ask::Where(w as u8))).collect();
            for (j, a) in asks.into_iter().enumerate() {
                k.hear(&mut folk, &b, a, at);
                assert!(!k.said.is_empty(), "{a:?} of {}", k.name);
                let high = frame(&mut k, if n == 0 && j == 2 { "talk_family" } else if n == 1 && j == 5 { "talk_town" } else { "" });
                most = most.max(high as i32);
                assert!(high < 420.0, "{a:?}: too long: {}", k.said);
            }
            k.page = Page::Places;
            frame(&mut k, if n == 0 { "talk_where" } else { "" });
            assert!(first > 200.0 && k.name == b.name(*who), "the name is known now");
        }
        println!("RESULT {} people asked everything, the panel is at most {most} high", folks.len());
    }
    // whoever was treated badly gives away neither their name nor anything else, and does not warm to one for being asked
    #[test]
    fn talk_refused() {
        if !std::path::Path::new("assets").is_dir() {
            return println!("SKIPPED: no assets/");
        }
        towns::load(&|_| {});
        let Some(b) = towns::people() else { return };
        let mut folk = Folk::with(b.clone());
        let who = (0..b.homes as u32).flat_map(|h| b.lives(h).to_vec()).find(|p| b.alive(*p)).unwrap();
        folk.feel(who, -0.5);
        let mut k = Talk { with: Some(1), who, ..Default::default() };
        k.names(&folk);
        k.hear(&mut folk, &b, Ask::Who, (0.0, 0.0));
        assert!(!folk.known.contains_key(&who), "their name is known after: {}", k.said);
        assert!(folk.like(who) == -0.5 && k.name.contains("don't know"));
        // on good terms again, they answer and are known
        folk.feel(who, 0.5);
        k.hear(&mut folk, &b, Ask::Who, (0.0, 0.0));
        assert!(folk.known.contains_key(&who) && folk.like(who) > 0.0 && k.name == b.name(who), "{}", k.said);
    }
}
