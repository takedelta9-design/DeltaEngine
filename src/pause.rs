// The pause menu: Esc or the controller's Menu. The world stands still behind it (main.rs steps nobody while it is open).
// The sliders, the frame times and the rest of the workshop are behind Debug (ui_proto.rs).
use super::front::{self, Front, Keys, GREY, PAPER};
use super::params::Params;
use super::ui_kit::{rgba, Rect, UiCtx};

const BRASS: [f32; 4] = super::ui_proto::BRASS;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do {
    Stay,
    Resume,
    Map,
    Bag,
    Family,
    Next(super::family::Next), // whoever was played is dead: on as somebody else
    Wakes(f64), // time has passed: they get up at that hour of the game
    Save,
    Second, // the second player comes or goes
    Debug,
    Full(bool),
    Restart, // save, start again with the new picture, and on from here
    Leave,   // save, and to the start screen
    Load,    // start again from the last time it was saved
    Quit,    // save, and out
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Top,
    Settings,
    Controls,
    Dead(bool), // they died; is there a saved game to go back to?
}
pub struct Pause {
    pub open: bool,
    page: Page,
    at: usize,
    show: f32,
    mouse: (f32, f32),
}
// what it says beside the lines
pub struct Info {
    pub world: String,
    pub day: f32,
    pub hour: String, // and the day of the week
    pub played: f64,          // seconds
    pub unsaved: Option<f32>, // seconds since the last time; none: never saved
    pub failed: bool,         // the last time it could not be saved
    pub walks: bool,
    pub family: bool, // somebody of the books is played
    pub two: bool, // there are two players
}
// what | keyboard and mouse | controller
pub const CONTROLS: [(&str, &str, &str); 22] = [
    ("Move", "W A S D", "Left stick"),
    ("Look, reach, aim", "Pointer", "Right stick"),
    ("Run", "Shift", "L3"),
    ("Walk or jog", "X", "R3"),
    ("Jump, get up", "Space", "A"),
    ("Crouch", "C", "B"),
    ("Talk, open, take, drag", "E", "X"),
    ("Put down", "G", "X, held"),
    ("Into the other hand", "F", "Y"),
    ("Look through the bag", "V", "Cross down"),
    ("Get in and out, drive", "E, W A S D", "X, stick, RT, LT"),
    ("Handbrake, horn, lamps", "Space, H, F", "X held, A, Y"),
    ("Fighting stance", "Right mouse", "LT"),
    ("Shove", "Left mouse", "RT"),
    ("Nearer, farther", "Wheel", "LB + right stick"),
    ("Emote", "J", "Cross up"),
    ("Inventory", "Tab", "Cross left"),
    ("Map and its people", "M", "Back"),
    ("Pause", "Esc", "Menu"),
    ("Save", "F6", ""),
    ("Full screen", "F11", ""),
    ("Debug  ·  Fly", "F1  ·  F4", ""),
];
const FOV: (f32, f32) = (50.0, 100.0);

fn long(t: f64) -> String {
    let m = (t / 60.0) as u64;
    if m < 60 { format!("{m} min") } else { format!("{} h {:02} min", m / 60, m % 60) }
}
impl Pause {
    pub fn new() -> Pause {
        Pause { open: false, page: Page::Top, at: 0, show: 0.0, mouse: (-1.0, -1.0) }
    }
    pub fn turn(&mut self, open: bool) {
        self.open = open;
        if open {
            (self.page, self.at) = (Page::Top, 0);
        }
    }
    // the end of them. There is no way back into the game from here
    pub fn die(&mut self, saved: bool) {
        (self.open, self.page, self.at) = (true, Page::Dead(saved), 0);
    }
    // something else takes the whole screen
    pub fn hide(&mut self) {
        (self.open, self.show) = (false, 0.0);
    }
    // still on the screen, or fading
    pub fn seen(&self) -> bool {
        self.open || self.show > 0.01
    }
    fn lines(&self, front: &Front, info: &Info) -> Vec<&'static str> {
        match self.page {
            Page::Top => ["Resume", "Family", "Map", "Inventory", "Save", "Second player", "Settings", "Controls", "Debug", "Start screen", "Quit"].into_iter().filter(|l| info.family || *l != "Family").collect(),
            Page::Settings => {
                let mut l: Vec<&str> = front::OPTIONS[..front::SPLASH].to_vec();
                l.extend(["Field of view", "Frame times on screen"]);
                if front.other_picture() {
                    l.push("Restart with this picture");
                }
                l.push("Back");
                l
            }
            Page::Controls => vec!["Back"],
            Page::Dead(true) => vec!["Load the last save", "Start screen", "Quit"],
            Page::Dead(false) => vec!["Start screen", "Quit"],
        }
    }
    // s: the part of the window it has
    pub fn draw(&mut self, ui: &mut UiCtx, s: Rect, k: Keys, front: &mut Front, params: &mut Params, info: &Info) -> Do {
        self.show += ((self.open as i32 as f32) - self.show) * (1.0 - (-ui.input.dt * 16.0).exp());
        let show = self.show;
        if !self.seen() {
            return Do::Stay;
        }
        let dim = |c: [f32; 4], a: f32| [c[0], c[1], c[2], c[3] * a * show];
        let size = (s.h / 900.0).clamp(0.62, 1.8);
        let left = (s.w * 0.07).clamp(28.0, 140.0);
        let (row, px, w) = (44.0 * size, 20.0 * size, (500.0 * size).min(s.w - 2.0 * left));
        let x = s.x + left;
        let edge = (x + w + 40.0 * size).min(s.x + s.w);
        ui.rect(s, 0.0, dim(rgba(8, 10, 9, 1.0), 0.45));
        ui.rect_grad(Rect::new(s.x, s.y, edge - s.x, s.h), 0.0, dim(rgba(9, 11, 10, 1.0), 0.86), dim(rgba(15, 18, 16, 1.0), 0.86), 0.0, [0.0; 4], 0.0);
        ui.rect(Rect::new(edge, s.y, 1.0, s.h), 0.0, dim(rgba(235, 228, 215, 1.0), 0.13));
        let head = match self.page {
            Page::Top => "PAUSED",
            Page::Settings => "SETTINGS",
            Page::Controls => "CONTROLS",
            Page::Dead(_) => "YOU STARVED",
        };
        let top = s.y + s.h * 0.10;
        ui.text(x, top, 36.0 * size, true, head, dim(PAPER, 1.0));
        ui.rect(Rect::new(x + 2.0, top + 50.0 * size, 40.0 * size, 2.0), 0.0, dim(BRASS, 0.8));
        if matches!(self.page, Page::Top | Page::Dead(_)) {
            let t = format!("World {}   ·   {}   ·   day {:.0} of the year   ·   {} played", info.world, info.hour, info.day, long(info.played));
            ui.text(x, top + 64.0 * size, 13.0 * size, false, &t, dim(GREY, 1.0));
        }
        let mut y = top + 112.0 * size;
        if self.page == Page::Controls {
            let step = 23.0 * size;
            for (i, t) in ["", "Keyboard and mouse", "Controller"].iter().enumerate() {
                ui.text(x + [0.0, 0.44, 0.77][i] * w, y - 4.0 * size, 12.0 * size, true, t, dim(BRASS, 0.9));
            }
            y += step;
            for (what, key, pad) in CONTROLS {
                ui.text(x, y, 14.0 * size, false, what, dim(GREY, 1.0));
                ui.text(x + 0.44 * w, y, 14.0 * size, false, key, dim(PAPER, 1.0));
                ui.text(x + 0.77 * w, y, 14.0 * size, false, pad, dim(PAPER, 1.0));
                y += step;
            }
            y += 14.0 * size;
        }
        // keys, mouse and gamepad move the same mark
        let lines = self.lines(front, info);
        let k = if self.open { k } else { Keys::default() };
        let clicked = self.open && ui.input.mouse_pressed;
        let moved = ui.input.mouse != self.mouse;
        self.mouse = ui.input.mouse;
        let over = (0..lines.len()).find(|i| Rect::new(x - 14.0, y + *i as f32 * row - 8.0 * size, w, row).contains(ui.input.mouse.0, ui.input.mouse.1));
        if let (true, Some(i)) = (moved || clicked, over) {
            self.at = i;
        }
        let n = lines.len();
        self.at = (self.at.min(n - 1) + n + k.down as usize - k.up as usize) % n;
        let hit = k.ok || clicked && over == Some(self.at);
        let step = k.right as i32 - k.left as i32 + hit as i32;
        let fov = params.get("fov");
        let seen = ui.state.players[0].show_timing;
        for (i, name) in lines.iter().enumerate() {
            let on = i == self.at;
            if on {
                ui.rect(Rect::new(x - 14.0, y - 8.0 * size, w, row - 4.0), 2.0, dim([1.0, 0.98, 0.94, 0.06], 1.0));
                ui.rect(Rect::new(x - 14.0, y - 8.0 * size, 2.0, row - 4.0), 0.0, dim(BRASS, 1.0));
            }
            let off = *name == "Inventory" && !info.walks;
            ui.text(x + 4.0, y, px, on, name, dim(if on { PAPER } else { GREY }, if off { 0.5 } else { 1.0 }));
            let side = match (self.page, *name) {
                (Page::Settings, "Field of view") => format!("{fov:.0}"),
                (Page::Settings, "Frame times on screen") => if seen { "On".into() } else { "Off".into() },
                (Page::Settings, _) if i < front::SPLASH => front.option(i),
                (Page::Top, "Save") if info.failed => "could not be saved".into(),
                (Page::Top, "Save") => match info.unsaved {
                    Some(t) if t < 60.0 => "saved".into(),
                    Some(t) => format!("{} since the last", long(t as f64)),
                    None => "not saved yet".into(),
                },
                (Page::Top, "Second player") => if info.two { "leave".into() } else { "join".into() },
                _ => String::new(),
            };
            let (vw, _) = ui.measure(px, on, &side);
            ui.text(x + w - 34.0 * size - vw, y, px, on, &side, dim(if on { BRASS } else { GREY }, 1.0));
            y += row;
        }
        let name = lines[self.at];
        let note = match (self.page, name) {
            (Page::Settings, "Field of view") => "How wide the eye looks, in degrees.",
            (Page::Settings, "Frame times on screen") => "What each part of a picture costs, in a corner while you play.",
            (Page::Settings, "Restart with this picture") => "Saves, starts the game again and goes on right here.",
            (Page::Settings, "Back") if front.other_picture() => "The new picture comes with the next start.",
            (Page::Settings, _) if self.at < front::SPLASH => front::ABOUT[self.at],
            (Page::Dead(_), "Load the last save") => "Back to the last time the game was saved.",
            (Page::Dead(_), "Start screen") => "Another world or another game.",
            (Page::Top, "Second player") if info.two => "What they have with them is kept for the next time.",
            (Page::Top, "Second player") => "Half the screen for somebody with a controller. Menu on a second controller does the same.",
            (Page::Top, "Family") => "What you have, and who comes after you.",
            (Page::Top, "Debug") => "Every slider, the frame times, flying, the crowd and the birds. The world goes on.",
            (Page::Top, "Start screen") => "Saves first. Another world or another game.",
            (Page::Top, "Quit") => "Saves first.",
            _ => "",
        };
        // (a setting that could not be written down would be gone at the next start without a word)
        let note = if self.page == Page::Settings && !front.note().is_empty() { front.note() } else { note };
        ui.text(x + 4.0, y + 12.0 * size, 13.0 * size, false, note, dim(GREY, 1.0));
        if !info.two {
            ui.draw_toasts(); // (else the other half is drawn as always, and all of them with it)
        }
        if !self.open {
            return Do::Stay;
        }
        if k.back {
            return match self.page {
                Page::Top => Do::Resume,
                Page::Dead(_) => Do::Stay,
                _ => self.up(),
            };
        }
        match self.page {
            Page::Top if hit => match name {
                "Resume" => Do::Resume,
                "Map" => Do::Map,
                "Inventory" if info.walks => Do::Bag,
                "Family" => Do::Family,
                "Save" => Do::Save,
                "Second player" => Do::Second,
                "Debug" => Do::Debug,
                "Start screen" => Do::Leave,
                "Quit" => Do::Quit,
                "Settings" | "Controls" => {
                    self.page = if name == "Settings" { Page::Settings } else { Page::Controls };
                    self.at = 0;
                    Do::Stay
                }
                _ => Do::Stay,
            },
            Page::Settings if step != 0 => match name {
                "Field of view" => {
                    let v = fov + 5.0 * step as f32;
                    params.set("fov", if hit && v > FOV.1 { FOV.0 } else { v.clamp(FOV.0, FOV.1) });
                    front.keep_fov(params.get("fov"));
                    Do::Stay
                }
                "Frame times on screen" => {
                    ui.state.players[0].show_timing = !seen;
                    Do::Stay
                }
                "Restart with this picture" if hit => Do::Restart,
                "Back" if hit => self.up(),
                _ if self.at < front::SPLASH => front.change(self.at, step, hit).map_or(Do::Stay, Do::Full),
                _ => Do::Stay,
            },
            Page::Controls if hit => self.up(),
            Page::Dead(_) if hit => match name {
                "Load the last save" => Do::Load,
                "Quit" => Do::Quit,
                _ => Do::Leave,
            },
            _ => Do::Stay,
        }
    }
    // a page back, on the line it was opened from
    fn up(&mut self) -> Do {
        let from = if self.page == Page::Settings { 5 } else { 6 };
        (self.page, self.at) = (Page::Top, from);
        Do::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::super::{dry_run, gamepad, init_gpu, studio, ui_gpu, ui_kit, Gpu};
    use super::*;
    // through the whole menu with the keys; nothing is drawn. With OUT= the processor draws every page into that folder
    #[test]
    fn pause_menu() {
        needs!(Font);
        let out = std::env::var("OUT").ok();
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
        let mut front = Front::new(front::Settings { splash: false, ..Default::default() });
        front.keep = true;
        let mut params = Params::default();
        let mut p = Pause::new();
        p.turn(true);
        let info = Info { world: "108079".into(), day: 165.0, hour: "Monday, 08:12".into(), played: 4000.0, unsaved: Some(200.0), failed: false, walks: true, family: false, two: false };
        let no = Keys::default();
        let mut frame = |p: &mut Pause, k: Keys, name: &str| {
            let ui_in = ui_kit::UiInput { dt: if name.is_empty() { 1.0 / 60.0 } else { 2.0 }, now: 1.0, mouse: (-9.0, -9.0), ..Default::default() };
            let mut ctx = UiCtx::begin(&mut st, &mut ug, &pads, ui_in, w as f32, h as f32);
            let whole = ctx.screen;
            let d = p.draw(&mut ctx, whole, k, &mut front, &mut params, &info);
            let (quads, blur) = ctx.finish();
            assert!(quads.len() > 10);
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
            (d, params.get("fov"))
        };
        let (down, ok, right, back) = (Keys { down: true, ..no }, Keys { ok: true, ..no }, Keys { right: true, ..no }, Keys { back: true, ..no });
        frame(&mut p, no, "pause_top");
        // every line does what it says
        for want in [Do::Resume, Do::Map, Do::Bag, Do::Save, Do::Second, Do::Stay, Do::Stay, Do::Debug, Do::Leave, Do::Quit] {
            assert_eq!(frame(&mut p, ok, "").0, want);
            if want == Do::Stay {
                assert_ne!(p.page, Page::Top);
                let name = if p.page == Page::Settings { "pause_settings" } else { "pause_controls" };
                frame(&mut p, no, name);
                assert_eq!(frame(&mut p, back, "").0, Do::Stay);
                assert_eq!(p.page, Page::Top);
            }
            frame(&mut p, down, "");
        }
        assert_eq!(p.at, 0, "once around");
        // another sharpness asks for a restart
        p.turn(true);
        (0..5).for_each(|_| {
            frame(&mut p, down, "");
        });
        frame(&mut p, ok, "");
        frame(&mut p, down, "");
        frame(&mut p, right, "");
        (0..6).for_each(|_| {
            frame(&mut p, down, "");
        });
        assert_eq!(frame(&mut p, right, "").1, 65.0);
        frame(&mut p, down, "");
        frame(&mut p, down, "pause_restart");
        assert_eq!(frame(&mut p, ok, "").0, Do::Restart);
        assert_eq!(frame(&mut p, back, "").0, Do::Stay);
        assert_eq!(frame(&mut p, back, "").0, Do::Resume);
        p.turn(false);
        assert_eq!(frame(&mut p, ok, "").0, Do::Stay, "a menu that fades takes no orders");
        // dead: nothing leads back into the game. Without a saved game there is none to load
        for (saved, wants) in [(true, vec![Do::Load, Do::Leave, Do::Quit]), (false, vec![Do::Leave, Do::Quit])] {
            p.die(saved);
            frame(&mut p, no, "pause_dead");
            assert_eq!(frame(&mut p, back, "").0, Do::Stay);
            for want in wants {
                assert_eq!(frame(&mut p, ok, "").0, want);
                frame(&mut p, down, "");
            }
            assert_eq!(p.at, 0, "once around");
        }
    }
}
