// Immediate-mode custom UI framework + Flexbox/Anchor/Scroll layout + Multi-Controller Focus Graph + Splitscreen Viewports.
// Renders exclusively through `ui_gpu::UiRenderer` (single instanced GPU SDF draw pass + Kawase frosted glass).

use crate::gamepad::{Gamepads, MAX_PADS};
use crate::ui_gpu::{FxBuildHasher, UiQuad, UiRenderer};
use std::collections::{HashMap, HashSet};

pub const PLAYER_COLORS: [[f32; 4]; MAX_PADS] = [
    [0.78, 0.66, 0.42, 1.0], // P1 Weathered Brass
    [0.55, 0.66, 0.56, 1.0], // P2 Forest Sage
];

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> [f32; 4] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a]
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t), lerp(a[3], b[3], t)]
}

pub fn hash_id(scope: u64, label: &str) -> u64 {
    let mut h = scope ^ 0xcbf29ce484222325u64;
    for b in label.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }
    pub fn arr(self) -> [f32; 4] {
        [self.x, self.y, self.w, self.h]
    }
    pub fn clip_arr(self) -> [f32; 4] {
        [self.x, self.y, self.x + self.w, self.y + self.h]
    }
    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && py >= self.y && px <= self.x + self.w && py <= self.y + self.h
    }
    pub fn center(self) -> (f32, f32) {
        (self.x + self.w * 0.5, self.y + self.h * 0.5)
    }
    pub fn inset(self, p: f32) -> Self {
        Rect::new(self.x + p, self.y + p, (self.w - p * 2.0).max(0.0), (self.h - p * 2.0).max(0.0))
    }
    pub fn intersect(self, o: Rect) -> Rect {
        let x0 = self.x.max(o.x);
        let y0 = self.y.max(o.y);
        let x1 = (self.x + self.w).min(o.x + o.w);
        let y1 = (self.y + self.h).min(o.y + o.h);
        Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
    }
    pub fn lerp(self, o: Rect, t: f32) -> Rect {
        Rect::new(lerp(self.x, o.x, t), lerp(self.y, o.y, t), lerp(self.w, o.w, t), lerp(self.h, o.h, t))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SplitLayout {
    #[default]
    Single,
    SplitV2, // 2-player Left / Right
    SplitH2, // 2-player Top / Bottom
}

impl SplitLayout {
    pub fn name(self) -> &'static str {
        match self {
            SplitLayout::Single => "1P Full",
            SplitLayout::SplitV2 => "2P Vertical",
            SplitLayout::SplitH2 => "2P Horizontal",
        }
    }

    // the part of the window that is this player's
    pub fn part(self, who: usize, w: f32, h: f32) -> Rect {
        let (l, n) = self.viewports(w, h);
        l[..n].iter().find(|v| v.0 == who).unwrap_or(&l[0]).1
    }

    /// Returns `([(player_index, viewport_rect); 2], count)` for active splitscreen panes without heap allocation.
    pub fn viewports(self, w: f32, h: f32) -> ([(usize, Rect); 2], usize) {
        let g = 2.0; // crisp 2px divider gap
        match self {
            SplitLayout::Single => ([(0, Rect::new(0.0, 0.0, w, h)), (0, Rect::default())], 1),
            SplitLayout::SplitV2 => {
                let hw = (w - g) * 0.5;
                ([(0, Rect::new(0.0, 0.0, hw, h)), (1, Rect::new(hw + g, 0.0, hw, h))], 2)
            }
            SplitLayout::SplitH2 => {
                let hh = (h - g) * 0.5;
                ([(0, Rect::new(0.0, 0.0, w, hh)), (1, Rect::new(0.0, hh + g, w, hh))], 2)
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum InputMode {
    #[default]
    Kbm,
    Gamepad,
}

#[derive(Clone, Copy, Default)]
pub struct UiInput {
    pub mouse: (f32, f32),
    pub mouse_down: bool,
    pub mouse_pressed: bool,
    pub mouse_released: bool,
    pub right_pressed: bool,
    pub wheel_y: f32,
    pub dt: f32,
    pub now: f32,
    pub grabbed: bool,
}

#[derive(Clone)]
pub struct Toast {
    pub who: usize, // in whose part of the window
    pub text: String,
    pub accent: [f32; 4],
    pub created: f32,
    pub ttl: f32,
}

#[derive(Clone, Copy)]
struct FocusNode {
    id: u64,
    rect: Rect,
    clip: Rect,
    scroll_id: Option<u64>,
    is_slider: bool,
}

pub struct PlayerUiState {
    pub input_mode: InputMode,
    pub drawer_open: bool,
    pub drawer_anim: f32,
    pub tab: usize,
    pub tab_anim: f32,
    pub focused: Option<u64>,
    pub focus_rect: Rect,
    pub focus_vis: f32,
    pub drag_id: Option<u64>,
    pub scrolls: HashMap<u64, f32, FxBuildHasher>,
    pub scroll_targets: HashMap<u64, f32, FxBuildHasher>,
    pub folded: HashSet<&'static str>,
    pub pending_param: Option<(usize, f32)>,
    pub shove_force: f32,
    pub show_stats: bool,
    pub show_anim: bool, // which animation plays, and why
    pub show_timing: bool, // frame times in a corner while playing
    pub bag: crate::ui_bag::BagUi,
}

impl Default for PlayerUiState {
    fn default() -> Self {
        PlayerUiState {
            input_mode: InputMode::Kbm,
            drawer_open: false,
            drawer_anim: 0.0,
            tab: 0,
            tab_anim: 0.0,
            focused: None,
            focus_rect: Rect::default(),
            focus_vis: 0.0,
            drag_id: None,
            scrolls: HashMap::with_hasher(FxBuildHasher),
            scroll_targets: HashMap::with_hasher(FxBuildHasher),
            folded: HashSet::new(),
            pending_param: None,
            shove_force: 480.0,
            show_stats: false,
            show_anim: false,
            show_timing: false,
            bag: Default::default(),
        }
    }
}

pub struct UiState {
    pub split: SplitLayout,
    pub players: [PlayerUiState; MAX_PADS],
    pub anims: HashMap<u64, f32, FxBuildHasher>,
    pub toasts: Vec<Toast>,
    pub pointer_over_ui: bool,
    pub timing: crate::timing::Timing,
    pub mouse_used_this_frame: bool,
    quads_pool: Vec<UiQuad>,
    clip_pool: Vec<Rect>,
    scope_pool: Vec<u64>,
    focus_pool: [Vec<FocusNode>; MAX_PADS],
}

impl UiState {
    pub fn new() -> Self {
        UiState {
            split: SplitLayout::Single,
            players: std::array::from_fn(|_| PlayerUiState::default()),
            anims: HashMap::with_hasher(FxBuildHasher),
            toasts: Vec::new(),
            pointer_over_ui: false,
            timing: Default::default(),
            mouse_used_this_frame: false,
            quads_pool: Vec::with_capacity(512),
            clip_pool: Vec::with_capacity(16),
            scope_pool: Vec::with_capacity(8),
            focus_pool: std::array::from_fn(|_| Vec::new()),
        }
    }

    pub fn recycle_quads(&mut self, mut quads: Vec<UiQuad>) {
        quads.clear();
        self.quads_pool = quads;
    }

    pub fn toast(&mut self, text: impl Into<String>, accent: [f32; 4], now: f32) {
        self.toast_to(0, text, accent, now);
    }
    pub fn toast_to(&mut self, who: usize, text: impl Into<String>, accent: [f32; 4], now: f32) {
        let text = text.into();
        // long ones stay long enough to be read: why something could not be saved, say
        let ttl = (text.chars().count() as f32 * 0.07).clamp(2.6, 8.0);
        self.toasts.push(Toast { who, text, accent, created: now, ttl });
        if self.toasts.iter().filter(|t| t.who == who).count() > 4 {
            let first = self.toasts.iter().position(|t| t.who == who).unwrap();
            self.toasts.remove(first);
        }
    }

    pub fn any_drawer_open(&self) -> bool {
        self.players[0].drawer_open
    }

    pub fn anim(&mut self, id: u64, target: f32, speed: f32, dt: f32) -> f32 {
        let e = self.anims.entry(id).or_insert(target);
        if (target - *e).abs() <= 1e-4 {
            *e = target;
            return target;
        }
        *e += (target - *e) * (1.0 - (-dt * speed).exp());
        *e
    }
}

pub struct UiCtx<'a> {
    pub state: &'a mut UiState,
    pub gpu: &'a mut UiRenderer,
    pub pads: &'a Gamepads,
    pub input: UiInput,
    pub screen: Rect,
    pub quads: Vec<UiQuad>,
    pub need_blur: bool,
    // Scoped state
    player: usize,
    viewport: Rect,
    clip_stack: Vec<Rect>,
    scope_stack: Vec<u64>,
    active_scroll: Option<(u64, Rect)>,
    focusables: [Vec<FocusNode>; MAX_PADS],
}

impl<'a> UiCtx<'a> {
    pub fn begin(state: &'a mut UiState, gpu: &'a mut UiRenderer, pads: &'a Gamepads, input: UiInput, w: f32, h: f32) -> Self {
        state.pointer_over_ui = false;
        state.mouse_used_this_frame = false;
        state.toasts.retain(|t| input.now - t.created < t.ttl + 0.35);

        let k18 = 1.0 - (-input.dt * 18.0).exp();
        let k20 = 1.0 - (-input.dt * 20.0).exp();
        // Update smooth animations & detect KBM vs Gamepad mode per player
        for i in 0..MAX_PADS {
            let p = &mut state.players[i];
            if pads.pads[i].active_this_frame {
                p.input_mode = InputMode::Gamepad;
            }
            if i == 0 && (input.mouse_pressed || input.wheel_y.abs() > 0.01) && !input.grabbed {
                p.input_mode = InputMode::Kbm;
            }
            let target_drawer = if p.drawer_open { 1.0 } else { 0.0 };
            if (target_drawer - p.drawer_anim).abs() <= 1e-4 {
                p.drawer_anim = target_drawer;
            } else {
                p.drawer_anim += (target_drawer - p.drawer_anim) * k18;
            }
            let target_tab = p.tab as f32;
            if (target_tab - p.tab_anim).abs() <= 1e-4 {
                p.tab_anim = target_tab;
            } else {
                p.tab_anim += (target_tab - p.tab_anim) * k20;
            }
            let target_vis = if p.drawer_open && p.input_mode == InputMode::Gamepad && p.focused.is_some() { 1.0 } else { 0.0 };
            if (target_vis - p.focus_vis).abs() <= 1e-4 {
                p.focus_vis = target_vis;
            } else {
                p.focus_vis += (target_vis - p.focus_vis) * k18;
            }
            if !p.drawer_open || input.mouse_released {
                p.drag_id = None;
            }
        }

        let screen = Rect::new(0.0, 0.0, w, h);
        let mut quads = std::mem::take(&mut state.quads_pool);
        quads.clear();
        let mut clip_stack = std::mem::take(&mut state.clip_pool);
        clip_stack.clear();
        clip_stack.push(screen);
        let mut scope_stack = std::mem::take(&mut state.scope_pool);
        scope_stack.clear();
        scope_stack.push(0x9e3779b97f4a7c15);
        let mut focusables = std::mem::take(&mut state.focus_pool);
        for v in &mut focusables {
            v.clear();
        }
        UiCtx {
            state,
            gpu,
            pads,
            input,
            screen,
            quads,
            need_blur: false,
            player: 0,
            viewport: screen,
            clip_stack,
            scope_stack,
            active_scroll: None,
            focusables,
        }
    }

    pub fn finish(mut self) -> (Vec<UiQuad>, bool) {
        // Resolve controller focus navigation strictly when the player's menu is open
        let dt = self.input.dt;
        for p_idx in 0..MAX_PADS {
            let nodes = &self.focusables[p_idx];
            if nodes.is_empty() || !self.state.players[p_idx].drawer_open {
                self.state.players[p_idx].focused = None;
                continue;
            }
            let nav = self.pads.pads[p_idx].nav;
            let p = &mut self.state.players[p_idx];

            // Ensure focused ID exists in current focus graph
            let mut cur_i = p.focused.and_then(|id| nodes.iter().position(|n| n.id == id));
            if cur_i.is_none() && (p.input_mode == InputMode::Gamepad || nav.up || nav.down || nav.left || nav.right) {
                cur_i = Some(0);
                p.focused = Some(nodes[0].id);
                p.focus_rect = nodes[0].rect;
            }

            if let Some(ci) = cur_i {
                let cur = nodes[ci];
                let mut moved_to: Option<usize> = None;
                if nav.down {
                    moved_to = Some((ci + 1) % nodes.len());
                } else if nav.up {
                    moved_to = Some((ci + nodes.len() - 1) % nodes.len());
                } else if !cur.is_slider && (nav.left || nav.right) {
                    let dir = if nav.right { 1.0 } else { -1.0 };
                    let (cx, cy) = cur.rect.center();
                    moved_to = nodes
                        .iter()
                        .enumerate()
                        .filter(|&(i, n)| {
                            let (nx, ny) = n.rect.center();
                            i != ci && (nx - cx) * dir > 4.0 && (ny - cy).abs() < 36.0
                        })
                        .min_by(|(_, a), (_, b)| {
                            let da = (a.rect.center().0 - cx).abs();
                            let db = (b.rect.center().0 - cx).abs();
                            da.total_cmp(&db)
                        })
                        .map(|(i, _)| i);
                }
                if let Some(ni) = moved_to {
                    cur_i = Some(ni);
                    p.focused = Some(nodes[ni].id);
                    p.input_mode = InputMode::Gamepad;
                    if let Some(sid) = nodes[ni].scroll_id {
                        let r = nodes[ni].rect;
                        let c = nodes[ni].clip;
                        let target = p.scroll_targets.entry(sid).or_insert(0.0);
                        if r.y < c.y + 8.0 {
                            *target = (*target - (c.y + 8.0 - r.y)).max(0.0);
                        } else if r.y + r.h > c.y + c.h - 8.0 {
                            *target += r.y + r.h - (c.y + c.h - 8.0);
                        }
                    }
                }
            }

            // Crisp architectural 1px hairline focus frame (no glowing neon halo)
            if let Some(ci) = cur_i {
                let node = nodes[ci];
                if p.focus_rect.w <= 1.0
                    || ((p.focus_rect.x - node.rect.x).abs() <= 0.1
                        && (p.focus_rect.y - node.rect.y).abs() <= 0.1
                        && (p.focus_rect.w - node.rect.w).abs() <= 0.1
                        && (p.focus_rect.h - node.rect.h).abs() <= 0.1)
                {
                    p.focus_rect = node.rect;
                } else {
                    let k = 1.0 - (-dt * 26.0).exp();
                    p.focus_rect = p.focus_rect.lerp(node.rect, k);
                }
                if p.focus_vis > 0.02 {
                    let mut col = PLAYER_COLORS[p_idx];
                    col[3] = 0.85 * p.focus_vis;
                    let fr = p.focus_rect;
                    self.quads.push(UiQuad {
                        rect: fr.arr(),
                        clip: node.clip.clip_arr(),
                        radii: [2.0; 4],
                        col0: [col[0], col[1], col[2], 0.07 * p.focus_vis],
                        col1: [col[0], col[1], col[2], 0.04 * p.focus_vis],
                        border_col: col,
                        uv: [0.0; 4],
                        params: [1.0, 0.0, 0.0, 0.0],
                    });
                    // Left hairline tick
                    self.quads.push(UiQuad::box_rect([fr.x, fr.y + 3.0, 2.0, (fr.h - 6.0).max(2.0)], node.clip.clip_arr(), 0.0, col));
                }
            }
        }

        self.clip_stack.clear();
        self.state.clip_pool = self.clip_stack;
        self.scope_stack.clear();
        self.state.scope_pool = self.scope_stack;
        for v in &mut self.focusables {
            v.clear();
        }
        self.state.focus_pool = self.focusables;
        (self.quads, self.need_blur)
    }

    pub fn player(&self) -> usize {
        self.player
    }

    pub fn accent(&self) -> [f32; 4] {
        PLAYER_COLORS[self.player % MAX_PADS]
    }

    pub fn viewport(&self) -> Rect {
        self.viewport
    }

    pub fn clip(&self) -> Rect {
        *self.clip_stack.last().unwrap_or(&self.screen)
    }

    pub fn push_clip(&mut self, r: Rect) {
        let c = self.clip().intersect(r);
        self.clip_stack.push(c);
    }

    pub fn pop_clip(&mut self) {
        if self.clip_stack.len() > 1 {
            self.clip_stack.pop();
        }
    }

    pub fn scope_viewport(&mut self, player: usize, vp: Rect, f: impl FnOnce(&mut Self)) {
        let prev_p = self.player;
        let prev_vp = self.viewport;
        let prev_sc = *self.scope_stack.last().unwrap();
        self.player = player.min(MAX_PADS - 1);
        self.viewport = vp;
        self.scope_stack.push(prev_sc.wrapping_mul(0x9e3779b97f4a7c15).wrapping_add(player as u64 + 1));
        self.push_clip(vp);
        f(self);
        self.pop_clip();
        self.scope_stack.pop();
        self.player = prev_p;
        self.viewport = prev_vp;
    }

    pub fn id(&self, label: &str) -> u64 {
        hash_id(*self.scope_stack.last().unwrap(), label)
    }

    fn pointer_in(&self, r: Rect) -> bool {
        !self.input.grabbed
            && self.state.players[self.player].drawer_open
            && self.player == 0
            && self.clip().contains(self.input.mouse.0, self.input.mouse.1)
            && r.contains(self.input.mouse.0, self.input.mouse.1)
    }

    pub fn capture_area(&mut self, r: Rect) {
        if !self.input.grabbed && self.state.players[self.player].drawer_open && self.clip().contains(self.input.mouse.0, self.input.mouse.1) && r.contains(self.input.mouse.0, self.input.mouse.1) {
            self.state.pointer_over_ui = true;
        }
    }

    fn register_focus(&mut self, id: u64, rect: Rect, is_slider: bool) -> bool {
        if !self.state.players[self.player].drawer_open {
            return false;
        }
        let clip = self.clip();
        let scroll_id = self.active_scroll.map(|s| s.0);
        self.focusables[self.player].push(FocusNode { id, rect, clip, scroll_id, is_slider });
        self.state.players[self.player].focused == Some(id) && self.state.players[self.player].input_mode == InputMode::Gamepad
    }

    // ---------------------------------------------------------------- Primitives
    pub fn rect(&mut self, r: Rect, radius: f32, col: [f32; 4]) {
        self.quads.push(UiQuad::box_rect(r.arr(), self.clip().clip_arr(), radius, col));
    }

    pub fn rect_grad(&mut self, r: Rect, radius: f32, col0: [f32; 4], col1: [f32; 4], border_w: f32, border_col: [f32; 4], shadow: f32) {
        self.quads.push(UiQuad {
            rect: r.arr(),
            clip: self.clip().clip_arr(),
            radii: [radius; 4],
            col0,
            col1,
            border_col,
            uv: [0.0; 4],
            params: [border_w, shadow, 0.0, 0.0],
        });
    }

    pub fn glass_panel(&mut self, r: Rect, radius: f32, shadow: f32) {
        self.need_blur = true;
        self.capture_area(r);
        self.quads.push(UiQuad {
            rect: r.arr(),
            clip: self.clip().clip_arr(),
            radii: [radius; 4],
            col0: rgba(15, 16, 17, 0.90),
            col1: rgba(11, 12, 13, 0.93),
            border_col: rgba(235, 228, 215, 0.13),
            uv: [0.0; 4],
            params: [1.0, shadow, 0.85, 0.0],
        });
    }

    pub fn glass_pill(&mut self, r: Rect, tint: [f32; 4], border: [f32; 4], shadow: f32) {
        self.need_blur = true;
        self.capture_area(r);
        self.quads.push(UiQuad {
            rect: r.arr(),
            clip: self.clip().clip_arr(),
            radii: [2.0; 4],
            col0: tint,
            col1: tint,
            border_col: border,
            uv: [0.0; 4],
            params: [1.0, shadow, 0.70, 0.0],
        });
    }

    pub fn radial_arc(&mut self, r: Rect, start_rad: f32, sweep_rad: f32, thick: f32, col0: [f32; 4], col1: [f32; 4]) {
        self.quads.push(UiQuad {
            rect: r.arr(),
            clip: self.clip().clip_arr(),
            radii: [0.0; 4],
            col0,
            col1,
            border_col: [0.0; 4],
            uv: [start_rad, sweep_rad, thick, 0.0],
            params: [0.0, 0.0, 0.0, 2.0],
        });
    }

    pub fn measure(&mut self, px: f32, bold: bool, text: &str) -> (f32, f32) {
        self.gpu.measure_text(text, px, bold)
    }

    pub fn text(&mut self, x: f32, y: f32, px: f32, bold: bool, text: &str, col: [f32; 4]) -> f32 {
        let clip = self.clip().clip_arr();
        self.gpu.push_text(&mut self.quads, x, y, px, bold, text, col, clip)
    }

    /// Clean shadowed text directly over the world viewport (no background box needed).
    pub fn text_shadow(&mut self, x: f32, y: f32, px: f32, bold: bool, text: &str, col: [f32; 4]) -> f32 {
        let clip = self.clip().clip_arr();
        let sh = [0.0, 0.0, 0.0, col[3] * 0.65];
        self.gpu.push_text_shadow(&mut self.quads, x, y, px, bold, text, col, sh, clip)
    }

    // ---------------------------------------------------------------- Widgets
    pub fn button(&mut self, key: &str, r: Rect, label: &str, accent: [f32; 4], primary: bool) -> bool {
        let id = self.id(key);
        let focused = self.register_focus(id, r, false);
        let hovered = self.pointer_in(r);
        let pressed = hovered && self.input.mouse_down;
        let clicked = (hovered && self.input.mouse_pressed) || (focused && self.pads.pads[self.player].nav.confirm);
        if clicked {
            self.state.mouse_used_this_frame = true;
        }
        let h_anim = self.state.anim(id, if hovered || focused { 1.0 } else { 0.0 }, 24.0, self.input.dt);
        let dr = if pressed { r.inset(0.5) } else { r };
        let (bg, bc, tc) = if primary {
            let b0 = [accent[0] * 0.24, accent[1] * 0.24, accent[2] * 0.24, 0.92];
            let b1 = [accent[0] * 0.36, accent[1] * 0.36, accent[2] * 0.36, 0.96];
            (lerp4(b0, b1, h_anim), [accent[0], accent[1], accent[2], 0.55 + 0.35 * h_anim], rgba(242, 238, 230, 0.98))
        } else {
            let b0 = rgba(255, 250, 240, 0.035);
            let b1 = rgba(255, 250, 240, 0.095);
            (lerp4(b0, b1, h_anim), lerp4(rgba(235, 228, 215, 0.13), rgba(235, 228, 215, 0.30), h_anim), lerp4(rgba(218, 213, 204, 0.92), rgba(245, 242, 235, 1.0), h_anim))
        };
        self.rect_grad(dr, 2.0, bg, bg, 1.0, bc, 0.0);
        let (tw, th) = self.measure(12.5, primary, label);
        self.text(dr.x + (dr.w - tw) * 0.5, dr.y + (dr.h - th) * 0.5 + 0.5, 12.5, primary, label, tc);
        clicked
    }

    pub fn toggle(&mut self, key: &str, r: Rect, label: &str, value: &mut bool, accent: [f32; 4]) -> bool {
        let id = self.id(key);
        let focused = self.register_focus(id, r, false);
        let hovered = self.pointer_in(r);
        let toggled = (hovered && self.input.mouse_pressed) || (focused && self.pads.pads[self.player].nav.confirm);
        if toggled {
            *value = !*value;
            self.state.mouse_used_this_frame = true;
        }
        let h_anim = self.state.anim(id ^ 1, if hovered || focused { 1.0 } else { 0.0 }, 24.0, self.input.dt);
        let v_anim = self.state.anim(id ^ 2, if *value { 1.0 } else { 0.0 }, 24.0, self.input.dt);

        if h_anim > 0.01 {
            self.rect(r, 2.0, rgba(255, 250, 240, 0.045 * h_anim));
        }
        self.text(r.x + 8.0, r.y + (r.h - 14.0) * 0.5, 12.5, false, label, lerp4(rgba(198, 194, 186, 0.92), rgba(242, 238, 230, 1.0), h_anim));

        // Clean architectural switch
        let sw = 30.0;
        let sh = 14.0;
        let sx = r.x + r.w - sw - 8.0;
        let sy = r.y + (r.h - sh) * 0.5;
        let track_col = lerp4(rgba(255, 250, 240, 0.08), [accent[0], accent[1], accent[2], 0.35], v_anim);
        let border_col = lerp4(rgba(235, 228, 215, 0.18), [accent[0], accent[1], accent[2], 0.85], v_anim);
        self.rect_grad(Rect::new(sx, sy, sw, sh), 2.0, track_col, track_col, 1.0, border_col, 0.0);
        let kw = 10.0;
        let kx = sx + 2.0 + v_anim * (sw - kw - 4.0);
        let kc = lerp4(rgba(160, 156, 148, 0.90), [accent[0], accent[1], accent[2], 1.0], v_anim);
        self.rect(Rect::new(kx, sy + 2.0, kw, sh - 4.0), 1.0, kc);
        toggled
    }

    pub fn section_header(&mut self, key: &str, r: Rect, title: &str, folded: bool) -> bool {
        let id = self.id(key);
        let focused = self.register_focus(id, r, false);
        let hovered = self.pointer_in(r);
        let clicked = (hovered && self.input.mouse_pressed) || (focused && self.pads.pads[self.player].nav.confirm);
        let h_anim = self.state.anim(id, if hovered || focused { 1.0 } else { 0.0 }, 24.0, self.input.dt);
        if h_anim > 0.01 {
            self.rect(r, 2.0, rgba(255, 250, 240, 0.04 * h_anim));
        }
        let glyph = if folded { "+" } else { "-" };
        let mut up_buf = [0u8; 64];
        let up_owned;
        let up = if title.is_ascii() && title.len() <= up_buf.len() {
            for (dst, &b) in up_buf.iter_mut().zip(title.as_bytes()) {
                *dst = b.to_ascii_uppercase();
            }
            std::str::from_utf8(&up_buf[..title.len()]).unwrap_or(title)
        } else {
            up_owned = title.to_uppercase();
            &up_owned
        };
        self.text(r.x + 6.0, r.y + 4.5, 11.0, true, glyph, rgba(168, 162, 152, 0.85));
        let tw = self.text(r.x + 18.0, r.y + 4.5, 11.0, true, up, lerp4(rgba(168, 162, 152, 0.90), rgba(235, 228, 215, 1.0), h_anim));
        // Subtle editorial horizontal rule to the right of section title
        let rule_x = r.x + 26.0 + tw;
        if rule_x < r.x + r.w - 8.0 {
            self.rect(Rect::new(rule_x, r.y + r.h * 0.5, (r.x + r.w - 6.0 - rule_x).max(0.0), 1.0), 0.0, rgba(235, 228, 215, 0.10));
        }
        clicked
    }

    /// Crisp hairline slider with default tick, right-click/`X` reset, drag & controller smooth scrubbing.
    /// Returns `(changed_now, released_or_committed)`.
    #[allow(clippy::too_many_arguments)]
    pub fn slider(&mut self, key: &str, r: Rect, label: &str, val: &mut f32, min: f32, max: f32, def: f32, accent: [f32; 4], regen: bool) -> (bool, bool) {
        let id = self.id(key);
        let focused = self.register_focus(id, r, true);
        let hovered = self.pointer_in(r);
        let bar_x0 = r.x + 124.0;
        let bar_x1 = r.x + r.w - 52.0;
        let bar_w = (bar_x1 - bar_x0).max(40.0);

        let mut changed = false;
        let mut committed = false;
        let dragging = self.state.players[self.player].drag_id == Some(id);

        if hovered && self.input.right_pressed || (focused && self.pads.pads[self.player].nav.reset) {
            *val = def;
            changed = true;
            committed = true;
            self.state.mouse_used_this_frame = true;
        } else if hovered && self.input.mouse_pressed {
            self.state.players[self.player].drag_id = Some(id);
            let f = ((self.input.mouse.0 - bar_x0) / bar_w).clamp(0.0, 1.0);
            *val = min + f * (max - min);
            changed = true;
            self.state.mouse_used_this_frame = true;
        } else if dragging && self.input.mouse_down {
            let f = ((self.input.mouse.0 - bar_x0) / bar_w).clamp(0.0, 1.0);
            let nv = min + f * (max - min);
            if (nv - *val).abs() > 1e-6 {
                *val = nv;
                changed = true;
            }
            self.state.mouse_used_this_frame = true;
        } else if dragging && self.input.mouse_released {
            committed = true;
        }

        if focused {
            let sc = self.pads.pads[self.player].nav.scrub;
            if sc.abs() > 0.01 {
                let speed = 0.55 * (max - min);
                *val = (*val + sc * speed * self.input.dt).clamp(min, max);
                changed = true;
                committed = true;
            }
        }

        let hot = dragging || hovered || focused;
        let h_anim = self.state.anim(id, if hot { 1.0 } else { 0.0 }, 24.0, self.input.dt);
        if h_anim > 0.01 {
            self.rect(r, 2.0, rgba(255, 250, 240, 0.045 * h_anim));
        }

        let tc = lerp4(rgba(192, 188, 180, 0.90), rgba(242, 238, 230, 1.0), h_anim);
        self.text(r.x + 8.0, r.y + (r.h - 14.0) * 0.5, 12.0, false, label, tc);

        let f = ((*val - min) / (max - min).max(1e-6)).clamp(0.0, 1.0);
        let fd = ((def - min) / (max - min).max(1e-6)).clamp(0.0, 1.0);
        let cy = r.y + r.h * 0.5;
        // 2px hairline track
        self.rect(Rect::new(bar_x0, cy - 1.0, bar_w, 2.0), 0.0, rgba(235, 228, 215, 0.16));

        let fill_col = if regen { rgba(196, 134, 82, 0.95) } else { accent };
        if f > 0.002 {
            self.rect(Rect::new(bar_x0, cy - 1.0, bar_w * f, 2.0), 0.0, fill_col);
        }
        // Subtle default notch
        self.rect(Rect::new(bar_x0 + bar_w * fd - 0.5, cy - 4.0, 1.0, 8.0), 0.0, rgba(235, 228, 215, 0.34));
        // Crisp rectangular marker thumb
        let tw = 3.0 + 1.0 * h_anim;
        let th = 10.0 + 2.0 * h_anim;
        let kx = bar_x0 + bar_w * f;
        let thumb_col = lerp4(rgba(232, 226, 216, 0.95), rgba(255, 252, 245, 1.0), h_anim);
        self.rect(Rect::new(kx - tw * 0.5, cy - th * 0.5, tw, th), 1.0, thumb_col);

        let span = max - min;
        let mut buf = [0u8; 32];
        let len = {
            use std::io::Write;
            let mut cur = std::io::Cursor::new(&mut buf[..]);
            let res = if span >= 200.0 {
                write!(cur, "{:.0}", *val)
            } else if span >= 20.0 {
                write!(cur, "{:.1}", *val)
            } else {
                write!(cur, "{:.2}", *val)
            };
            if res.is_ok() { cur.position() as usize } else { 0 }
        };
        let txt = std::str::from_utf8(&buf[..len]).unwrap_or("");
        self.text(bar_x1 + 8.0, r.y + (r.h - 14.0) * 0.5, 11.5, hot, txt, tc);
        (changed, committed)
    }

    pub fn tab_bar(&mut self, _key: &str, r: Rect, labels: &[&str], active: &mut usize, accent: [f32; 4]) -> bool {
        let mut changed = false;
        if self.state.players[self.player].drawer_open {
            let nav = self.pads.pads[self.player].nav;
            if nav.tab_prev {
                *active = (*active + labels.len() - 1) % labels.len();
                changed = true;
            } else if nav.tab_next {
                *active = (*active + 1) % labels.len();
                changed = true;
            }
        }
        // Hairline bottom divider
        self.rect(Rect::new(r.x, r.y + r.h - 1.0, r.w, 1.0), 0.0, rgba(235, 228, 215, 0.12));
        let n = labels.len().max(1);
        let tw = r.w / n as f32;
        let anim_i = self.state.players[self.player].tab_anim.clamp(0.0, (n - 1) as f32);
        // Clean sliding 2px underline indicator
        self.rect(Rect::new(r.x + anim_i * tw + 6.0, r.y + r.h - 2.0, tw - 12.0, 2.0), 0.0, accent);
        for (i, &lbl) in labels.iter().enumerate() {
            let tr = Rect::new(r.x + i as f32 * tw, r.y, tw, r.h);
            let hovered = self.pointer_in(tr);
            if hovered && self.input.mouse_pressed {
                *active = i;
                changed = true;
                self.state.mouse_used_this_frame = true;
            }
            let (mw, mh) = self.measure(12.0, *active == i, lbl);
            let col = if *active == i { rgba(242, 238, 230, 1.0) } else if hovered { rgba(215, 210, 200, 0.92) } else { rgba(145, 140, 132, 0.85) };
            self.text(tr.x + (tr.w - mw) * 0.5, tr.y + (tr.h - mh) * 0.5, 12.0, *active == i, lbl, col);
        }
        changed
    }

    /// Clean circular analog stick calibration indicator inside the Controllers menu tab.
    pub fn stick_viz(&mut self, r: Rect, sx: f32, sy: f32, label: &str, accent: [f32; 4]) {
        let size = r.w.min(r.h);
        let c = Rect::new(r.x + (r.w - size) * 0.5, r.y, size, size);
        let rad = size * 0.5;
        self.rect_grad(c, rad, rgba(255, 250, 240, 0.03), rgba(0, 0, 0, 0.22), 1.0, rgba(235, 228, 215, 0.15), 0.0);
        self.rect(Rect::new(c.x + rad - 0.5, c.y + 6.0, 1.0, size - 12.0), 0.0, rgba(235, 228, 215, 0.09));
        self.rect(Rect::new(c.x + 6.0, c.y + rad - 0.5, size - 12.0, 1.0), 0.0, rgba(235, 228, 215, 0.09));
        let dx = sx.clamp(-1.0, 1.0) * (rad - 6.0);
        let dy = -sy.clamp(-1.0, 1.0) * (rad - 6.0);
        let dot_r = 4.0;
        self.rect(Rect::new(c.x + rad + dx - dot_r, c.y + rad + dy - dot_r, dot_r * 2.0, dot_r * 2.0), dot_r, accent);
        let (lw, _) = self.measure(10.5, false, label);
        self.text(c.x + (size - lw) * 0.5, c.y + size + 3.0, 10.5, false, label, rgba(154, 150, 142, 0.88));
    }

    pub fn begin_scroll(&mut self, key: &str, r: Rect, content_h: f32) -> f32 {
        let id = self.id(key);
        let max_scroll = (content_h - r.h).max(0.0);
        let hovered = self.pointer_in(r);
        let p = &mut self.state.players[self.player];
        let target = p.scroll_targets.entry(id).or_insert(0.0);
        if hovered && self.input.wheel_y.abs() > 0.001 {
            *target -= self.input.wheel_y * 48.0;
        }
        *target = target.clamp(0.0, max_scroll);
        let tgt = *target;
        let cur = p.scrolls.entry(id).or_insert(tgt);
        if (tgt - *cur).abs() <= 0.05 {
            *cur = tgt;
        } else {
            *cur += (tgt - *cur) * (1.0 - (-self.input.dt * 20.0).exp());
        }
        let val = *cur;
        self.active_scroll = Some((id, r));
        self.push_clip(r);
        val
    }

    pub fn end_scroll(&mut self, content_h: f32) {
        self.pop_clip();
        if let Some((id, r)) = self.active_scroll.take() {
            let max_scroll = (content_h - r.h).max(0.0);
            if max_scroll > 1.0 {
                let cur = self.state.players[self.player].scrolls.get(&id).copied().unwrap_or(0.0);
                let frac = (cur / max_scroll).clamp(0.0, 1.0);
                let thumb_h = (r.h * (r.h / content_h)).clamp(24.0, r.h - 8.0);
                let ty = r.y + 4.0 + frac * (r.h - 8.0 - thumb_h);
                self.rect(Rect::new(r.x + r.w - 3.0, ty, 2.0, thumb_h), 0.0, rgba(235, 228, 215, 0.28));
            }
        }
    }

    pub fn draw_split_dividers(&mut self, split: SplitLayout) {
        let (w, h) = (self.screen.w, self.screen.h);
        let col = rgba(12, 13, 14, 0.85);
        match split {
            SplitLayout::Single => {}
            SplitLayout::SplitV2 => self.rect(Rect::new(w * 0.5 - 1.0, 0.0, 2.0, h), 0.0, col),
            SplitLayout::SplitH2 => self.rect(Rect::new(0.0, h * 0.5 - 1.0, w, 2.0), 0.0, col),
        }
    }

    pub fn draw_toasts(&mut self) {
        if self.state.toasts.is_empty() {
            return;
        }
        let now = self.input.now;
        let toasts = std::mem::take(&mut self.state.toasts);
        let drawer = self.state.players[0].drawer_anim;
        let mut high = [0.0; MAX_PADS];
        for t in toasts.iter().rev() {
            let vp = self.state.split.part(t.who, self.screen.w, self.screen.h);
            let x0 = vp.x + if vp.x == 0.0 && drawer > 0.05 { 360.0 * drawer + 20.0 } else { 24.0 };
            let y = vp.y + vp.h - 28.0 - high[t.who.min(MAX_PADS - 1)];
            let age = now - t.created;
            let enter = (age / 0.16).clamp(0.0, 1.0);
            let exit = ((t.ttl + 0.30 - age) / 0.30).clamp(0.0, 1.0);
            let a = enter * enter * (3.0 - 2.0 * enter) * exit;
            if a <= 0.01 {
                continue;
            }
            self.rect(Rect::new(x0, y - 16.0, 2.0, 14.0), 0.0, [t.accent[0], t.accent[1], t.accent[2], 0.90 * a]);
            self.text_shadow(x0 + 10.0, y - 16.5, 12.5, false, &t.text, rgba(238, 234, 226, 0.92 * a));
            high[t.who.min(MAX_PADS - 1)] += 22.0;
        }
        self.state.toasts = toasts;
    }
}

#[cfg(test)]
mod tests {
    // each player's messages are in their own part, and one who gets many leaves the other's alone
    #[test]
    fn toasts_are_for_somebody() {
        let mut s = super::UiState::new();
        s.toast_to(1, "yours", [1.0; 4], 0.0);
        (0..9).for_each(|k| s.toast(format!("mine {k}"), [1.0; 4], 0.0));
        assert_eq!(s.toasts.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["yours", "mine 5", "mine 6", "mine 7", "mine 8"]);
        let l = super::SplitLayout::SplitV2;
        assert!(l.part(1, 1600.0, 900.0).x > 799.0 && l.part(0, 1600.0, 900.0).x == 0.0 && super::SplitLayout::Single.part(1, 1600.0, 900.0).w == 1600.0);
    }
    #[test]
    fn toasts_stay_by_their_length() {
        let mut s = super::UiState::new();
        for t in ["Saved", "The game could not be saved: Access is denied. (os error 5)", &"long ".repeat(60)] {
            s.toast(t, [1.0; 4], 0.0);
        }
        let ttl: Vec<f32> = s.toasts.iter().map(|t| t.ttl).collect();
        assert!(ttl[0] == 2.6 && ttl[1] > 4.0 && ttl[1] < 4.2 && ttl[2] == 8.0, "{ttl:?}");
    }
}
