// The live parameter panel of `fly`: drawn on the CPU straight into the window's pixels, so it needs no GPU text renderer.
// Tab shows / hides it. Drag a slider to change a value, right-click a slider to reset it, click a group title to fold it,
// scroll with the wheel. World-shape sliders apply when the mouse button is released (they regenerate the trees).
use crate::params::{Params, PARAMS};
use std::collections::{HashMap, HashSet};

pub const PW: usize = 348; // panel width in pixels
const ROW: f32 = 22.0;
const HEAD: f32 = 26.0;
const TOP: f32 = 64.0;
const BAR0: f32 = 132.0;
const BAR1: f32 = 276.0;

enum Row {
    Head(&'static str),
    Slider(usize),
}

pub struct Panel {
    font: Option<fontdue::Font>,
    cache: HashMap<(char, u32), (fontdue::Metrics, Vec<u8>)>,
    pub open: bool,
    scroll: f32,
    folded: HashSet<&'static str>,
    drag: Option<usize>,
    pending: Option<(usize, f32)>,
    pub mouse: (f32, f32),
    pub note: String,
    pub note_until: f32,
}

impl Panel {
    pub fn new() -> Self {
        let font = super::ui_gpu::FONTS
            .iter()
            .find_map(|p| std::fs::read(p).ok())
            .and_then(|b| fontdue::Font::from_bytes(b, fontdue::FontSettings::default()).ok());
        Panel { font, cache: HashMap::new(), open: true, scroll: 0.0, folded: HashSet::new(), drag: None, pending: None, mouse: (0.0, 0.0), note: String::new(), note_until: 0.0 }
    }
    fn rows(&self) -> Vec<(f32, Row)> {
        let mut out = Vec::new();
        let mut y = TOP - self.scroll;
        let mut group = "";
        for (i, d) in PARAMS.iter().enumerate() {
            if d.group != group {
                group = d.group;
                y += 4.0;
                out.push((y, Row::Head(group)));
                y += HEAD;
            }
            if !self.folded.contains(group) {
                out.push((y, Row::Slider(i)));
                y += ROW;
            }
        }
        out
    }
    fn content_height(&self) -> f32 {
        self.rows().last().map(|r| r.0 + self.scroll + ROW + 12.0).unwrap_or(0.0)
    }
    pub fn over(&self) -> bool {
        self.open && (self.mouse.0 as usize) < PW
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    fn value_at(&self, i: usize) -> f32 {
        let f = ((self.mouse.0 - BAR0) / (BAR1 - BAR0)).clamp(0.0, 1.0);
        PARAMS[i].min + f * (PARAMS[i].max - PARAMS[i].min)
    }
    fn apply(&mut self, p: &mut Params, i: usize, v: f32) {
        if PARAMS[i].regen {
            self.pending = Some((i, v)); // regenerating the world on every mouse move would stutter: commit on release
        } else {
            p.v[i] = v;
        }
    }
    pub fn mouse_down(&mut self, p: &mut Params, right: bool) {
        let (mx, my) = self.mouse;
        if my < TOP {
            return;
        }
        for (y, row) in self.rows() {
            match row {
                Row::Head(g) if my >= y && my < y + HEAD => {
                    if !self.folded.remove(g) {
                        self.folded.insert(g);
                    }
                    return;
                }
                Row::Slider(i) if my >= y && my < y + ROW => {
                    if right {
                        p.v[i] = PARAMS[i].def;
                    } else if mx >= BAR0 - 8.0 {
                        self.drag = Some(i);
                        let v = self.value_at(i);
                        self.apply(p, i, v);
                    }
                    return;
                }
                _ => {}
            }
        }
    }
    pub fn mouse_move(&mut self, p: &mut Params) {
        if let Some(i) = self.drag {
            let v = self.value_at(i);
            self.apply(p, i, v);
        }
    }
    pub fn mouse_up(&mut self, p: &mut Params) {
        if let Some((i, v)) = self.pending.take() {
            p.v[i] = v;
        }
        self.drag = None;
    }
    pub fn wheel(&mut self, dy: f32, h: usize) {
        let max = (self.content_height() - h as f32).max(0.0);
        self.scroll = (self.scroll - dy * 44.0).clamp(0.0, max);
    }

    // ---------------------------------------------------------------- drawing
    pub fn rect(buf: &mut [u32], w: usize, h: usize, x0: f32, y0: f32, x1: f32, y1: f32, col: [u8; 3], a: f32) {
        let (xa, xb) = (x0.max(0.0) as usize, (x1.max(0.0) as usize).min(w));
        let (ya, yb) = (y0.max(0.0) as usize, (y1.max(0.0) as usize).min(h));
        for y in ya..yb {
            for x in xa..xb {
                let i = y * w + x;
                buf[i] = blend(buf[i], col, a);
            }
        }
    }
    pub fn text(&mut self, buf: &mut [u32], w: usize, h: usize, x: f32, base: f32, px: u32, s: &str, col: [u8; 3]) -> f32 {
        let Some(font) = self.font.as_ref() else { return x };
        let mut cx = x;
        for ch in s.chars() {
            let (m, bm) = self.cache.entry((ch, px)).or_insert_with(|| font.rasterize(ch, px as f32));
            let gx = cx as i32 + m.xmin;
            let gy = base as i32 - m.ymin - m.height as i32;
            for yy in 0..m.height {
                let py = gy + yy as i32;
                if py < 0 || py >= h as i32 {
                    continue;
                }
                for xx in 0..m.width {
                    let pxl = gx + xx as i32;
                    if pxl < 0 || pxl >= w as i32 {
                        continue;
                    }
                    let a = bm[yy * m.width + xx] as f32 / 255.0;
                    if a > 0.0 {
                        let i = py as usize * w + pxl as usize;
                        buf[i] = blend(buf[i], col, a);
                    }
                }
            }
            cx += m.advance_width;
        }
        cx
    }
    // how many pixels a line of text takes
    pub fn wide(&self, px: u32, s: &str) -> f32 {
        self.font.as_ref().map_or(0.0, |f| s.chars().map(|c| f.metrics(c, px as f32).advance_width).sum())
    }
    pub fn draw(&mut self, buf: &mut [u32], w: usize, h: usize, p: &Params, info: &str, now: f32) {
        if !self.open {
            let hint = "Tab: parameters";
            Self::rect(buf, w, h, 8.0, 8.0, 128.0, 32.0, [10, 14, 20], 0.55);
            self.text(buf, w, h, 16.0, 25.0, 15, hint, [220, 226, 235]);
            return;
        }
        Self::rect(buf, w, h, 0.0, 0.0, PW as f32, h as f32, [12, 16, 22], 0.80);
        let rows = self.rows();
        for (y, row) in rows {
            if y + ROW < TOP || y > h as f32 {
                continue;
            }
            match row {
                Row::Head(g) => {
                    Self::rect(buf, w, h, 6.0, y + 2.0, PW as f32 - 6.0, y + HEAD - 2.0, [58, 78, 104], 0.55);
                    let mark = if self.folded.contains(g) { "+" } else { "-" };
                    self.text(buf, w, h, 14.0, y + 18.0, 15, mark, [235, 240, 248]);
                    self.text(buf, w, h, 30.0, y + 18.0, 15, g, [235, 240, 248]);
                }
                Row::Slider(i) => {
                    let d = &PARAMS[i];
                    let mut v = p.v[i];
                    if let Some((pi, pvv)) = self.pending {
                        if pi == i {
                            v = pvv;
                        }
                    }
                    let hot = self.drag == Some(i) || (self.drag.is_none() && self.over() && self.mouse.1 >= y && self.mouse.1 < y + ROW);
                    let tc = if hot { [255, 255, 255] } else { [200, 207, 218] };
                    self.text(buf, w, h, 14.0, y + 16.0, 14, &d.name.replace('_', " "), tc);
                    let f = ((v - d.min) / (d.max - d.min)).clamp(0.0, 1.0);
                    let fd = ((d.def - d.min) / (d.max - d.min)).clamp(0.0, 1.0);
                    Self::rect(buf, w, h, BAR0, y + 9.0, BAR1, y + 13.0, [90, 100, 116], 0.9);
                    Self::rect(buf, w, h, BAR0, y + 9.0, BAR0 + (BAR1 - BAR0) * f, y + 13.0, if d.regen { [236, 170, 90] } else { [110, 180, 250] }, 1.0);
                    Self::rect(buf, w, h, BAR0 + (BAR1 - BAR0) * fd - 0.5, y + 6.0, BAR0 + (BAR1 - BAR0) * fd + 1.0, y + 16.0, [170, 178, 190], 0.8);
                    let kx = BAR0 + (BAR1 - BAR0) * f;
                    Self::rect(buf, w, h, kx - 3.0, y + 4.0, kx + 3.0, y + 18.0, if hot { [255, 255, 255] } else { [225, 230, 238] }, 1.0);
                    let span = d.max - d.min;
                    let txt = if span >= 200.0 { format!("{:.0}", v) } else if span >= 20.0 { format!("{:.1}", v) } else { format!("{:.2}", v) };
                    self.text(buf, w, h, BAR1 + 12.0, y + 16.0, 14, &txt, tc);
                }
            }
        }
        // header over the scrolled rows
        Self::rect(buf, w, h, 0.0, 0.0, PW as f32, TOP - 2.0, [16, 22, 30], 1.0);
        self.text(buf, w, h, 14.0, 22.0, 17, "treeworld", [255, 255, 255]);
        self.text(buf, w, h, 104.0, 22.0, 13, info, [170, 190, 215]);
        let line = if now < self.note_until { self.note.clone() } else { "Tab hide   F5 save   F9 load   F8 defaults   right-click resets".to_string() };
        self.text(buf, w, h, 14.0, 44.0, 12, &line, if now < self.note_until { [250, 214, 130] } else { [140, 150, 165] });
    }
}
fn blend(dst: u32, c: [u8; 3], a: f32) -> u32 {
    let ch = |sh: u32, v: u8| ((((dst >> sh) & 255) as f32) * (1.0 - a) + v as f32 * a) as u32;
    (ch(16, c[0]) << 16) | (ch(8, c[1]) << 8) | ch(0, c[2])
}
