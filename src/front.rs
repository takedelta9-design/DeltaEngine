// What comes before the world: DELTAWORX, DELTAENGINE with its version, then the start screen. The world loads behind them.
// docs/START_FLOW_PLAN.md says what is still to come here.
use super::saves::{self, Save};
use super::ui_kit::{rgba, Rect, UiCtx};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const FILE: &str = "settings.txt";
const MARK: &str = "out/starting";
const SHIPPED: &str = "42"; // the world that comes with the game

// what is chosen on the start screen and holds from the next start on; everything else lives in params.txt
#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub size: usize, // of the picture, see SIZES
    pub share: f32,  // of it that is really drawn, the rest is worked out (fsr.rs, taa.wgsl)
    pub fsr: bool,
    pub rays: bool,
    pub half: bool, // the pictures on things at half their width (tex.rs)
    pub full: bool,
    pub splash: bool,
    pub sound: u32,  // how loud, 0 to 10
    pub above: bool, // seen from above, else over the shoulder
    pub below: bool, // the second player's half is below, else beside
    pub world: String, // the one that is played, see world_dir
    pub save: String,  // and the game in it (saves.rs); empty: a new one
    pub fov: Option<f32>, // field of view, if it was chosen in the pause menu; else params.txt says
}
pub const SIZES: [(u32, u32); 5] = [(0, 0), (1280, 720), (1600, 900), (1920, 1080), (2560, 1440)]; // 0: as large as the window
const SHARES: [(f32, &str); 5] = [(0.5, "Performance, 50 %"), (0.59, "Balanced, 59 %"), (0.67, "Quality, 67 %"), (0.77, "High, 77 %"), (1.0, "Full, 100 %")];
impl Default for Settings {
    fn default() -> Self {
        Settings { size: 0, share: 0.59, fsr: true, rays: true, half: false, full: false, splash: true, sound: 7, above: true, below: false, world: SHIPPED.into(), save: String::new(), fov: None }
    }
}
impl Settings {
    pub fn read() -> Settings {
        Settings::of(&std::fs::read_to_string(FILE).unwrap_or_default())
    }
    fn of(text: &str) -> Settings {
        let mut s = Settings::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())) {
            match k {
                "size" => s.size = SIZES.iter().position(|z| format!("{}x{}", z.0, z.1) == v).unwrap_or(s.size),
                "share" => s.share = v.parse().unwrap_or(s.share).clamp(0.4, 1.0),
                "fsr" => s.fsr = v == "on",
                "rays" => s.rays = v == "on",
                "textures" => s.half = v == "half",
                "full" => s.full = v == "on",
                "splash" => s.splash = v == "on",
                "sound" => s.sound = v.parse().unwrap_or(s.sound).min(10),
                "above" => s.above = v == "on",
                "below" => s.below = v == "on",
                "world" if !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) => s.world = v.into(),
                "save" if v.bytes().all(|b| b.is_ascii_digit()) => s.save = v.into(),
                "fov" => s.fov = v.parse().ok().filter(|f: &f32| f.is_finite()),
                _ => {}
            }
        }
        s
    }
    fn text(&self) -> String {
        let on = |b: bool| if b { "on" } else { "off" };
        let z = SIZES[self.size];
        let fov = self.fov.map_or(String::new(), |f| format!("fov = {f:.0}\n"));
        format!("# written by DELTAENGINE {VERSION}\nsize = {}x{}\nshare = {:.2}\nfsr = {}\nrays = {}\ntextures = {}\nfull = {}\nsplash = {}\nsound = {}\nabove = {}\nbelow = {}\nworld = {}\nsave = {}\n{fov}", z.0, z.1, self.share, on(self.fsr), on(self.rays), if self.half { "half" } else { "full" }, on(self.full), on(self.splash), self.sound, on(self.above), on(self.below), self.world, self.save)
    }
    // written beside the old file first, so that a crash in between costs neither
    pub fn write(&self) -> std::io::Result<()> {
        std::fs::write("settings.new", self.text())?;
        std::fs::rename("settings.new", FILE)
    }
}
// ---- The worlds: each has a folder with the number it was made from as its name. Made ones lie in worlds/; world.json is written last, so a
// folder without it is a world that was stopped on the way
pub fn new_dir(seed: u32) -> String {
    format!("worlds/{seed}")
}
fn whole(dir: &str) -> bool {
    std::path::Path::new(dir).join("world.json").exists()
}
pub fn world_dir(name: &str) -> String {
    let own = format!("worlds/{name}");
    if whole(&own) { own } else { format!("assets/world/{name}") }
}
// the one that was played last
pub fn last_world(set: &Settings) -> String {
    let game = saves::all().into_iter().find(|s| s.id == set.save).map(|s| s.world);
    game.into_iter().chain([set.world.clone()]).find(|w| there(w)).or_else(|| worlds().pop()).unwrap_or(SHIPPED.into())
}
fn there(name: &str) -> bool {
    whole(&world_dir(name))
}
// somebody can be played there
fn lived_in(name: &str) -> bool {
    worldsim::people::living::Living::goes(world_dir(name).as_ref())
}
pub fn worlds() -> Vec<String> {
    let mut l: Vec<u64> = ["worlds", "assets/world"].iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().filter_map(|e| e.ok()?.file_name().to_string_lossy().parse().ok()).collect();
    l.sort();
    l.dedup();
    l.iter().map(|n| n.to_string()).filter(|n| there(n)).collect()
}
// what the card's driver is at, if it takes long
pub fn compiling() -> String {
    super::pipes::slow().map_or(String::new(), |(what, s)| format!("Getting the {} ready for your graphics card: {s:.0} s. This happens once after an update.", if what.contains("terrain") { "ground" } else { "picture" }))
}
// A start leaves a mark that goes away once the world is entered or the window closed. Still there: the last one ended in between
pub fn last_start_broke() -> bool {
    std::path::Path::new(MARK).exists()
}
pub fn starting() {
    let _ = std::fs::create_dir_all("out");
    let _ = std::fs::write(MARK, VERSION);
}
pub fn arrived() {
    let _ = std::fs::remove_file(MARK);
}
// the program once more, straight to the start screen
pub fn again(safe: bool, rays: bool, play: bool) -> std::io::Result<()> {
    let mut c = std::process::Command::new(std::env::current_exe()?);
    c.arg("fly").env("SPLASH", "0").env("RAYS", if rays && !safe { "1" } else { "0" }).env_remove("FSR").env_remove("PLAY");
    if safe {
        c.env("FSR", "0");
    }
    if play {
        c.env("PLAY", "1");
    }
    c.spawn().map(|_| ())
}

#[derive(Clone, Copy, Default)]
pub struct Keys {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub ok: bool,
    pub back: bool,
    pub any: bool,
    pub digit: Option<u8>,
    pub erase: bool,
    pub wheel: i32, // notches of the mouse wheel, down counts up
}
#[derive(Clone, Copy)]
pub struct Loading<'a> {
    pub failed: bool,
    pub gpu: &'a str,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Go {
    Stay,
    Play,                           // load the world that is set, and into it
    Make(u32),                      // make a new one from this number
    Restart { safe: bool, rays: bool, play: bool },
    Full(bool),
    Quit,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Works,
    Engine,
    Start,
    Settings,
    Load,   // a game of before: which
    New,    // a new world: which
    Making, // it is being made: making.rs shows it
    Gone,
}
pub struct Front {
    page: Page,
    age: f32, // of the page
    at: usize,
    broke: bool,
    failed: bool, // this program cannot load the world any more
    mouse: (f32, f32),
    pub set: Settings,
    saved: Settings, // as this program was started with
    seed: String,
    worlds: Vec<String>,
    saves: Vec<Save>, // the newest first
    top: usize,       // of them, the first one shown on the page for them
    pub load: Option<Save>, // the game that goes on; none: a new one
    note: String,
    typed: bool, // the seed was typed: more digits go behind it. A suggested one gives way to the first digit
    #[cfg(test)]
    pub keep: bool, // nothing is written
}
pub const PAPER: [f32; 4] = [0.93, 0.91, 0.87, 1.0];
pub const GREY: [f32; 4] = [0.60, 0.58, 0.54, 1.0];
const BRASS: [f32; 4] = super::ui_proto::BRASS;
// the lines of the settings, here and in the pause menu (pause.rs), and what is said about them
pub const OPTIONS: [&str; 8] = ["Picture", "Sharpness", "Upscaling", "Ray tracing", "Textures", "Full screen", "Sound", "Splash screens"];
pub const SPLASH: usize = 7; // from here on they are only for the start screen
pub const ABOUT: [&str; 8] = [
    "How large the picture is. As the window is the sharpest: nothing is stretched.",
    "How much of it is really drawn, the rest is worked out. Lower is faster, higher is sharper.",
    "What works out the rest: AMD's FSR 4 or the engine's own way. F10 in the world shows the difference.",
    "Reflections, sky light and shadows by rays. Off is faster.",
    "How fine the ground, stones, furniture and far trees are. Half takes 1.3 GB less on the graphics card.",
    "The whole screen instead of a window.",
    "How loud wind, water, steps and animals are.",
    "DELTAWORX and DELTAENGINE at the start.",
];
const SHOWN: usize = 8; // games on the page for them
const LONG: f32 = 2.6; // seconds a splash stays

// The list of games shows SHOWN of its n at a time, with "Back" below them. From which one it starts and where the mark is, after up, down
// or the wheel. The mark keeps to its line while the wheel turns the list past it
fn scrolled(mut top: usize, mut at: usize, k: Keys, n: usize) -> (usize, usize) {
    let (shown, most) = (n.min(SHOWN), n.saturating_sub(SHOWN));
    top = (top as i32 + k.wheel).clamp(0, most as i32) as usize;
    if k.down {
        if at + 1 == shown && top < most {
            top += 1;
        } else {
            at = (at + 1) % (shown + 1);
            if at == 0 {
                top = 0;
            }
        }
    }
    if k.up {
        if at == 0 && top > 0 {
            top -= 1;
        } else {
            at = (at + shown) % (shown + 1);
            if at == shown {
                top = most;
            }
        }
    }
    (top, at)
}
fn faded(c: [f32; 4], k: f32) -> [f32; 4] {
    [c[0], c[1], c[2], c[3] * k.clamp(0.0, 1.0)]
}
fn soft(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
// capitals with room between them; x is the middle
fn wide(ui: &mut UiCtx, x: f32, y: f32, px: f32, gap: f32, text: &str, col: [f32; 4]) -> f32 {
    let w: Vec<f32> = text.chars().map(|c| ui.measure(px, true, c.encode_utf8(&mut [0; 4])).0 + gap).collect();
    let all = w.iter().sum::<f32>() - gap;
    let mut at = x - all * 0.5;
    for (c, w) in text.chars().zip(&w) {
        ui.text(at, y, px, true, c.encode_utf8(&mut [0; 4]), col);
        at += w;
    }
    all
}
impl Front {
    pub fn new(set: Settings) -> Front {
        let env = |k: &str| std::env::var(k).ok();
        let broke = last_start_broke();
        let page = if env("PLAY").is_some() { Page::Gone } else if !set.splash || env("SPLASH").is_some_and(|v| v == "0") { Page::Start } else { Page::Works };
        let mut set = set;
        let worlds = worlds();
        if !worlds.contains(&set.world) {
            // (that one is gone: another that is there)
            set.world = worlds.last().cloned().unwrap_or(SHIPPED.into());
        }
        // (one of an older version has nobody to play: rather one that has)
        if !lived_in(&set.world) {
            set.world = worlds.iter().rev().find(|w| lived_in(w)).cloned().unwrap_or(set.world);
        }
        let saves = saves::all();
        let load = saves.iter().find(|s| s.id == set.save && there(&s.world)).cloned();
        Front { page, seed: dice(), worlds, saves, load, age: 0.0, at: 0, broke: broke && page != Page::Gone, failed: false, top: 0, mouse: (-1.0, -1.0), saved: set.clone(), set, note: String::new(), typed: false, #[cfg(test)] keep: false }
    }
    // what went wrong last, to be said below the lines; the pause menu shows it too
    pub fn note(&self) -> &str {
        &self.note
    }
    pub fn making(&self) -> bool {
        self.page == Page::Making
    }
    // it was stopped, or went wrong
    pub fn unmade(&mut self, why: String) {
        self.turn(Page::New);
        self.note = why;
    }
    // the new world is there: in with us
    pub fn made(&mut self, name: &str) {
        self.set.world = name.into();
        self.worlds = worlds();
        self.play(None);
    }
    // the world that is loaded
    pub fn world(&self) -> &str {
        self.load.as_ref().map_or(&self.set.world, |s| &s.world)
    }
    // on with this game, or a new one. Written down first: if it breaks off, the next start knows what was wanted
    fn play(&mut self, game: Option<Save>) -> Go {
        self.set.save = game.as_ref().map_or(String::new(), |s| s.id.clone());
        #[cfg(test)]
        let write = !self.keep;
        #[cfg(not(test))]
        let write = true;
        if write {
            let _ = self.set.write();
        }
        self.load = game;
        // this program cannot load a world any more: another one does, and finds the game in settings.txt
        if self.failed {
            return Go::Restart { safe: false, rays: self.set.rays, play: true };
        }
        self.turn(Page::Gone);
        Go::Play
    }
    // loading went wrong: back to the start screen
    pub fn fail(&mut self) {
        (self.broke, self.failed) = (true, true);
        self.turn(Page::Start);
    }
    pub fn gone(&self) -> bool {
        self.page == Page::Gone
    }
    fn turn(&mut self, to: Page) {
        (self.page, self.age, self.at, self.top) = (to, 0.0, 0, 0);
        self.note.clear();
    }
    // the nearest of SHARES
    fn share(&self) -> usize {
        let far = |i: &usize| (SHARES[*i].0 - self.set.share).abs();
        (0..SHARES.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0)
    }
    // what line i of OPTIONS is set to
    pub fn option(&self, i: usize) -> String {
        let yes = |b: bool| if b { "On".to_string() } else { "Off".to_string() };
        let z = SIZES[self.set.size];
        match i {
            0 if z.0 == 0 => "As the window".into(),
            0 => format!("{} x {}", z.0, z.1),
            1 => SHARES[self.share()].1.into(),
            2 => if !self.set.fsr { "Built in" } else if super::fsr::there() { "FSR 4" } else { "FSR 4 (files missing)" }.into(),
            3 if self.set.rays && !super::rays::CAN.load(std::sync::atomic::Ordering::Relaxed) => "On (not on this card)".into(),
            3 => yes(self.set.rays),
            4 => if self.set.half { "Half" } else { "Full" }.into(),
            5 => yes(self.set.full),
            6 if self.set.sound == 0 => "Off".into(),
            6 => format!("{} %", self.set.sound * 10),
            7 => yes(self.set.splash),
            _ => String::new(),
        }
    }
    // line i a step on, written down at once. Some: the window shall fill the screen, or not any more. hit: the line was
    // clicked or chosen, not gone left or right on: only then the volume goes round from one end to the other
    pub fn change(&mut self, i: usize, step: i32, hit: bool) -> Option<bool> {
        let was = self.set.clone();
        match i {
            0 => self.set.size = (self.set.size as i32 + step).rem_euclid(SIZES.len() as i32) as usize,
            1 => self.set.share = SHARES[(self.share() as i32 + step).rem_euclid(SHARES.len() as i32) as usize].0,
            2 => self.set.fsr = !self.set.fsr,
            3 => self.set.rays = !self.set.rays,
            4 => self.set.half = !self.set.half,
            5 => self.set.full = !self.set.full,
            6 => {
                let v = self.set.sound as i32 + step;
                self.set.sound = if hit { v.rem_euclid(11) } else { v.clamp(0, 10) } as u32;
            }
            7 => self.set.splash = !self.set.splash,
            _ => {}
        }
        if self.set == was {
            return None;
        }
        #[cfg(test)]
        if self.keep {
            return None;
        }
        self.note = match self.set.write() {
            Ok(_) => String::new(),
            Err(e) => format!("settings.txt could not be written: {e}"),
        };
        (self.set.full != was.full).then_some(self.set.full)
    }
    // the field of view holds from now on; the picture has it at once
    pub fn keep_fov(&mut self, fov: f32) {
        self.set.fov = Some(fov);
        #[cfg(test)]
        if self.keep {
            return;
        }
        if let Err(e) = self.set.write() {
            eprintln!("settings.txt could not be written: {e}");
        }
    }
    // what is set only shows after another start
    pub fn other_picture(&self) -> bool {
        (self.set.size, self.set.share, self.set.fsr, self.set.rays, self.set.half) != (self.saved.size, self.saved.share, self.saved.fsr, self.saved.rays, self.saved.half)
    }
    fn lines(&self) -> Vec<String> {
        let l: Vec<&str> = match self.page {
            // (it may be that very game that does not load: another one has to be in reach)
            Page::Start if self.broke && self.saves.is_empty() => vec!["Start as usual", "Start safely", "Settings", "Quit"],
            Page::Start if self.broke => vec!["Start as usual", "Start safely", "Load game", "Settings", "Quit"],
            Page::Start if self.saves.is_empty() => vec!["New game", "New world", "Settings", "Quit"],
            Page::Start => vec!["Continue", "New game", "Load game", "New world", "Settings", "Quit"],
            Page::Load => return self.saves.iter().skip(self.top).take(SHOWN).map(|s| format!("World {}", s.world)).chain(["Back".to_string()]).collect(),
            Page::New => vec!["Seed", "Roll the dice", if there(&self.seed) { "Open this world" } else { "Make this world" }, "Back"],
            Page::Settings => OPTIONS.into_iter().chain(["Back"]).collect(),
            _ => vec![],
        };
        l.into_iter().map(String::from).collect()
    }
    pub fn draw(&mut self, ui: &mut UiCtx, k: Keys, load: Loading) -> Go {
        let s = ui.screen;
        let dt = ui.input.dt;
        self.age += dt;
        ui.rect_grad(s, 0.0, rgba(9, 11, 10, 1.0), rgba(17, 20, 18, 1.0), 0.0, [0.0; 4], 0.0);
        let size = (s.h / 900.0).clamp(0.7, 1.8);
        let clicked = ui.input.mouse_pressed;
        match self.page {
            Page::Works | Page::Engine => {
                let k1 = soft(0.1, 0.8, self.age) * (1.0 - soft(LONG - 0.5, LONG, self.age));
                let (mx, my) = (s.w * 0.5, s.h * 0.47);
                let open = 1.0 + 0.10 * soft(0.0, LONG, self.age); // the letters drift apart a little
                if self.page == Page::Works {
                    let w = wide(ui, mx, my - 30.0 * size, 52.0 * size, 13.0 * size * open, "DELTAWORX", faded(PAPER, k1));
                    let line = w * soft(0.3, 1.5, self.age);
                    ui.rect(Rect::new(mx - line * 0.5, my + 46.0 * size, line, 1.5), 0.0, faded(BRASS, k1 * 0.8));
                } else {
                    wide(ui, mx, my - 30.0 * size, 40.0 * size, 9.0 * size * open, "DELTAENGINE", faded(PAPER, k1));
                    wide(ui, mx, my + 34.0 * size, 15.0 * size, 3.0 * size, &format!("VERSION {VERSION}"), faded(BRASS, k1));
                }
                if self.age > LONG || ((k.any || clicked) && self.age > 0.15) {
                    let to = if self.page == Page::Works { Page::Engine } else { Page::Start };
                    self.turn(to);
                }
                return Go::Stay;
            }
            Page::Making | Page::Gone => return Go::Stay,
            _ => {}
        }
        let show = soft(0.0, 0.45, self.age);
        let x = (s.w * 0.09).clamp(40.0, 180.0);
        ui.text(x, s.h * 0.20, 44.0 * size, true, "DELTAENGINE", faded(PAPER, show));
        ui.rect(Rect::new(x + 2.0, s.h * 0.20 + 60.0 * size, 44.0 * size, 2.0), 0.0, faded(BRASS, show * 0.8));
        let mut y = s.h * 0.40;
        if self.broke && self.page == Page::Start {
            ui.text(x, y - 46.0 * size, 14.0 * size, false, "The last start did not get into the world. Starting safely leaves out ray tracing and FSR.", faded(BRASS, show));
        }
        // keys, mouse and gamepad move the same mark
        let lines = self.lines();
        let (row, px, w) = (46.0 * size, 21.0 * size, 470.0 * size);
        let moved = ui.input.mouse != self.mouse;
        self.mouse = ui.input.mouse;
        let over = (0..lines.len()).find(|i| Rect::new(x - 14.0, y + *i as f32 * row - 8.0 * size, w, row).contains(ui.input.mouse.0, ui.input.mouse.1));
        if let (true, Some(i)) = (moved || clicked, over) {
            self.at = i;
        }
        if self.page == Page::Load {
            (self.top, self.at) = scrolled(self.top, self.at, k, self.saves.len());
        } else {
            if k.down {
                self.at = (self.at + 1) % lines.len();
            }
            if k.up {
                self.at = (self.at + lines.len() - 1) % lines.len();
            }
        }
        self.at = self.at.min(lines.len() - 1);
        let lines = self.lines(); // the list may have moved
        let hit = k.ok || clicked && over == Some(self.at);
        let step = k.right as i32 - k.left as i32 + hit as i32;
        for (i, name) in lines.iter().enumerate() {
            let on = i == self.at;
            if on {
                ui.rect(Rect::new(x - 14.0, y - 8.0 * size, w, row - 4.0), 2.0, faded([1.0, 0.98, 0.94, 0.06], show));
                ui.rect(Rect::new(x - 14.0, y - 8.0 * size, 2.0, row - 4.0), 0.0, faded(BRASS, show));
            }
            ui.text(x + 4.0, y, px, on, name, faded(if on { PAPER } else { GREY }, show));
            if self.page == Page::Settings {
                let v = self.option(i);
                let (vw, _) = ui.measure(px, on, &v);
                ui.text(x + w - 34.0 * size - vw, y, px, on, &v, faded(if on { BRASS } else { GREY }, show));
            }
            let side = match (self.page, name.as_str()) {
                (Page::Start, "Continue") => self.saves.first().map_or(String::new(), |s| format!("World {}, {}", s.world, s.long())),
                (Page::Load, _) if i < self.saves.len().min(SHOWN) => format!("{}, {}", self.saves[self.top + i].long(), self.saves[self.top + i].ago()),
                (Page::Start, "New game") if self.worlds.len() > 1 => format!("<  World {}{}  >", self.set.world, if !lived_in(&self.set.world) { ", of an older version" } else { "" }),
                (Page::Start, "New game") => format!("World {}", self.set.world),
                (Page::New, "Seed") => format!("{}{}", self.seed, if on && self.age.fract() < 0.5 { "_" } else { " " }),
                _ => String::new(),
            };
            if !side.is_empty() {
                let (vw, _) = ui.measure(px, on, &side);
                ui.text(x + w - 34.0 * size - vw, y, px, on, &side, faded(if on { BRASS } else { GREY }, show));
            }
            y += row;
        }
        let mut go = Go::Stay;
        if self.page == Page::Settings {
            if let Some(on) = if step != 0 { self.change(self.at, step, hit) } else { None } {
                go = Go::Full(on);
            }
            let again = self.other_picture();
            let says = ABOUT.get(self.at).copied().unwrap_or("");
            let note = if !self.note.is_empty() { self.note.clone() } else if again && self.at > 4 { "The picture changes with a restart: choose Back.".into() } else { says.to_string() };
            ui.text(x + 4.0, y + 14.0 * size, 13.5 * size, false, &note, faded(GREY, show));
            if k.back || hit && lines[self.at] == "Back" {
                if again {
                    return Go::Restart { safe: false, rays: self.set.rays, play: false };
                }
                self.turn(Page::Start);
            }
        } else if self.page == Page::New {
            if let Some(d) = k.digit {
                if !self.typed {
                    self.seed.clear();
                }
                if self.seed.len() < 9 {
                    self.seed.push((b'0' + d) as char);
                }
                (self.typed, self.at) = (true, 0);
            }
            if k.erase {
                self.seed.pop();
                (self.typed, self.at) = (true, 0);
            }
            while self.seed.len() > 1 && self.seed.starts_with('0') {
                self.seed.remove(0);
            }
            let says = [
                "Type a number, or go left and right. The same number always makes the same world.",
                "Another number.",
                if there(&self.seed) { "This world is made already." } else { "Half a billion years of plates, rivers, ice and forests, worked out while you watch, then 300 years of people and animals. It takes about a quarter of an hour." },
                "",
            ];
            let note = if self.note.is_empty() { says[self.at] } else { &self.note };
            ui.text(x + 4.0, y + 14.0 * size, 13.5 * size, false, note, faded(GREY, show));
            if step != 0 || k.digit.is_some() || k.erase {
                self.note.clear();
            }
            let n: u32 = self.seed.parse().unwrap_or(0);
            // (back wins over a line chosen in the same picture, as on the other pages: else a world is made behind the start screen)
            match self.at {
                _ if k.back => self.turn(Page::Start),
                0 if k.right != k.left => (self.seed, self.typed) = ((n as i64 + k.right as i64 - k.left as i64).clamp(0, 999_999_999).to_string(), false),
                1 if hit => (self.seed, self.typed) = (dice(), false),
                2 if hit && there(&self.seed) => {
                    self.set.world = n.to_string();
                    go = self.play(None);
                }
                2 if hit && !self.seed.is_empty() => {
                    self.turn(Page::Making);
                    go = Go::Make(n);
                }
                3 if hit => self.turn(Page::Start),
                _ => {}
            }
        } else if self.page == Page::Start && lines[self.at] == "New game" && k.left != k.right && self.worlds.len() > 1 {
            let i = self.worlds.iter().position(|w| *w == self.set.world).unwrap_or(0) as i32 + k.right as i32 - k.left as i32;
            self.set.world = self.worlds[i.rem_euclid(self.worlds.len() as i32) as usize].clone();
            let _ = self.set.write();
        } else if self.page == Page::Load {
            let game = self.saves.get(self.top + self.at).filter(|_| self.at < SHOWN).cloned();
            let lost = game.as_ref().is_some_and(|s| !there(&s.world));
            if let Some(s) = &game {
                let note = if lost { "The world of this game is gone: the folder with its number is missing in worlds.".to_string() } else { format!("Day {:.0} of the year, saved by version {}.", s.day, s.version) };
                ui.text(x + 4.0, y + 14.0 * size, 13.5 * size, false, &note, faded(GREY, show));
            }
            if self.saves.len() > SHOWN {
                let many = format!("Games {} to {} of {}, the newest first. Up, down or the wheel for the others.", self.top + 1, self.top + SHOWN, self.saves.len());
                ui.text(x + 4.0, y + 34.0 * size, 13.5 * size, false, &many, faded(GREY, show));
            }
            if k.back || hit && game.is_none() {
                self.turn(Page::Start);
            } else if hit && !lost {
                go = self.play(game);
            }
        } else if hit {
            match lines[self.at].as_str() {
                "Continue" => {
                    let game = self.saves.first().cloned();
                    if game.as_ref().is_some_and(|s| there(&s.world)) {
                        go = self.play(game);
                    } else {
                        self.turn(Page::Load);
                    }
                }
                "New game" => go = self.play(None),
                "Load game" => self.turn(Page::Load),
                "Start as usual" if self.failed => go = Go::Restart { safe: false, rays: self.set.rays, play: true },
                "Start as usual" => {
                    self.broke = false;
                    go = self.play(self.load.clone());
                }
                "Start safely" => go = Go::Restart { safe: true, rays: false, play: true },
                "New world" => self.turn(Page::New),
                "Settings" => self.turn(Page::Settings),
                _ => go = Go::Quit,
            }
        }
        // the big shaders are compiled from the first moment on, whatever is chosen here
        let by = s.h - 64.0 * size;
        let says = if load.failed { "The world could not be loaded: crash.log says why".to_string() } else { compiling() };
        ui.text(x, by, 13.0 * size, false, &says, faded(if load.failed { BRASS } else { GREY }, show));
        let mark = format!("DELTAENGINE {VERSION}   ·   {}{}", load.gpu, super::fsr::name().map(|n| format!("   ·   {n}")).unwrap_or_default());
        let (mw, _) = ui.measure(12.0 * size, false, &mark);
        ui.text(s.w - x - mw, by, 12.0 * size, false, &mark, faded(GREY, show * 0.8));
        go
    }
}

// a seed by chance
fn dice() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    ((t ^ t >> 17).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40).to_string().chars().take(6).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn front_load_list() {
        let (no, down, up) = (Keys::default(), Keys { down: true, ..Default::default() }, Keys { up: true, ..Default::default() });
        // eleven games: down the list, it moves along, then "Back", then from the top again
        let mut at = (0, 0);
        let mut seen = vec![0];
        for _ in 0..10 {
            at = scrolled(at.0, at.1, down, 11);
            seen.push(at.0 + at.1);
        }
        assert_eq!(seen, (0..11).collect::<Vec<_>>());
        at = scrolled(at.0, at.1, down, 11);
        assert_eq!(at, (3, SHOWN));
        assert_eq!(scrolled(at.0, at.1, down, 11), (0, 0));
        // and up again: from the first to "Back", with the end of the list above it
        assert_eq!(scrolled(0, 0, up, 11), (3, SHOWN));
        assert_eq!(scrolled(3, 0, up, 11), (2, 0));
        // the wheel stops at both ends
        assert_eq!(scrolled(0, 2, Keys { wheel: 9, ..no }, 11), (3, 2));
        assert_eq!(scrolled(3, 2, Keys { wheel: -9, ..no }, 11), (0, 2));
        // a short list is as it was
        assert_eq!(scrolled(0, 2, down, 3), (0, 3));
        assert_eq!(scrolled(0, 3, down, 3), (0, 0));
        assert_eq!(scrolled(0, 0, Keys { wheel: 1, ..no }, 0), (0, 0));
    }
    #[test]
    fn front_settings() {
        for size in 0..SIZES.len() {
            let s = Settings { size, share: 0.85, fsr: size > 2, rays: size % 2 == 0, half: size % 3 == 1, full: size > 1, splash: size == 3, sound: size as u32 * 2, above: size == 2, below: size == 1, world: (size * 7).to_string(), save: if size > 2 { size.to_string() } else { String::new() }, fov: (size > 1).then_some(50.0 + size as f32 * 5.0) };
            assert_eq!(Settings::of(&s.text()), s);
        }
        assert_eq!(Settings::of("size = nonsense\nshare = 9\nwhat"), Settings { share: 1.0, ..Default::default() });
    }
    // a new game goes to a world with people one can be, if there is one (WORLD=<one>)
    #[test]
    fn front_finds_a_world() {
        let l = worlds();
        let f = Front::new(Settings { splash: false, ..Default::default() });
        println!("RESULT {:?}, chosen {}", l.iter().map(|w| (w, lived_in(w))).collect::<Vec<_>>(), f.set.world);
        assert!(lived_in(&f.set.world) || !l.iter().any(|w| lived_in(w)));
    }
    #[test]
    fn front_volume_ends() {
        let mut f = Front::new(Settings { splash: false, sound: 10, ..Default::default() });
        f.keep = true;
        let sound = OPTIONS.iter().position(|o| *o == "Sound").unwrap();
        let mut go = |step, hit| {
            f.change(sound, step, hit);
            f.set.sound
        };
        // left and right stop at the ends
        assert_eq!(go(1, false), 10);
        // a click goes round
        assert_eq!(go(1, true), 0);
        assert_eq!(go(-1, false), 0);
        assert_eq!(go(1, false), 1);
    }
    #[test]
    fn front_broken_start() {
        let mut f = Front::new(Settings { splash: false, ..Default::default() });
        (f.keep, f.page, f.broke, f.saves) = (true, Page::Start, true, vec![]);
        assert!(!f.lines().contains(&"Load game".to_string()));
        f.saves = vec![Save { id: "3".into(), world: "42".into(), ..Default::default() }];
        assert!(f.lines().contains(&"Load game".to_string()));
        // after a failed load the chosen game needs another program
        f.fail();
        let game = f.saves.first().cloned();
        assert_eq!(f.play(game), Go::Restart { safe: false, rays: true, play: true });
        assert_eq!(f.set.save, "3");
    }
    // Esc and Enter (or B and A) in the same picture: back, and nothing is begun
    #[test]
    fn front_back_wins() {
        super::super::dry_run::ON.store(true, std::sync::atomic::Ordering::Relaxed); // nothing is drawn
        let gpu = super::super::init_gpu();
        let size = wgpu::Extent3d { width: 64, height: 64, depth_or_array_layers: 1 };
        let behind = gpu.device.create_texture(&wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] });
        let mut ug = super::super::ui_gpu::UiRenderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm, &behind.create_view(&Default::default()), (64, 64));
        let (mut st, pads) = (super::super::ui_kit::UiState::new(), super::super::gamepad::Gamepads::new());
        let mut f = Front::new(Settings { splash: false, ..Default::default() });
        (f.keep, f.page, f.at, f.seed) = (true, Page::New, 2, "999999999".into()); // no world has this number
        let mut ui = UiCtx::begin(&mut st, &mut ug, &pads, Default::default(), 1600.0, 900.0);
        let go = f.draw(&mut ui, Keys { ok: true, back: true, ..Default::default() }, Loading { failed: false, gpu: "" });
        let _ = ui.finish();
        assert_eq!((go, f.page), (Go::Stay, Page::Start));
    }
}
