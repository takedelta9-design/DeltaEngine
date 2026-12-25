// Minimalist editorial wilderness UI built on Treeworld's custom GPU SDF framework (`ui_kit` + `ui_gpu` + `gamepad`).
// Strict gameplay/menu separation: when the menu is closed, zero interactive widgets or focusables are registered,
// so movement, camera look, and controller gameplay can never bleed into the UI.

use crate::gamepad::{BTN_A, BTN_B, BTN_LB, BTN_RB, BTN_X, BTN_Y, MAX_PADS};
use crate::params::{Params, PARAMS};
use crate::ui_kit::{rgba, InputMode, Rect, SplitLayout, UiCtx, PLAYER_COLORS};

pub struct HudInfo<'a> {
    pub menu: Option<usize>, // in whose part of the window the pause menu is
    pub fps: f32,
    pub walking: bool,
    pub slow: bool,
    pub strafe: bool,
    pub ragdoll_on: bool,
    pub ragdoll_state: &'a str,
    pub clip_name: &'a str,
    pub mob_cov: (usize, usize),
    pub doll: bool,
    pub alt: f32,
    pub visible_trees: &'a str,
    pub ground_y: f32,
    pub sun_elev: f32,
    pub active_keys: ActiveHints,
    pub anim: Option<&'a AnimInfo>,
    pub last_key: Option<(&'a str, &'a str, f32)>, // which, what came of it, how long ago
    pub npc_count: usize,
    pub npc_summary: &'a str,
    pub npc_wander: bool,
    pub flock_summary: &'a str,
    pub flock_kind: &'a str, // what the next flock is made of
    pub flocks_wild: bool,
    pub beast_summary: &'a str,
    pub beast_kind: &'a str,
    pub beasts_on: bool,
    pub folk_on: bool,
    pub sun_goes: bool,
    pub hour: f32,
    pub above: bool,
}

// What the character does right now (creator::Scene::world_anim). Directions in radians, to the right of where the camera looks
#[derive(Default, Clone)]
pub struct AnimInfo {
    pub doing: &'static str,
    pub clip: String,
    pub computed: bool, // hips, hands and feet follow a worked-out path, the recording only goes on underneath
    pub sec: f32,
    pub of: f32,
    pub rate: f32,
    pub speed: f32,
    pub crouch: bool,
    pub down: [bool; 2],
    pub facing: f32,
    pub off: f32, // degrees between that and where they should face
    pub moving: Option<f32>,
    pub asked: Option<f32>,
    pub ahead: String,
}

#[derive(Default, Clone, Copy)]
pub struct ActiveHints {
    pub moving: bool,
    pub jump: bool,
    pub crouch: bool,
    pub sprint: bool,
    pub shove: bool,
}

#[derive(Default, Debug, PartialEq)]
pub struct ProtoActions {
    pub toggle_mode: bool,
    pub toggle_ragdoll: bool,
    pub toggle_doll: bool,
    pub toggle_walk: bool,
    pub toggle_above: bool,
    pub toggle_strafe: bool,
    pub trigger_hop: bool,
    pub trigger_emote: bool,
    pub trigger_death: bool,
    pub reset_player: bool,
    pub shove_n: Option<f32>,
    pub spawn_npcs: usize,
    pub clear_npcs: bool,
    pub folk: Option<bool>,
    pub sun_goes: Option<bool>,
    pub hour: Option<f32>,
    pub toggle_npc_wander: bool,
    pub spawn_flock: Option<usize>, // how many birds, 0 = as many as the kind likes
    pub next_flock_kind: bool,
    pub clear_flocks: bool,
    pub toggle_flocks: bool,
    pub spawn_beasts: bool,
    pub next_beast_kind: i32,
    pub clear_beasts: bool,
    pub toggle_beasts: bool,
    pub save_params: bool,
    pub load_params: bool,
    pub reset_params: bool,
    pub rumble_slot: Option<(usize, f32, f32, f32)>,
    pub toggle_drawer: bool,
    pub measure: bool, // what the ground costs here (measure.rs)
    pub write_timing: bool, // the numbers of the Timing page into a file
}

const INK: [f32; 4] = [0.93, 0.91, 0.88, 0.96];
const INK_MUTED: [f32; 4] = [0.60, 0.58, 0.54, 0.90];
const INK_DIM: [f32; 4] = [0.44, 0.43, 0.40, 0.85];
const RULE: [f32; 4] = [0.92, 0.89, 0.84, 0.11];
pub const BRASS: [f32; 4] = PLAYER_COLORS[0];
const TERRACOTTA: [f32; 4] = [0.74, 0.38, 0.31, 1.0];
const MOSS: [f32; 4] = [0.50, 0.72, 0.56, 1.0];

// Top right, also while the menu is open: the state, the recording and how far it is, three directions, the last key, the next thing on the way
fn draw_anim_overlay(ui: &mut UiCtx, a: &AnimInfo, key: Option<(&str, &str, f32)>) {
    let (w, h) = (316.0, 208.0);
    let r = Rect::new(ui.screen.w - w - 18.0, 16.0, w, h);
    ui.rect(r, 6.0, rgba(12, 13, 12, 0.66));
    let (x, right) = (r.x + 14.0, r.x + w - 14.0);
    let mut y = r.y + 12.0;
    ui.text(x, y, 17.0, true, a.doing, INK);
    let speed = format!("{:.1} m/s{}", a.speed, if a.crouch { "  ·  crouched" } else { "" });
    let (sw, _) = ui.measure(12.0, false, &speed);
    ui.text(right - sw, y + 4.0, 12.0, false, &speed, INK_MUTED);
    y += 27.0;
    let clip = if a.computed { format!("computed, over {}", a.clip) } else { a.clip.clone() };
    ui.text(x, y, 12.0, false, &clip, BRASS);
    y += 20.0;
    let bar = w - 28.0;
    ui.rect(Rect::new(x, y, bar, 3.0), 1.5, RULE);
    ui.rect(Rect::new(x, y, bar * (a.sec / a.of.max(0.01)).clamp(0.0, 1.0), 3.0), 1.5, BRASS);
    y += 9.0;
    ui.text(x, y, 11.0, false, &format!("{:.2} of {:.2} s   ·   speed {:.2}", a.sec, a.of, a.rate), INK_MUTED);
    let feet = format!("feet  {} {}", if a.down[0] { "L" } else { "-" }, if a.down[1] { "R" } else { "-" });
    let (fw, _) = ui.measure(11.0, false, &feet);
    ui.text(right - fw, y, 11.0, false, &feet, INK_MUTED);
    y += 24.0;

    // the dial: up is where the camera looks
    let d = 62.0;
    let dial = Rect::new(x, y, d, d);
    ui.radial_arc(dial, 0.0, std::f32::consts::TAU, 1.5, INK_DIM, INK_DIM);
    let mut tick = |at: f32, inset: f32, wide: f32, col: [f32; 4]| ui.radial_arc(dial.inset(inset), at - std::f32::consts::FRAC_PI_2 - wide * 0.5, wide, 5.0, col, col);
    if let Some(v) = a.asked {
        tick(v, 1.0, 0.34, INK);
    }
    if let Some(v) = a.moving {
        tick(v, 8.0, 0.46, MOSS);
    }
    tick(a.facing, 15.0, 0.70, BRASS);
    let deg = |v: Option<f32>| v.map_or("-".to_string(), |v| format!("{:+.0}°", v.to_degrees()));
    for (i, (name, v, col)) in [("asked", deg(a.asked), INK), ("moving", deg(a.moving), MOSS), ("facing", format!("{}   ({:.0}° to go)", deg(Some(a.facing)), a.off), BRASS)].iter().enumerate() {
        let ty = y + 4.0 + i as f32 * 19.0;
        ui.rect(Rect::new(x + d + 16.0, ty + 3.0, 8.0, 8.0), 2.0, *col);
        ui.text(x + d + 32.0, ty, 12.0, false, name, INK_MUTED);
        ui.text(x + d + 88.0, ty, 12.0, false, v, INK);
    }
    y += d + 12.0;
    let last = key.map_or("no key yet".to_string(), |(k, did, ago)| format!("{k}:  {did}   ({ago:.1} s ago)"));
    ui.text(x, y, 12.0, false, &last, INK);
    y += 18.0;
    ui.text(x, y, 12.0, false, if a.ahead.is_empty() { "nothing on the way" } else { &a.ahead }, if a.ahead.is_empty() { INK_DIM } else { MOSS });
}

/// Native GPU SDF loading screen rendered immediately on startup (replaces waiting on a black console window).
pub fn draw_loading_screen(ui: &mut UiCtx, progress: f32, phase: &str, detail: &str, gpu_name: &str, elapsed: f32) {
    let s = ui.screen;
    // Deep forest-night matte gradient backdrop
    ui.rect_grad(s, 0.0, rgba(11, 13, 12, 1.0), rgba(18, 21, 19, 1.0), 0.0, [0.0; 4], 0.0);

    // Subtle architectural framing rules
    let mx = (s.w * 0.07).clamp(36.0, 96.0);
    let my = (s.h * 0.07).clamp(32.0, 72.0);
    ui.rect(Rect::new(mx, my, s.w - mx * 2.0, 1.0), 0.0, rgba(235, 228, 215, 0.08));
    ui.rect(Rect::new(mx, s.h - my, s.w - mx * 2.0, 1.0), 0.0, rgba(235, 228, 215, 0.08));

    // Centered minimalist wordmark
    let title = "T R E E W O R L D";
    let (tw, th) = ui.measure(32.0, true, title);
    let cx = (s.w - tw) * 0.5;
    let cy = s.h * 0.43 - th * 0.5;
    ui.text(cx, cy, 32.0, true, title, rgba(236, 232, 224, 0.94));

    // Subtle brass accent tick below wordmark
    let tick_w = 34.0;
    ui.rect(Rect::new((s.w - tick_w) * 0.5, cy + th + 16.0, tick_w, 1.5), 0.0, [BRASS[0], BRASS[1], BRASS[2], 0.72]);

    // Lower progress bar + live phase readout
    let bar_w = (s.w - mx * 2.0).min(560.0);
    let bar_x = mx;
    let bar_y = s.h - my - 46.0;
    let pct = progress.clamp(0.0, 1.0);

    // Live phase label & numeric percentage
    ui.text(bar_x, bar_y - 24.0, 13.0, false, phase, INK);
    let pct_str = format!("{:>3.0}%", pct * 100.0);
    let (pw, _) = ui.measure(12.5, true, &pct_str);
    ui.text(bar_x + bar_w - pw, bar_y - 24.0, 12.5, true, &pct_str, BRASS);

    // 2px hairline progress track + warm brass fill + subtle moving shimmer lead
    ui.rect(Rect::new(bar_x, bar_y, bar_w, 2.0), 0.0, rgba(235, 228, 215, 0.14));
    let fill_w = (bar_w * pct).max(if pct > 0.0 { 2.0 } else { 0.0 });
    if fill_w > 0.0 {
        ui.rect(Rect::new(bar_x, bar_y, fill_w, 2.0), 0.0, BRASS);
        let pulse = 0.55 + 0.45 * (elapsed * 4.2).sin();
        ui.rect(Rect::new((bar_x + fill_w - 6.0).max(bar_x), bar_y - 0.5, 6.0, 3.0), 0.0, [0.96, 0.91, 0.80, 0.75 * pulse]);
    }

    // Detail sub-line (e.g. elapsed / asset count)
    if !detail.is_empty() {
        ui.text(bar_x, bar_y + 10.0, 11.5, false, detail, INK_MUTED);
    }

    // Bottom-right quiet hardware & controls whisper
    let right_x = s.w - mx;
    let hints = "WASD / Left Stick  Move   |   E / X  Take   |   Tab / Cross left  Inventory   |   M / Back  Map   |   Esc / Menu  Pause";
    let (hw, _) = ui.measure(11.5, false, hints);
    ui.text(right_x - hw, bar_y - 22.0, 11.5, false, hints, INK_DIM);
    if !gpu_name.is_empty() {
        let meta = format!("{}   ·   {:.1}s", gpu_name, elapsed);
        let (mw, _) = ui.measure(11.0, false, &meta);
        ui.text(right_x - mw, bar_y + 10.0, 11.0, false, &meta, INK_DIM);
    }
}

// ---- Timing: the page of the drawer and the quiet overlay (data: ui.state.timing, see timing.rs)
fn ms_col(ms: f32) -> [f32; 4] {
    if ms <= 16.7 {
        MOSS
    } else if ms <= 33.3 {
        BRASS
    } else {
        TERRACOTTA
    }
}

// the last frame times as bars, newest on the right, with lines at 16.7 and 33.3 ms
fn frame_graph(ui: &mut UiCtx, r: Rect, t: &crate::timing::Timing, bars: usize, labels: bool) {
    ui.rect(r, 3.0, rgba(0, 0, 0, 0.22));
    let (n, top) = (t.len().min(bars), 50.0f32);
    let bw = r.w / bars as f32;
    for k in 0..n {
        let ms = t.at(t.len() - n + k);
        let h = ((ms / top).min(1.0) * (r.h - 2.0)).max(1.0);
        let c = ms_col(ms);
        ui.rect(Rect::new(r.x + r.w - (n - k) as f32 * bw, r.y + r.h - h, (bw - 0.2).max(0.6), h), 0.0, [c[0], c[1], c[2], 0.85]);
    }
    for (lim, name) in [(16.7f32, "16.7"), (33.3, "33.3")] {
        let y = r.y + r.h - lim / top * (r.h - 2.0);
        ui.rect(Rect::new(r.x, y, r.w, 1.0), 0.0, rgba(240, 235, 225, 0.22));
        if labels {
            ui.text(r.x + 3.0, y - 11.0, 9.5, false, name, INK_DIM);
        }
    }
}

// a name on the left, a figure on the right and a thin bar of its share below
fn share_row(ui: &mut UiCtx, x: f32, y: f32, w: f32, name: &str, val: &str, share: f32, col: [f32; 4]) {
    ui.text(x + 2.0, y, 11.5, false, name, INK);
    let (vw, _) = ui.measure(11.5, false, val);
    ui.text(x + w - vw - 2.0, y, 11.5, false, val, INK_MUTED);
    ui.rect(Rect::new(x + 2.0, y + 17.0, w - 4.0, 3.0), 1.5, RULE);
    let f = share.clamp(0.0, 1.0);
    if f > 0.002 {
        ui.rect(Rect::new(x + 2.0, y + 17.0, ((w - 4.0) * f).max(2.0), 3.0), 1.5, col);
    }
}

fn draw_timing_tab(ui: &mut UiCtx, body_r: Rect) {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static HIGH: AtomicU32 = AtomicU32::new(0);
    let t = std::mem::take(&mut ui.state.timing);
    let high = HIGH.load(Relaxed) as f32;
    let scroll = ui.begin_scroll("timing_scroll", body_r, high);
    let top = body_r.y - scroll;
    let x = body_r.x;
    let w = body_r.w - if high > body_r.h { 8.0 } else { 0.0 };
    let mut y = top;
    let (vis0, vis1) = (body_r.y - 30.0, body_r.y + body_r.h + 4.0);

    let mut keep = ui.state.players[0].show_timing;
    if ui.toggle("t_keep", Rect::new(x, y, w, 26.0), "Keep on screen while playing", &mut keep, BRASS) {
        ui.state.players[0].show_timing = keep;
    }
    y += 34.0;

    // fps and the figures that matter
    let fps = format!("{:.0}", t.fps);
    let fw = ui.text(x + 2.0, y, 26.0, true, &fps, INK);
    ui.text(x + fw + 8.0, y + 12.0, 12.0, false, "fps", INK_MUTED);
    let ms = format!("{:.1} ms", t.mean);
    let (mw, _) = ui.measure(15.0, true, &ms);
    ui.text(x + w - mw - 2.0, y + 8.0, 15.0, true, &ms, ms_col(t.mean));
    y += 40.0;
    let cw = w / 3.0;
    for (i, (label, v)) in [("average", t.mean), ("slowest 1 %", t.low1), ("worst", t.worst)].into_iter().enumerate() {
        ui.text(x + 2.0 + i as f32 * cw, y, 10.5, false, label, INK_DIM);
        ui.text(x + 2.0 + i as f32 * cw, y + 14.0, 14.0, true, &format!("{:.1} ms", v), ms_col(v));
    }
    y += 40.0;
    frame_graph(ui, Rect::new(x, y, w, 70.0), &t, crate::timing::N, true);
    y += 76.0;
    let secs = t.mean * t.len() as f32 / 1000.0;
    ui.text(x + 2.0, y, 10.5, false, &format!("last {:.0} s  ·  bars: green under 60 fps, brass under 30, red below", secs), INK_DIM);
    y += 22.0;

    // where a frame goes
    let folded = ui.state.players[0].folded.contains("timing_cpu");
    if ui.section_header("timing_cpu", Rect::new(x, y, w, 22.0), "Where a frame goes", folded) && !ui.state.players[0].folded.remove("timing_cpu") {
        ui.state.players[0].folded.insert("timing_cpu");
    }
    y += 28.0;
    if !folded {
        let whole = t.mean.max(0.1);
        if y > vis0 && y < vis1 {
            let (val, share) = match t.gpu_total {
                Some(g) => (format!("{:.2} ms", g), g / whole),
                None => ("-".to_string(), 0.0),
            };
            share_row(ui, x, y, w, "GPU, all timed parts", &val, share, MOSS);
        }
        y += 28.0;
        for (i, name) in crate::timing::CPU_NAMES.iter().enumerate() {
            if y > vis0 && y < vis1 {
                share_row(ui, x, y, w, name, &format!("{:.2} ms", t.cpu[i]), t.cpu[i] / whole, BRASS);
            }
            y += 28.0;
        }
        ui.text(x + 2.0, y, 10.5, false, "CPU and GPU overlap: the slower one sets the pace", INK_DIM);
        y += 22.0;
    }

    // the GPU parts
    let folded = ui.state.players[0].folded.contains("timing_gpu");
    if ui.section_header("timing_gpu", Rect::new(x, y, w, 22.0), "GPU parts, slowest first", folded) && !ui.state.players[0].folded.remove("timing_gpu") {
        ui.state.players[0].folded.insert("timing_gpu");
    }
    y += 28.0;
    if !folded {
        if !t.gpu_ok {
            ui.text(x + 2.0, y, 11.0, false, "This card has no timestamp queries: no GPU times.", INK_DIM);
            y += 22.0;
        } else if t.parts.is_empty() {
            ui.text(x + 2.0, y, 11.0, false, "measuring...", INK_DIM);
            y += 22.0;
        } else {
            let whole = t.gpu_total.unwrap_or_else(|| t.parts.iter().map(|p| p.1).sum()).max(0.01);
            for &(name, v) in &t.parts {
                if y > vis0 && y < vis1 {
                    share_row(ui, x, y, w, name, &format!("{:.2} ms", v), v / whole, MOSS);
                }
                y += 26.0;
            }
        }
    }
    y += 6.0;

    // the facts
    let folded = ui.state.players[0].folded.contains("timing_facts");
    if ui.section_header("timing_facts", Rect::new(x, y, w, 22.0), "Facts", folded) && !ui.state.players[0].folded.remove("timing_facts") {
        ui.state.players[0].folded.insert("timing_facts");
    }
    y += 28.0;
    if !folded {
        let rows = [
            ("Drawn at", format!("{} x {}", t.drawn.0, t.drawn.1)),
            ("Window", format!("{} x {}", t.window.0, t.window.1)),
            ("Upscaler", t.upscaler.to_string()),
            ("Ray tracing", if t.rt { "on" } else { "off" }.to_string()),
            ("Trees drawn", t.trees.clone()),
            ("People", t.people.to_string()),
        ];
        for (k, v) in &rows {
            if y > vis0 && y < vis1 {
                ui.text(x + 2.0, y, 11.5, false, k, INK_MUTED);
                let (vw, _) = ui.measure(11.5, false, v);
                ui.text(x + w - vw - 2.0, y, 11.5, false, v, INK);
            }
            y += 20.0;
        }
        if !t.card.is_empty() && y > vis0 && y < vis1 {
            ui.text(x + 2.0, y, 11.5, false, "Card", INK_MUTED);
            let card: String = t.card.chars().take(36).collect();
            let (vw, _) = ui.measure(11.5, false, &card);
            ui.text(x + w - vw - 2.0, y, 11.5, false, &card, INK);
        }
        y += 20.0;
    }
    HIGH.store((y - top + 8.0) as u32, Relaxed);
    ui.end_scroll(high);
    ui.state.timing = t;
}

// Top right under the animation overlay: fps, frame time, the small graph and the five dearest GPU parts
fn draw_timing_overlay(ui: &mut UiCtx, y0: f32) {
    let t = std::mem::take(&mut ui.state.timing);
    let rows = if t.gpu_ok { t.parts.len().min(5) } else { 0 };
    let (w, h) = (232.0, 14.0 + 24.0 + 40.0 + 8.0 + rows as f32 * 14.0 + if rows > 0 { 4.0 } else { 0.0 });
    let r = Rect::new(ui.screen.w - w - 18.0, y0, w, h);
    ui.rect(r, 6.0, rgba(12, 13, 12, 0.60));
    let (x, right) = (r.x + 12.0, r.x + w - 12.0);
    let mut y = r.y + 10.0;
    let fw = ui.text(x, y, 15.0, true, &format!("{:.0} fps", t.fps), INK);
    ui.text(x + fw + 8.0, y + 3.0, 11.0, false, &format!("{:.1} ms", t.mean), ms_col(t.mean));
    if let Some(g) = t.gpu_total {
        let s = format!("gpu {:.1} ms", g);
        let (sw, _) = ui.measure(11.0, false, &s);
        ui.text(right - sw, y + 3.0, 11.0, false, &s, INK_MUTED);
    }
    y += 24.0;
    frame_graph(ui, Rect::new(x, y, w - 24.0, 40.0), &t, 120, false);
    y += 48.0;
    for &(name, v) in t.parts.iter().take(rows) {
        ui.text(x, y, 10.5, false, name, INK_MUTED);
        let s = format!("{:.2}", v);
        let (sw, _) = ui.measure(10.5, false, &s);
        ui.text(right - sw, y, 10.5, false, &s, INK);
        y += 14.0;
    }
    ui.state.timing = t;
}

pub fn draw_prototype(ui: &mut UiCtx, params: &mut Params, info: &HudInfo) -> ProtoActions {
    let mut act = ProtoActions::default();
    let split = ui.state.split;
    let screen = ui.screen;
    let drawer_open = ui.state.players[0].drawer_open;
    let is_split = split != SplitLayout::Single;

    // 1) Splitscreen dividers + ultra-quiet non-interactive viewport labels
    if is_split {
        ui.draw_split_dividers(split);
        let (viewports, vn) = split.viewports(screen.w, screen.h);
        for &(p_idx, vp) in &viewports[..vn] {
            if p_idx == 0 && drawer_open || info.menu == Some(p_idx) {
                continue;
            }
            ui.scope_viewport(p_idx, vp, |ui| {
                let pad = ui.pads.pads[p_idx];
                let lbl = if pad.connected {
                    format!("P{}  ·  PAD {}", p_idx + 1, p_idx + 1)
                } else if p_idx == 0 {
                    "P1  ·  KBM".to_string()
                } else {
                    "P2  ·  NO CONTROLLER".to_string()
                };
                ui.text_shadow(vp.x + 16.0, vp.y + 14.0, 11.5, true, &lbl, rgba(235, 230, 222, 0.72));
            });
        }
    }

    // 2) Minimalist non-interactive gameplay HUD (ZERO buttons/focusables while playing!)
    if !drawer_open {
        // Optional subtle telemetry line (toggleable in Menu -> Character -> Show Stats)
        if ui.state.players[0].show_stats {
            let mode = if info.walking { if info.slow { "Walk" } else { "Jog" } } else { "Fly" };
            let elev = if info.walking { info.ground_y } else { info.alt };
            let line = format!("{:.0} fps   ·   {}   ·   {}   ·   {:.0} m   ·   {}", info.fps, mode, info.ragdoll_state, elev, info.visible_trees);
            ui.text_shadow(20.0, 16.0, 12.0, false, &line, rgba(236, 232, 224, 0.78));
        }

        // Single quiet corner prompt — no glass box, no colored badges
        let (viewports, vn) = split.viewports(screen.w, screen.h);
        for &(p_idx, vp) in viewports[..vn].iter().filter(|v| info.menu != Some(v.0)) {
            let is_pad = p_idx > 0 || ui.state.players[0].input_mode == InputMode::Gamepad;
            let prompt = if is_pad { "CROSS LEFT  Inventory     BACK  Map     MENU  Pause" } else { "TAB  Inventory     M  Map     ESC  Pause" };
            let (pw, _) = ui.measure(11.5, false, prompt);
            let quiet = 1.0 - ui.state.players[p_idx].bag.anim;
            ui.text_shadow(vp.x + vp.w - pw - 22.0, vp.y + vp.h - 28.0, 11.5, false, prompt, rgba(235, 230, 222, 0.56 * quiet));
        }
    }

    if let (true, Some(a)) = (ui.state.players[0].show_anim, info.anim) {
        draw_anim_overlay(ui, a, info.last_key);
    }
    if ui.state.players[0].show_timing && !drawer_open {
        let y0 = if ui.state.players[0].show_anim && info.anim.is_some() { 16.0 + 208.0 + 10.0 } else { 16.0 };
        draw_timing_overlay(ui, y0);
    }

    // 3) The workshop, docked at the left: Debug in the pause menu, or F1
    let anim = ui.state.players[0].drawer_anim;
    if anim > 0.01 {
        let dw = 352.0f32.min(screen.w - 16.0);
        let dx = -dw + dw * anim;
        let panel_r = Rect::new(dx, 0.0, dw, screen.h);

        ui.scope_viewport(0, screen, |ui| {
            // Subtle edge vignette fade across screen when menu is open
            if anim > 0.05 {
                ui.rect(Rect::new(dx + dw, 0.0, (screen.w - (dx + dw)).max(0.0), screen.h), 0.0, rgba(6, 7, 8, 0.18 * anim));
            }
            ui.glass_panel(panel_r, 0.0, 18.0);
            // Crisp right border hairline
            ui.rect(Rect::new(panel_r.x + dw - 1.0, 0.0, 1.0, screen.h), 0.0, RULE);

            // Header
            let pad_x = panel_r.x + 20.0;
            let inner_w = dw - 40.0;
            ui.text(pad_x, 20.0, 14.0, true, "D E B U G", INK);
            let close_lbl = if ui.state.players[0].input_mode == InputMode::Gamepad { "B  Close" } else { "ESC" };
            let (cw, _) = ui.measure(11.0, false, close_lbl);
            if ui.button("drawer_close", Rect::new(pad_x + inner_w - (cw + 18.0), 16.0, cw + 18.0, 24.0), close_lbl, BRASS, false) {
                act.toggle_drawer = true;
            }

            // Minimal 4-tab underline bar (LB/RB switches on controller)
            let mut tab = ui.state.players[0].tab;
            if ui.tab_bar("main_tabs", Rect::new(pad_x, 52.0, inner_w, 30.0), &["World", "Character", "Controllers", "Timing"], &mut tab, BRASS) {
                ui.state.players[0].tab = tab;
                ui.state.players[0].focused = None;
            }

            let body_r = Rect::new(pad_x, 94.0, inner_w, (screen.h - 112.0).max(240.0));

            match tab {
                // ---------------- TAB 0: WORLD
                0 => {
                    let bw = (body_r.w - 12.0) / 3.0;
                    if ui.button("w_save", Rect::new(body_r.x, body_r.y, bw, 26.0), "Save", BRASS, false) {
                        act.save_params = true;
                    }
                    if ui.button("w_load", Rect::new(body_r.x + bw + 6.0, body_r.y, bw, 26.0), "Load", BRASS, false) {
                        act.load_params = true;
                    }
                    if ui.button("w_reset", Rect::new(body_r.x + (bw + 6.0) * 2.0, body_r.y, bw, 26.0), "Defaults", TERRACOTTA, false) {
                        act.reset_params = true;
                    }

                    // PHOTON WEAVE Vulkan RT header + one-click 0.5x / 1x / 2x / 4x reflection resolution selector
                    let rt_y = body_r.y + 34.0;
                    let rt_on = crate::rays::ON.load(std::sync::atomic::Ordering::Relaxed);
                    let rt_lbl = if rt_on { "PHOTON WEAVE · VULKAN RT" } else { "LIGHTING · FALLBACK" };
                    ui.text(body_r.x, rt_y, 10.5, true, rt_lbl, if rt_on { MOSS } else { INK_DIM });
                    let cur_rs = params.get("refl_scale");
                    let rw = (body_r.w - 18.0) / 4.0;
                    for (idx, (lbl, val)) in [("0.5×", 0.5f32), ("1×", 1.0), ("2×", 2.0), ("4×", 4.0)].iter().enumerate() {
                        let active = (cur_rs - *val).abs() < 0.25 || (idx == 0 && cur_rs <= 0.75) || (idx == 3 && cur_rs > 3.0);
                        let br = Rect::new(body_r.x + idx as f32 * (rw + 6.0), rt_y + 16.0, rw, 24.0);
                        if ui.button(&format!("rt_rs_{}", idx), br, lbl, BRASS, active) {
                            params.set("refl_scale", *val);
                        }
                    }

                    let list_r = Rect::new(body_r.x - 4.0, body_r.y + 82.0, body_r.w + 8.0, (body_r.h - 82.0).max(120.0));
                    const SHAPE: &str = "World (regenerates)";
                    let mut content_h = 8.0f32;
                    let mut grp = "";
                    for d in PARAMS {
                        if d.group != grp {
                            grp = d.group;
                            content_h += 30.0;
                        }
                        if !ui.state.players[0].folded.contains(grp) {
                            content_h += 26.0;
                        }
                    }
                    if !ui.state.players[0].folded.contains(SHAPE) {
                        content_h += 18.0;
                    }
                    content_h += 16.0;

                    let scroll = ui.begin_scroll("world_params_scroll", list_r, content_h);
                    let mut y = list_r.y + 4.0 - scroll;
                    let mut grp = "";
                    for (i, d) in PARAMS.iter().enumerate() {
                        if d.group != grp {
                            grp = d.group;
                            y += 4.0;
                            let folded = ui.state.players[0].folded.contains(grp);
                            let hr = Rect::new(list_r.x + 2.0, y, list_r.w - 10.0, 22.0);
                            if hr.y + hr.h >= list_r.y && hr.y <= list_r.y + list_r.h {
                                if ui.section_header(grp, hr, grp, folded) {
                                    if !ui.state.players[0].folded.remove(grp) {
                                        ui.state.players[0].folded.insert(grp);
                                    }
                                }
                            }
                            y += 26.0;
                            // the towns are laid on the land once, when the world is loaded
                            if grp == SHAPE && !folded {
                                if y >= list_r.y && y <= list_r.y + list_r.h {
                                    ui.text(list_r.x + 6.0, y, 10.5, false, "Towns fit the new land after save and restart", INK_DIM);
                                }
                                y += 18.0;
                            }
                        }
                        if ui.state.players[0].folded.contains(grp) {
                            continue;
                        }
                        let sr = Rect::new(list_r.x + 2.0, y, list_r.w - 10.0, 24.0);
                        if sr.y + sr.h >= list_r.y - 24.0 && sr.y <= list_r.y + list_r.h + 24.0 {
                            let mut v = if let Some((pi, pv)) = ui.state.players[0].pending_param {
                                if pi == i { pv } else { params.v[i] }
                            } else {
                                params.v[i]
                            };
                            let label = d.name.replace('_', " ");
                            let (changed, committed) = ui.slider(d.name, sr, &label, &mut v, d.min, d.max, d.def, BRASS, d.regen);
                            if changed {
                                if d.regen && !committed {
                                    ui.state.players[0].pending_param = Some((i, v));
                                } else {
                                    params.v[i] = v;
                                    ui.state.players[0].pending_param = None;
                                }
                            } else if committed {
                                if let Some((pi, pv)) = ui.state.players[0].pending_param.take() {
                                    params.v[pi] = pv;
                                }
                            }
                        }
                        y += 26.0;
                    }
                    ui.end_scroll(content_h);
                }

                // ---------------- TAB 1: CHARACTER & MOBILITY PRO
                1 => {
                    // as high as it turned out in the last frame
                    static HIGH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                    let high = HIGH.load(std::sync::atomic::Ordering::Relaxed) as f32;
                    let scroll = ui.begin_scroll("character_scroll", body_r, high);
                    let top = body_r.y - scroll;
                    let mut y = top;
                    let w = body_r.w - if high > body_r.h { 8.0 } else { 0.0 };

                    // Quiet summary & active Mobility Pro clip line
                    let elev = if info.walking { info.ground_y } else { info.alt };
                    let summary = format!("{}  ·  {:.0} m  ·  {:.0} fps  ·  {}/{} clips", info.ragdoll_state, elev, info.fps, info.mob_cov.0, info.mob_cov.1);
                    ui.text(body_r.x + 2.0, y, 11.5, false, &summary, INK_MUTED);
                    y += 18.0;
                    let clip_lbl = info.clip_name.strip_prefix("MOB1_").unwrap_or(info.clip_name);
                    ui.text(body_r.x + 2.0, y, 11.0, false, clip_lbl, BRASS);
                    y += 20.0;
                    ui.rect(Rect::new(body_r.x, y, w, 1.0), 0.0, RULE);
                    y += 12.0;

                    let mut walk_mode = info.walking;
                    if ui.toggle("c_mode", Rect::new(body_r.x, y, w, 26.0), "On Foot, else Flying  (F4)", &mut walk_mode, BRASS) {
                        act.toggle_mode = true;
                    }
                    y += 28.0;
                    let mut above = info.above;
                    if ui.toggle("c_above", Rect::new(body_r.x, y, w, 26.0), "Seen from Above, else over the Shoulder", &mut above, BRASS) {
                        act.toggle_above = true;
                    }
                    y += 28.0;
                    let mut slow = info.slow;
                    if ui.toggle("c_slow", Rect::new(body_r.x, y, w, 26.0), "Walk Pace, else Jog  (X / R3)", &mut slow, BRASS) {
                        act.toggle_walk = true;
                    }
                    y += 28.0;
                    let mut strafe = info.strafe;
                    if ui.toggle("c_strafe", Rect::new(body_r.x, y, w, 26.0), "Strafe Facing  (Hold LB)", &mut strafe, BRASS) {
                        act.toggle_strafe = true;
                    }
                    y += 28.0;
                    let mut rag = info.ragdoll_on;
                    if ui.toggle("c_rag", Rect::new(body_r.x, y, w, 26.0), "Interactive Ragdoll  (T)", &mut rag, BRASS) {
                        act.toggle_ragdoll = true;
                    }
                    y += 28.0;
                    let mut doll = info.doll;
                    if ui.toggle("c_doll", Rect::new(body_r.x, y, w, 26.0), "Mannequin Proxy  (B)", &mut doll, BRASS) {
                        act.toggle_doll = true;
                    }
                    y += 28.0;
                    let mut stats = ui.state.players[0].show_stats;
                    if ui.toggle("c_stats", Rect::new(body_r.x, y, w, 26.0), "Show HUD Telemetry", &mut stats, BRASS) {
                        ui.state.players[0].show_stats = stats;
                    }
                    y += 28.0;
                    let mut anim = ui.state.players[0].show_anim;
                    if ui.toggle("c_anim", Rect::new(body_r.x, y, w, 26.0), "Animation Overlay  (F3)", &mut anim, BRASS) {
                        ui.state.players[0].show_anim = anim;
                    }
                    y += 34.0;

                    let tw = (w - 12.0) / 3.0;
                    if ui.button("c_hop", Rect::new(body_r.x, y, tw, 26.0), "Hop (H)", BRASS, false) {
                        act.trigger_hop = true;
                    }
                    if ui.button("c_emote", Rect::new(body_r.x + tw + 6.0, y, tw, 26.0), "Emote (J)", BRASS, false) {
                        act.trigger_emote = true;
                    }
                    if ui.button("c_death", Rect::new(body_r.x + (tw + 6.0) * 2.0, y, tw, 26.0), "Fall (K)", TERRACOTTA, false) {
                        act.trigger_death = true;
                    }
                    y += 36.0;

                    ui.rect(Rect::new(body_r.x, y, w, 1.0), 0.0, RULE);
                    y += 12.0;
                    ui.text(body_r.x + 2.0, y, 11.0, true, "IMPULSE & RECOVERY", INK_MUTED);
                    y += 20.0;

                    let mut force = ui.state.players[0].shove_force;
                    let (ch, _) = ui.slider("shove_n", Rect::new(body_r.x, y, w, 24.0), "Shove Force (N)", &mut force, 180.0, 1400.0, 480.0, BRASS, false);
                    if ch {
                        ui.state.players[0].shove_force = force;
                    }
                    y += 30.0;

                    let hw = (w - 8.0) * 0.5;
                    if ui.button("c_shove", Rect::new(body_r.x, y, hw, 26.0), "Be shoved  (N)", BRASS, true) {
                        act.shove_n = Some(force);
                    }
                    if ui.button("c_knock", Rect::new(body_r.x + hw + 8.0, y, hw, 26.0), "Knocked down  (U)", TERRACOTTA, false) {
                        act.shove_n = Some(1150.0);
                    }
                    y += 32.0;
                    if ui.button("c_reset", Rect::new(body_r.x, y, w, 26.0), "Reset Character on Terrain  (R)", BRASS, false) {
                        act.reset_player = true;
                    }
                    y += 32.0;

                    ui.rect(Rect::new(body_r.x, y, w, 1.0), 0.0, RULE);
                    y += 10.0;
                    ui.text(body_r.x + 2.0, y, 11.0, true, "NPC CROWD", INK_MUTED);
                    let (ns_w, _) = ui.measure(11.0, false, info.npc_summary);
                    ui.text(body_r.x + w - ns_w - 2.0, y, 11.0, false, info.npc_summary, if info.npc_count > 0 { MOSS } else { INK_DIM });
                    y += 18.0;
                    if ui.button("c_npc_spawn1", Rect::new(body_r.x, y, hw, 24.0), "+1 NPC  (P)", BRASS, true) {
                        act.spawn_npcs = 1;
                    }
                    if ui.button("c_npc_spawn10", Rect::new(body_r.x + hw + 8.0, y, hw, 24.0), "+10  (Shift+P)", BRASS, false) {
                        act.spawn_npcs = 10;
                    }
                    y += 28.0;
                    if ui.button("c_npc_fill100", Rect::new(body_r.x, y, hw, 24.0), "Fill 100 Crowd", MOSS, false) {
                        act.spawn_npcs = 100;
                    }
                    if ui.button("c_npc_clear", Rect::new(body_r.x + hw + 8.0, y, hw, 24.0), "Clear All  (O)", TERRACOTTA, false) {
                        act.clear_npcs = true;
                    }
                    y += 28.0;
                    let mut wander = info.npc_wander;
                    if ui.toggle("c_npc_wander", Rect::new(body_r.x, y, w, 24.0), "NPCs Wander Around", &mut wander, MOSS) {
                        act.toggle_npc_wander = true;
                    }
                    y += 28.0;
                    let mut on = info.folk_on;
                    if ui.toggle("c_folk", Rect::new(body_r.x, y, w, 24.0), "People of the Towns", &mut on, MOSS) {
                        act.folk = Some(on);
                    }
                    y += 28.0;
                    let mut on = info.sun_goes;
                    if ui.toggle("c_sun", Rect::new(body_r.x, y, w, 24.0), "The Sun Goes with the Hour", &mut on, MOSS) {
                        act.sun_goes = Some(on);
                    }
                    y += 28.0;
                    let mut h = info.hour;
                    if ui.slider("c_hour", Rect::new(body_r.x, y, w, 34.0), "Hour of the day", &mut h, 0.0, 23.99, 8.2, MOSS, false).0 {
                        act.hour = Some(h);
                    }
                    y += 40.0;

                    ui.rect(Rect::new(body_r.x, y, w, 1.0), 0.0, RULE);
                    y += 10.0;
                    ui.text(body_r.x + 2.0, y, 11.0, true, "BIRD FLOCKS", INK_MUTED);
                    let (fs_w, _) = ui.measure(11.0, false, info.flock_summary);
                    ui.text(body_r.x + w - fs_w - 2.0, y, 11.0, false, info.flock_summary, INK_DIM);
                    y += 18.0;
                    if ui.button("c_flock_kind", Rect::new(body_r.x, y, w, 24.0), &format!("Kind: {}", info.flock_kind), BRASS, false) {
                        act.next_flock_kind = true;
                    }
                    y += 28.0;
                    if ui.button("c_flock_1", Rect::new(body_r.x, y, hw, 24.0), "+1 Flock  (L)", BRASS, true) {
                        act.spawn_flock = Some(0);
                    }
                    if ui.button("c_flock_big", Rect::new(body_r.x + hw + 8.0, y, hw, 24.0), "+5,000 Birds  (Shift+L)", BRASS, false) {
                        act.spawn_flock = Some(5000);
                    }
                    y += 28.0;
                    if ui.button("c_flock_huge", Rect::new(body_r.x, y, hw, 24.0), "+25,000 Birds", MOSS, false) {
                        act.spawn_flock = Some(25000);
                    }
                    if ui.button("c_flock_clear", Rect::new(body_r.x + hw + 8.0, y, hw, 24.0), "Clear Flocks", TERRACOTTA, false) {
                        act.clear_flocks = true;
                    }
                    y += 28.0;
                    let mut on = info.flocks_wild;
                    if ui.toggle("c_flock_wild", Rect::new(body_r.x, y, w, 24.0), "Wild Flocks Come and Go", &mut on, MOSS) {
                        act.toggle_flocks = true;
                    }
                    y += 28.0;

                    ui.rect(Rect::new(body_r.x, y, w, 1.0), 0.0, RULE);
                    y += 10.0;
                    ui.text(body_r.x + 2.0, y, 11.0, true, "ANIMALS", INK_MUTED);
                    let (bs_w, _) = ui.measure(11.0, false, info.beast_summary);
                    ui.text(body_r.x + w - bs_w - 2.0, y, 11.0, false, info.beast_summary, INK_DIM);
                    y += 18.0;
                    if ui.button("c_beast_kind", Rect::new(body_r.x, y, w - 38.0, 24.0), &format!("Kind: {}", info.beast_kind), BRASS, false) {
                        act.next_beast_kind = 1;
                    }
                    if ui.button("c_beast_back", Rect::new(body_r.x + w - 32.0, y, 32.0, 24.0), "<", BRASS, false) {
                        act.next_beast_kind = -1;
                    }
                    y += 28.0;
                    if ui.button("c_beast_1", Rect::new(body_r.x, y, hw, 24.0), "+1 Herd", BRASS, true) {
                        act.spawn_beasts = true;
                    }
                    if ui.button("c_beast_clear", Rect::new(body_r.x + hw + 8.0, y, hw, 24.0), "Clear Animals", TERRACOTTA, false) {
                        act.clear_beasts = true;
                    }
                    y += 28.0;
                    let mut on = info.beasts_on;
                    if ui.toggle("c_beast_wild", Rect::new(body_r.x, y, w, 24.0), "Animals", &mut on, MOSS) {
                        act.toggle_beasts = true;
                    }
                    y += 28.0;

                    ui.rect(Rect::new(body_r.x, y, w, 1.0), 0.0, RULE);
                    y += 10.0;
                    ui.text(body_r.x + 2.0, y, 11.0, true, "CONTROLS", INK_MUTED);
                    y += 18.0;
                    for (k, d) in [
                        ("F1  ·  F3  ·  F4", "This menu · Animation · Fly"),
                        ("H  ·  J  ·  K", "Hop · Emote · Fall"),
                        ("N  ·  U  ·  T", "Shoved · Knocked down · Ragdoll"),
                        ("P  ·  Shift+P  ·  O", "1 person · 10 · Clear them"),
                        ("L  ·  Shift+L", "Bird flock · 5,000 birds"),
                        ("Arrow keys  ·  F2", "Sun · Splitscreen"),
                        ("F5  ·  F9  ·  F8", "Sliders: save · load · reset"),
                        ("F10", "FSR or the engine's own upscaling"),
                    ] {
                        ui.text(body_r.x + 2.0, y, 11.0, false, k, INK);
                        let (dw2, _) = ui.measure(11.0, false, d);
                        ui.text(body_r.x + w - dw2 - 2.0, y, 11.0, false, d, INK_MUTED);
                        y += 16.5;
                    }
                    HIGH.store((y - top + 8.0) as u32, std::sync::atomic::Ordering::Relaxed);
                    ui.end_scroll(high);
                }

                // ---------------- TAB 3: TIMING (frame times and where they go)
                3 => {
                    let half = (body_r.w - 8.0) * 0.5;
                    if ui.button("t_measure", Rect::new(body_r.x, body_r.y, half, 26.0), "Ground cost  (30 s)", BRASS, false) {
                        act.measure = true;
                    }
                    if ui.button("t_write", Rect::new(body_r.x + half + 8.0, body_r.y, half, 26.0), "Write to a file", BRASS, false) {
                        act.write_timing = true;
                    }
                    draw_timing_tab(ui, Rect::new(body_r.x, body_r.y + 34.0, body_r.w, body_r.h - 34.0));
                }

                // ---------------- TAB 2: CONTROLLERS & 2P SPLITSCREEN
                _ => {
                    let mut y = body_r.y;
                    let w = body_r.w;

                    ui.text(body_r.x + 2.0, y, 11.0, true, "SPLITSCREEN  (UP TO 2 PLAYERS)", INK_MUTED);
                    y += 22.0;

                    let layout = ui.state.split.name();
                    ui.text(body_r.x + 2.0, y, 12.5, true, layout, INK);
                    y += 20.0;
                    ui.text(body_r.x + 2.0, y, 11.0, false, "MENU on the second controller joins and leaves. F2: the other way to split", INK_MUTED);
                    y += 24.0;

                    ui.rect(Rect::new(body_r.x, y, w, 1.0), 0.0, RULE);
                    y += 14.0;
                    ui.text(body_r.x + 2.0, y, 11.0, true, "CONNECTED CONTROLLERS", INK_MUTED);
                    y += 24.0;

                    for slot in 0..MAX_PADS {
                        let pad = ui.pads.pads[slot];
                        let pcol = PLAYER_COLORS[slot];
                        let card_h = if pad.connected { 112.0 } else { 42.0 };
                        let cr = Rect::new(body_r.x, y, w, card_h);
                        ui.rect_grad(cr, 2.0, rgba(255, 250, 240, 0.025), rgba(255, 250, 240, 0.025), 1.0, RULE, 0.0);
                        ui.rect(Rect::new(cr.x, cr.y, 2.0, cr.h), 0.0, if pad.connected { pcol } else { INK_DIM });

                        let title = format!("Player {}  —  {}", slot + 1, if pad.connected { "XInput Controller" } else { "Not Connected" });
                        ui.text(cr.x + 12.0, cr.y + 12.0, 12.5, pad.connected, &title, if pad.connected { INK } else { INK_MUTED });

                        if pad.connected {
                            if ui.button(&format!("rumble_{slot}"), Rect::new(cr.x + cr.w - 86.0, cr.y + 8.0, 76.0, 24.0), "Rumble", pcol, false) {
                                act.rumble_slot = Some((slot, 0.45, 0.70, 0.22));
                            }
                            ui.stick_viz(Rect::new(cr.x + 14.0, cr.y + 42.0, 46.0, 46.0), pad.lx, pad.ly, "LS", pcol);
                            ui.stick_viz(Rect::new(cr.x + 76.0, cr.y + 42.0, 46.0, 46.0), pad.rx, pad.ry, "RS", pcol);

                            let tx = cr.x + 142.0;
                            let tw = (cr.w - 154.0).max(60.0);
                            for (ti, (lbl, val)) in [("LT", pad.lt), ("RT", pad.rt)].iter().enumerate() {
                                let ty = cr.y + 46.0 + ti as f32 * 20.0;
                                ui.text(tx, ty, 11.0, false, lbl, INK_MUTED);
                                ui.rect(Rect::new(tx + 24.0, ty + 6.0, tw - 24.0, 2.0), 0.0, RULE);
                                if *val > 0.01 {
                                    ui.rect(Rect::new(tx + 24.0, ty + 6.0, (tw - 24.0) * val.clamp(0.0, 1.0), 2.0), 0.0, pcol);
                                }
                            }
                            let btns = [("A", BTN_A), ("B", BTN_B), ("X", BTN_X), ("Y", BTN_Y), ("LB", BTN_LB), ("RB", BTN_RB)];
                            let mut bx = tx;
                            let by = cr.y + 86.0;
                            for (lbl, mask) in btns {
                                let dn = pad.down(mask);
                                ui.text(bx, by, 11.0, dn, lbl, if dn { pcol } else { INK_DIM });
                                bx += if lbl.len() > 1 { 26.0 } else { 18.0 };
                            }
                        }
                        y += card_h + 10.0;
                    }
                }
            }
        });
    }

    // 4) Quiet bottom-left notification lines
    ui.scope_viewport(0, screen, |ui| {
        ui.draw_toasts();
    });

    act
}
