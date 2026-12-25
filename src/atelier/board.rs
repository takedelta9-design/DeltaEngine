//! The board clothes are drawn on (T in the creator): the person flat on paper, from the front and from behind, in their own size, and the
//! pieces of cloth over them (pattern.rs). It knows its mouse, its keys and how it is painted; the creator hands those on and takes the
//! pattern back whenever `fresh` says it changed. Painted on the CPU like the panel (ui.rs), but only when something moved.
use super::pattern::{share, Button, Held, Knot, Line, Look, Pattern, Piece, Run, Trim, BACK, PRINTS, TRIMS};
use super::pieces::Hold;
use super::tailor::{Finish, EASE};
use super::worn::{Base, BASES};
use super::FABRICS;
use crate::ui;
use glam::{Vec2, Vec3};
use winit::event::MouseButton;
use winit::keyboard::KeyCode as K;

pub const COL: f32 = 214.0; // the column with the tools
const NEAR: f32 = 9.0; // pixels: this close is on it
const DIR: &str = "patterns";
const AS_DRAWN: f32 = 0.28; // where on the slider from tight to loose a piece is as it is drawn

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Move,
    Draw,
    Box,
    Round,
    Curve,
    Add,
    Pin,
    Sew,
    Elastic,
    Press,
    Stitch,
    Button,
    Trim,
    Down,
}
// of the seams, one after the other
const THREADS: [[u8; 3]; 6] = [[96, 214, 176], [232, 120, 196], [122, 170, 255], [240, 208, 92], [170, 226, 96], [255, 138, 110]];
const TOOLS: [(Tool, &str, K, &str); 14] = [
    (Tool::Move, "V  move", K::KeyV, "Drag a point, an edge or a whole piece. Type a number to give the picked edge that length."),
    (Tool::Draw, "D  draw", K::KeyD, "Click from point to point, hold and drag for a curve. Click the first point or press Enter to finish."),
    (Tool::Box, "B  box", K::KeyB, "Drag from corner to corner."),
    (Tool::Round, "O  round", K::KeyO, "Drag from corner to corner. Ctrl: a circle."),
    (Tool::Curve, "C  curve", K::KeyC, "Drag an edge to bend it. Drag the round handles for more. Right click: straight again."),
    (Tool::Add, "A  add point", K::KeyA, "Click on an edge to put a point there."),
    (Tool::Pin, "N  pin", K::KeyN, "Click the points the piece hangs from."),
    (Tool::Sew, "S  sew", K::KeyS, "Click one edge, then the edge it is sewn to. Shift+click: the next edge belongs to it too. Del: undo a seam. R: the other way round. P: pleats (type how many)."),
    (Tool::Elastic, "W  elastic", K::KeyW, "Click an edge: it pulls in and holds on to the body. Type how long it shall be, in percent. Del: take it out."),
    (Tool::Press, "K  crease", K::KeyK, "Drag a line over a piece: a crease is ironed in there. Click one, then type how many degrees; R: inwards or outwards. Del: take it out."),
    (Tool::Stitch, "J  stitches", K::KeyJ, "Drag a line over a piece: a row of stitches. Del: take the picked one out."),
    (Tool::Button, "U  button", K::KeyU, "Click where a button goes. It holds what lies under it as well. Type how many mm wide. Del: take it off."),
    (Tool::Trim, "H  trim", K::KeyH, "Click an edge: the stitches, zip or piping picked under Trims go along it. Click again: off."),
    (Tool::Down, "Y  sew down", K::KeyY, "Click an edge: it is sewn down on the piece under it. Click the middle of a pocket: all of it but its upper edge."),
];
const TABS: [&str; 4] = ["Draw", "Cloth", "Trims", "Wear"];
const OUTFIT: &str = "characters/outfit.txt"; // what the player wears: designs, the lowest first
// what can be picked at once: greys, then every colour light, full and dark
fn swatch(i: usize) -> [u8; 3] {
    if i < 8 {
        return [244, 214, 176, 132, 92, 60, 34, 14].map(|v| [v; 3])[i];
    }
    let hue = [0.0, 0.07, 0.125, 0.28, 0.45, 0.58, 0.72, 0.90][i % 8];
    let (s, v) = [(0.30, 0.90), (0.72, 0.72), (0.75, 0.34)][i / 8 - 1];
    rgb([hue, s, v])
}
fn rgb([h, s, v]: [f32; 3]) -> [u8; 3] {
    [5.0f32, 3.0, 1.0].map(|n| { let k = (n + h * 6.0) % 6.0; ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8 })
}
fn hsv(c: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(|c| c as f32 / 255.0);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let d = hi - lo;
    let h = if d < 1e-5 { 0.0 } else if hi == r { ((g - b) / d).rem_euclid(6.0) } else if hi == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    [h / 6.0, if hi > 0.0 { d / hi } else { 0.0 }, hi]
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Do {
    Tool(usize),
    Fold,
    Mirror,
    Copy,
    Across,
    Turn(i32),
    Straight,
    Delete,
    Twist,
    Hold(Hold),
    Stuff(usize),
    Undo,
    Redo,
    New,
    Open(usize),
    Leave,
    Tab(usize),
    Print(usize),
    Which(usize),  // the first or the second colour
    Swatch(usize),
    Slide(usize),  // hue, strength, light, size of the print, its turn, the size of a button, how loose the piece is
    Layer(i32),
    Trim(usize),
    Down,
    Pleats(i32), // gathered, in pleats, pressed
    Name,
    Twin,        // the design once more
    Also(usize), // a design is worn with this one, or not any more
    Game,
    Town,
    Both,           // what is done on one side is done on the other
    Close,          // sews what meets
    Fit,            // the marks on the person
    Finish(Finish), // the opening the picked edge is part of
    Under(u8),
    Dye(usize), // of the underwear
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Pick {
    piece: Option<usize>,
    knot: Option<usize>, // of the whole outline
    edge: Option<usize>,
    line: Option<usize>, // as they are kept
    button: Option<usize>,
}
#[derive(Clone, Copy, Debug)]
enum Drag {
    Pan,
    Knot,
    Edge(Vec2, Vec2, Vec2), // where the hand took it, and its ends then
    Handle(usize, bool),    // the edge, and whether it is the handle of its far end; the one across goes along if they were in line
    Bend(f32),
    Piece(Vec2, Vec2),      // the hand, and the middle of the piece, when it was taken
    Pen,
    Span(Vec2),
    Line(usize, Vec2), // on which piece, from where
    Button,
    Slide(usize),
}

pub struct Board {
    pub open: bool,
    pub pattern: Pattern,
    pub hold: Hold,
    pub fresh: bool, // the cloth has to be cut again
    pub ctrl: bool,
    pub shift: bool,
    pub say: String,
    pub width: f32, // of the whole board with its column, pixels
    pub height: f32,
    tool: Tool,
    mid: Vec2,
    scale: f32, // pixels a metre
    mouse: (f32, f32),
    pick: Pick,
    drag: Option<Drag>,
    smooth: Option<(usize, bool)>, // the handle in line with the one that is dragged
    pen: Vec<Knot>, // what is being drawn
    thread: Option<Run>, // the first of two edges that are being sewn
    seam: Option<usize>, // the picked seam
    back: Vec<Pattern>,
    ahead: Vec<Pattern>,
    held: Option<Pattern>, // as it was when the mouse went down
    typing: Option<String>,
    lines: (Option<f32>, Option<f32>), // what the hand is in line with: x, y
    faults: Vec<Option<&'static str>>,
    pub name: String,
    files: Vec<String>,
    folk: Vec<Vec3>, // the person, standing in the middle
    tris: Vec<[u32; 3]>,
    paper: Vec<u32>, // the person and the lines behind the pieces
    paper_for: (usize, usize, Vec2, f32, usize),
    folks: usize,
    keep: bool, // written to disk after every change
    pub tab: usize,
    which: usize,
    trim: Trim, // what the tool for it sews on
    wide: f32,  // how wide a button is, and its colour
    shade: [u8; 3],
    tint: ([u8; 3], [f32; 3]), // the last colour and how it was mixed: grey has no hue of its own
    naming: Option<String>,
    pub outfit: Vec<String>, // the designs that are worn, the lowest first
    pub both: bool,         // both sides at once
    pub base: Base,         // the underwear
    pub marks: Vec<(String, Vec<Vec3>)>, // what clothes are fitted to (pieces.rs), and whether they are shown
    fit: bool,
    shadow: Vec<bool>,      // the person from the front, every centimetre: where there is some of them
    pub game: Option<bool>, // it was asked for that it is worn in the game: by the player, true: by the townspeople
}

impl Board {
    pub fn new() -> Board {
        Board {
            open: false, pattern: Pattern::new(), hold: Hold::Hang, fresh: false, ctrl: false, shift: false, say: String::new(), width: 900.0, height: 900.0, tool: Tool::Move,
            mid: Vec2::new(BACK * 0.5, 0.92), scale: 300.0, mouse: (0.0, 0.0), pick: Pick::default(), drag: None, smooth: None, pen: vec![], thread: None, seam: None, back: vec![], ahead: vec![], held: None, typing: None,
            lines: (None, None), faults: vec![], name: "design 1".into(), files: vec![], folk: vec![], tris: vec![], paper: vec![], paper_for: (0, 0, Vec2::ZERO, 0.0, 0), folks: 0, keep: false,
            tab: 0, which: 0, trim: Trim::Stitch, wide: 0.014, shade: [236, 230, 218], tint: ([0; 3], [0.0; 3]), naming: None, outfit: vec![], both: true, base: Base::default(), marks: vec![], fit: true, shadow: vec![], game: None,
        }
    }
    // the person as they stand, their middle at x = 0, their soles at y = 0. The last design is on the board when it is opened the first time
    pub fn enter(&mut self, folk: Vec<Vec3>, tris: Vec<[u32; 3]>) {
        self.show(folk, tris);
        if !self.keep {
            self.keep = true;
            self.base = Base::load();
            self.look_for();
            self.outfit = std::fs::read_to_string(OUTFIT).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| self.files.contains(l)).collect();
            let last = self.files.iter().max_by_key(|f| std::fs::metadata(file(f)).and_then(|m| m.modified()).ok()).cloned();
            if let Some(l) = last {
                self.load(&l);
            }
        }
        self.open = true;
        self.fresh = true;
    }
    pub fn show(&mut self, folk: Vec<Vec3>, tris: Vec<[u32; 3]>) {
        (self.folk, self.tris) = (folk, tris);
        self.shadow = shadow(&self.folk, &self.tris);
        if let Ok(f) = std::env::var("SOMEBODY") {
            // (the person as triangles, for the test `sewn_again`)
            let _ = std::fs::write(f, self.tris.iter().flatten().map(|i| self.folk[*i as usize]).map(|p| format!("{} {} {}\n", p.x, p.y, p.z)).collect::<String>());
        }
        self.folks += 1;
    }
    // the window's size: the board takes a good half of it. Everything is in view until somebody moves it
    pub fn size(&mut self, w: f32, h: f32) {
        let width = (COL + (w - COL) * 0.56).round().max(COL + 40.0).min(w.max(1.0));
        if (width, h) != (self.width, self.height) || self.paper.is_empty() {
            (self.width, self.height) = (width, h);
            self.whole();
        }
    }
    fn whole(&mut self) {
        self.mid = Vec2::new(BACK * 0.5, 0.90);
        self.scale = ((self.width - COL) / 2.45).min(self.height / 2.15).max(20.0);
    }

    // ---- files
    fn look_for(&mut self) {
        self.files = std::fs::read_dir(DIR).into_iter().flatten().flatten().filter_map(|f| f.file_name().to_str().and_then(|n| n.strip_suffix(".txt")).map(|n| n.to_string())).collect();
        self.files.sort_by_key(|n| (n.trim_start_matches(|c: char| !c.is_ascii_digit()).parse::<u32>().unwrap_or(u32::MAX), n.clone()));
    }
    pub fn load(&mut self, name: &str) -> bool {
        self.take(name, std::fs::read_to_string(file(name)).ok())
    }
    fn take(&mut self, name: &str, text: Option<String>) -> bool {
        let Some(p) = text.and_then(|t| Pattern::read(&t)) else {
            self.say = format!("{name} cannot be read: it was left as it is");
            return false;
        };
        (self.pattern, self.name) = (p, name.to_string());
        (self.back, self.ahead, self.pick, self.pen, self.thread, self.seam) = (vec![], vec![], Pick::default(), vec![], None, None);
        self.changed();
        true
    }
    // All that is worn as one pattern, and where this design begins in it
    pub fn worn(&self) -> (Pattern, usize) {
        let mut l = self.outfit.clone();
        if !l.contains(&self.name) {
            l.push(self.name.clone());
        }
        let (mut all, mut from): (Option<Pattern>, usize) = (None, 0);
        for n in l {
            let me = n == self.name;
            let Some(p) = (if me { Some(self.pattern.clone()) } else { std::fs::read_to_string(file(&n)).ok().and_then(|t| Pattern::read(&t)) }) else { continue };
            if me {
                from = all.as_ref().map_or(0, |a| a.pieces.len());
            }
            match &mut all { Some(a) => a.over(&p), None => all = Some(p) }
        }
        (all.unwrap_or(Pattern::new()), from)
    }
    // somebody pinned the cloth to the body, on the person: piece as in `worn`
    pub fn pinned(&mut self, piece: usize, h: Held) {
        let from = self.worn().1;
        if let Some(p) = piece.checked_sub(from).filter(|p| *p < self.pattern.pieces.len()) {
            self.before();
            self.pattern.pieces[p].held.push(h);
            self.after();
            self.say = "pinned there. Its blue mark on the piece: click it with N to take it out".into();
        } else {
            self.say = "that belongs to another design: open it to pin it".into();
        }
    }
    fn wears(&mut self) {
        if self.keep {
            if let Err(e) = crate::creator::save_text(OUTFIT, &(self.outfit.join("\n") + "\n")) {
                self.say = format!("not saved: {e}");
            }
        }
        self.fresh = true;
    }
    // a pattern from elsewhere, its first piece picked (for stills)
    pub fn set(&mut self, p: Pattern) {
        self.pattern = p;
        self.pick.piece = (!self.pattern.pieces.is_empty()).then_some(0);
        self.changed();
    }
    fn save(&mut self) {
        if !self.keep || self.pattern.pieces.is_empty() && !self.files.contains(&self.name) {
            return;
        }
        match crate::creator::save_text(&file(&self.name), &self.pattern.text()) {
            Ok(()) if !self.files.contains(&self.name) => self.look_for(),
            Ok(()) => {}
            Err(e) => self.say = format!("not saved: {e}"),
        }
    }

    // ---- undo: a change is a step back, unless nothing came of it
    fn before(&mut self) {
        self.held = Some(self.pattern.clone());
    }
    fn after(&mut self) {
        self.follow();
        if let Some(h) = self.held.take().filter(|h| *h != self.pattern) {
            self.back.push(h);
            self.ahead.clear();
            if self.back.len() > 300 {
                self.back.remove(0);
            }
            self.changed();
            self.save();
        }
    }
    // Both sides at once: the mirror image of the picked piece goes along with whatever is done to it
    fn mate(&self) -> Option<usize> {
        let (i, h) = (self.pick.piece.filter(|_| self.both)?, self.held.as_ref().unwrap_or(&self.pattern));
        (h.pieces.len() == self.pattern.pieces.len()).then(|| h.partner(i)).flatten()
    }
    fn follow(&mut self) {
        let (Some(i), Some(j), Some(h)) = (self.pick.piece, self.mate(), &self.held) else { return };
        let l = &mut self.pattern.pieces;
        let mut p = l[i].mirrored(l[i].centre());
        p.held = l[j].held.clone();
        // (one that has colours of its own keeps them)
        if h.look(i) != h.look(j) { p.look = l[j].look }
        l[j] = p;
    }
    // the seam on the other side, if that goes along
    fn other_seam(&self, k: usize) -> Option<usize> {
        if self.both { self.pattern.seam_across(k) } else { None }
    }
    fn changed(&mut self) {
        self.faults = self.pattern.cut().0.into_iter().map(|c| c.err()).collect();
        self.fresh = true;
    }
    fn undo(&mut self, again: bool) {
        let (from, to) = if again { (&mut self.ahead, &mut self.back) } else { (&mut self.back, &mut self.ahead) };
        if let Some(p) = from.pop() {
            to.push(std::mem::replace(&mut self.pattern, p));
            let n = self.pattern.pieces.len();
            self.pick = Pick { piece: self.pick.piece.filter(|p| *p < n), ..Pick::default() };
            (self.thread, self.seam) = (None, None);
            self.changed();
            self.save();
        }
    }

    // ---- where things are
    fn origin(&self) -> Vec2 {
        Vec2::new(COL + (self.width - COL) * 0.5, self.height * 0.5)
    }
    fn to(&self, p: Vec2) -> Vec2 {
        self.origin() + Vec2::new(p.x - self.mid.x, self.mid.y - p.y) * self.scale
    }
    fn from(&self, m: (f32, f32)) -> Vec2 {
        let d = (Vec2::new(m.0, m.1) - self.origin()) / self.scale;
        Vec2::new(self.mid.x + d.x, self.mid.y - d.y)
    }
    fn hand(&self) -> Vec2 {
        self.from(self.mouse)
    }
    // the pieces from the top one down, the picked one first
    fn order(&self) -> Vec<usize> {
        // (a pocket stays on top of the piece it goes on)
        let on = |i: usize| self.pattern.pieces[i].edges().enumerate().any(|(e, _)| self.pattern.pieces[i].tacked(e));
        let mut l: Vec<usize> = (0..self.pattern.pieces.len()).collect();
        l.sort_by_key(|i| std::cmp::Reverse((on(*i), Some(*i) == self.pick.piece, self.pattern.pieces[*i].layer, *i)));
        l
    }
    fn knot_under(&self) -> Option<(usize, usize)> {
        let (h, r) = (self.hand(), NEAR / self.scale);
        self.order().into_iter().find_map(|i| {
            let p = &self.pattern.pieces[i];
            (0..p.count()).map(|k| (k, p.at(k).distance(h))).filter(|k| k.1 < r).min_by(|a, b| a.1.total_cmp(&b.1)).map(|k| (i, k.0))
        })
    }
    fn edge_under(&self) -> Option<(usize, usize, f32)> {
        let (h, r) = (self.hand(), NEAR * 0.8 / self.scale);
        self.order().into_iter().find_map(|i| self.pattern.pieces[i].edges().enumerate().map(|(e, g)| (e, g.near(h))).filter(|e| e.1.1 < r).min_by(|a, b| a.1.1.total_cmp(&b.1.1)).map(|e| (i, e.0, e.1.0)))
    }
    fn piece_under(&self) -> Option<usize> {
        let h = self.hand();
        self.order().into_iter().find(|i| self.pattern.pieces[*i].holds(h))
    }
    fn line_under(&self) -> Option<(usize, usize)> {
        let (h, r) = (self.hand(), NEAR * 0.8 / self.scale);
        self.order().into_iter().find_map(|i| {
            let p = &self.pattern.pieces[i];
            let q = p.kept(h);
            p.lines.iter().position(|l| super::pattern::Edge { a: l.a, b: l.b, bend: None }.near(q).1 < r).map(|k| (i, k))
        })
    }
    fn button_under(&self) -> Option<(usize, usize)> {
        let (h, r) = (self.hand(), NEAR / self.scale);
        self.order().into_iter().find_map(|i| { let p = &self.pattern.pieces[i]; let q = p.kept(h); p.buttons.iter().position(|b| b.at.distance(q) < r.max(b.wide * 0.5)).map(|k| (i, k)) })
    }
    // the look of the picked piece, of all of them if none is picked, or of its button
    fn dye(&mut self, how: impl Fn(&mut Look)) {
        let l: Vec<usize> = self.pick.piece.map_or((0..self.pattern.pieces.len()).collect(), |i| vec![i]);
        for i in l {
            let mut look = self.pattern.look(i);
            how(&mut look);
            self.pattern.pieces[i].look = Some(look);
        }
    }
    fn look(&self) -> Look {
        if self.pattern.pieces.is_empty() { Look::plain(self.pattern.stuff) } else { self.pattern.look(self.pick.piece.unwrap_or(0)) }
    }
    // the colour that is being mixed
    fn colour(&self) -> [u8; 3] {
        match (self.on_buttons(), self.picked_button()) { (true, Some(b)) => b.colour, (true, None) => self.shade, _ => { let l = self.look(); if self.which == 0 { l.colour } else { l.second } } }
    }
    fn on_buttons(&self) -> bool {
        self.tab == 2
    }
    fn picked_button(&self) -> Option<Button> {
        self.pattern.pieces.get(self.pick.piece?)?.buttons.get(self.pick.button?).copied()
    }
    fn paint(&mut self, c: [u8; 3]) {
        if self.on_buttons() {
            self.shade = c;
            if let (Some(i), Some(k)) = (self.pick.piece, self.pick.button) {
                if let Some(b) = self.pattern.pieces[i].buttons.get_mut(k) { b.colour = c }
            }
        } else {
            let which = self.which;
            self.dye(|l| if which == 0 { l.colour = c } else { l.second = c });
        }
    }
    fn mixed(&self) -> [f32; 3] {
        let c = self.colour();
        if self.tint.0 == c { self.tint.1 } else { hsv(c) }
    }
    // where a slider stands, 0 to 1, and what is written on it
    fn slider(&self, k: usize) -> (f32, String) {
        let (m, l) = (self.mixed(), self.look());
        match k {
            0 => (m[0], "hue".into()),
            1 => (m[1], "strength".into()),
            2 => (m[2], "light".into()),
            3 => ((l.size / 0.005).ln() / 80f32.ln(), format!("size {:.1} cm", l.size * 100.0)),
            4 => (l.turn / 180.0, format!("turned {:.0}\u{b0}", l.turn)),
            6 => {
                let e = self.pattern.pieces.get(self.pick.piece.unwrap_or(0)).map_or(1.0, |p| p.ease);
                let by = ((e - 1.0) * 100.0).round();
                (if e < 1.0 { (e - EASE[0]) / (1.0 - EASE[0]) * AS_DRAWN } else { AS_DRAWN + (e - 1.0) / (EASE[1] - 1.0) * (1.0 - AS_DRAWN) }, if by == 0.0 { "tight  -  as drawn  -  loose".into() } else if by > 0.0 { format!("{by:.0} % looser") } else { format!("{:.0} % tighter", -by) })
            }
            _ => { let w = self.picked_button().map_or(self.wide, |b| b.wide); ((w - 0.006) / 0.034, format!("{:.0} mm wide", w * 1000.0)) }
        }
    }
    fn slide(&mut self, k: usize, t: f32) {
        let t = t.clamp(0.0, 1.0);
        match k {
            0..=2 => {
                let mut m = self.mixed();
                m[k] = if k == 0 { t * 0.999 } else { t };
                let c = rgb(m);
                self.paint(c);
                self.tint = (c, m);
            }
            3 => self.dye(|l| l.size = 0.005 * 80f32.powf(t)),
            4 => self.dye(|l| l.turn = (t * 36.0).round() * 5.0),
            6 => {
                let e = if (t - AS_DRAWN).abs() < 0.03 { 1.0 } else if t < AS_DRAWN { EASE[0] + (1.0 - EASE[0]) * t / AS_DRAWN } else { 1.0 + (EASE[1] - 1.0) * (t - AS_DRAWN) / (1.0 - AS_DRAWN) };
                let i = self.pick.piece;
                self.pattern.pieces.iter_mut().enumerate().filter(|(k, _)| i.is_none_or(|i| i == *k)).for_each(|(_, p)| p.ease = (e * 100.0).round() / 100.0);
                // (it is put on afresh when the slider is let go)
                return;
            }
            _ => {
                self.wide = 0.006 + 0.034 * t;
                if let (Some(i), Some(k)) = (self.pick.piece, self.pick.button) { self.pattern.pieces[i].buttons[k].wide = self.wide }
            }
        }
        self.fresh = true;
    }
    fn tell_line(&mut self) {
        let Some(l) = self.pick.piece.zip(self.pick.line).and_then(|(i, k)| self.pattern.pieces[i].lines.get(k)) else { return };
        let long = l.a.distance(l.b) * 100.0;
        self.say = if l.press == 0.0 { format!("a row of stitches, {long:.1} cm") } else { format!("a crease ironed {} by {:.0} degrees.  Type another number and press Enter, R: the other way", if l.press > 0.0 { "outwards" } else { "inwards" }, l.press.abs()) };
    }
    // the handles that can be taken: those of the picked edge, and of the two edges at the picked point. (edge, far end, where)
    fn handles(&self) -> Vec<(usize, bool, Vec2)> {
        let Some(p) = self.pick.piece.map(|i| &self.pattern.pieces[i]) else { return vec![] };
        let n = p.count();
        let mut l = vec![];
        let mut put = |e: usize, far: bool| if let Some(b) = p.edge(e).bend { l.push((e, far, if far { p.edge(e).b + b[1] } else { p.edge(e).a + b[0] })) };
        if let Some(e) = self.pick.edge {
            put(e, false);
            put(e, true);
        }
        if let Some(k) = self.pick.knot {
            put(k, false);
            put((k + n - 1) % n, true);
        }
        l
    }
    // In line with another point or the middle of the person if it is nearly so, else on half centimetres. Shift: exactly where the hand is
    fn snap(&mut self, at: Vec2, not: Option<(usize, usize)>) -> Vec2 {
        self.lines = (None, None);
        if self.shift {
            return at;
        }
        let r = 6.0 / self.scale;
        let mut best = (r, r);
        // (a point does not hold on to itself, nor to what follows it on the other side)
        let same = not.map(|(i, k)| (i, self.pattern.pieces[i].own(k).0));
        let too = same.and_then(|s| Some((self.mate()?, s.1)));
        let points = self.pattern.pieces.iter().enumerate().flat_map(|(i, p)| (0..p.count()).filter(move |k| Some((i, p.own(*k).0)) != same && (too.is_none() || Some((i, p.own(*k).0)) != too)).map(move |k| p.at(k))).chain(self.pen.iter().map(|k| k.at));
        for q in points {
            if (q.x - at.x).abs() < best.0 { (best.0, self.lines.0) = ((q.x - at.x).abs(), Some(q.x)) }
            if (q.y - at.y).abs() < best.1 { (best.1, self.lines.1) = ((q.y - at.y).abs(), Some(q.y)) }
        }
        for x in [0.0, BACK] {
            if (x - at.x).abs() < best.0 { (best.0, self.lines.0) = ((x - at.x).abs(), Some(x)) }
        }
        // (and on the marks: a waistband goes on the waist)
        for (name, l) in self.marks.iter().filter(|_| self.fit) {
            if (l.len() == 1 || !name.is_empty()) && (l[0].y - at.y).abs() < best.1 { (best.1, self.lines.1) = ((l[0].y - at.y).abs(), Some(l[0].y)) }
        }
        let half = |v: f32| (v * 200.0).round() / 200.0;
        Vec2::new(self.lines.0.unwrap_or(half(at.x)), self.lines.1.unwrap_or(half(at.y)))
    }

    // ---- the mouse
    pub fn moved(&mut self, x: f32, y: f32) {
        let was = std::mem::replace(&mut self.mouse, (x, y));
        let hand = self.hand();
        let i = self.pick.piece.unwrap_or(0);
        match self.drag {
            Some(Drag::Pan) => self.mid += Vec2::new(was.0 - x, y - was.1) / self.scale,
            Some(Drag::Knot) => {
                let k = self.pick.knot.unwrap();
                let at = self.snap(hand, Some((i, k)));
                self.pattern.pieces[i].put(k, at);
            }
            Some(Drag::Edge(from, a, b)) => {
                let e = self.pick.edge.unwrap();
                let by = self.half(hand - from);
                let p = &mut self.pattern.pieces[i];
                let n = p.count();
                p.put(e, a + by);
                p.put((e + 1) % n, b + by);
            }
            Some(Drag::Handle(e, far)) => {
                let p = &mut self.pattern.pieces[i];
                let g = p.edge(e);
                let mut b = g.bend.unwrap_or_default();
                let end = if far { g.b } else { g.a };
                let k = if far { (e + 1) % p.count() } else { e };
                let mut h = hand - end;
                // level or upright when it is nearly so
                if !self.shift {
                    let r = 5.0 / self.scale;
                    if h.y.abs() < r { h.y = 0.0 }
                    if h.x.abs() < r { h.x = 0.0 }
                }
                b[far as usize] = h;
                p.shape(e, Some(b));
                if let Some((o, end)) = self.smooth.filter(|_| h.length() > 1e-4 && !p.on_fold(p.own(k).0)) {
                    if let Some(mut c) = p.edge(o).bend {
                        c[end as usize] = -h.normalize() * c[end as usize].length();
                        p.shape(o, Some(c));
                    }
                }
            }
            Some(Drag::Bend(t)) => self.pattern.pieces[i].pull(self.pick.edge.unwrap(), t, hand),
            Some(Drag::Piece(from, mid)) => {
                let mut to = mid + self.half(hand - from);
                // the middle of the piece holds on to the middle of the person
                if !self.shift {
                    for x in [0.0, BACK] {
                        if (to.x - x).abs() < 8.0 / self.scale { to.x = x }
                    }
                }
                let now = self.pattern.pieces[i].middle();
                self.pattern.pieces[i].shift(to - now);
            }
            Some(Drag::Pen) => {
                let n = self.pen.len();
                let h = hand - self.pen[n - 1].at;
                if h.length() * self.scale > 5.0 {
                    self.pen[n - 1].bend = Some([h, Vec2::ZERO]);
                    if n > 1 {
                        let (a, b) = (self.pen[n - 2].at, self.pen[n - 1].at);
                        let first = self.pen[n - 2].bend.map_or((b - a) / 3.0, |b| b[0]);
                        self.pen[n - 2].bend = Some([first, -h]);
                    }
                }
            }
            Some(Drag::Span(_) | Drag::Line(..)) => { self.snap(hand, None); }
            Some(Drag::Button) => {
                let to = self.snap(hand, None);
                let k = self.pick.button.unwrap();
                let p = &mut self.pattern.pieces[i];
                p.buttons[k].at = p.kept(to);
            }
            Some(Drag::Slide(k)) => if let Some((_, b, _)) = self.rows().into_iter().find(|r| r.0 == Some(Do::Slide(k))) { self.slide(k, (x - b[0]) / (b[2] - b[0])) },
            None => {
                self.lines = (None, None);
                if !self.pen.is_empty() || matches!(self.tool, Tool::Draw | Tool::Box | Tool::Round | Tool::Press | Tool::Stitch | Tool::Button) && x > COL {
                    self.snap(hand, None);
                }
            }
        }
        if matches!(self.drag, Some(Drag::Knot | Drag::Edge(..) | Drag::Handle(..) | Drag::Bend(_) | Drag::Piece(..) | Drag::Button | Drag::Slide(_))) {
            self.follow();
        }
    }
    fn half(&self, by: Vec2) -> Vec2 {
        if self.shift { by } else { (by * 200.0).round() / 200.0 }
    }
    pub fn down(&mut self, button: MouseButton) {
        if self.drag.is_some() {
            return;
        }
        self.typing = None;
        self.naming = None;
        self.say.clear();
        if self.mouse.0 < COL {
            if button == MouseButton::Left {
                if let Some(d) = self.rows().into_iter().find(|r| r.0.is_some() && self.over(&r.1)).and_then(|r| r.0) {
                    if let Do::Slide(k) = d {
                        self.before();
                        self.drag = Some(Drag::Slide(k));
                        let (x, y) = self.mouse;
                        return self.moved(x, y);
                    }
                    self.act(d);
                }
            }
            return;
        }
        if button != MouseButton::Left {
            if button == MouseButton::Right && self.tool == Tool::Curve {
                if let Some((i, e, _)) = self.edge_under() {
                    self.pick = Pick { piece: Some(i), knot: None, edge: Some(e), ..Pick::default() };
                    return self.act(Do::Straight);
                }
            }
            if button == MouseButton::Right && !self.pen.is_empty() {
                self.pen.pop();
                return;
            }
            self.drag = Some(Drag::Pan);
            return;
        }
        let hand = self.hand();
        match self.tool {
            Tool::Move | Tool::Curve => {
                self.before();
                let r = NEAR / self.scale;
                if let Some((e, far, _)) = self.handles().into_iter().filter(|h| h.2.distance(hand) < r).min_by(|a, b| a.2.distance(hand).total_cmp(&b.2.distance(hand))) {
                    let p = &self.pattern.pieces[self.pick.piece.unwrap()];
                    let n = p.count();
                    // the handle on the other side of the point: does it go straight on from this one?
                    let (o, end) = if far { ((e + 1) % n, false) } else { ((e + n - 1) % n, true) };
                    let mine = p.edge(e).bend.unwrap()[far as usize].normalize_or_zero();
                    self.smooth = p.edge(o).bend.filter(|b| b[end as usize].normalize_or_zero().dot(mine) < -0.995).map(|_| (o, end));
                    self.drag = Some(Drag::Handle(e, far));
                } else if let Some((i, k)) = self.button_under().filter(|_| self.tool == Tool::Move) {
                    self.pick = Pick { piece: Some(i), button: Some(k), ..Pick::default() };
                    self.drag = Some(Drag::Button);
                } else if let Some((i, k)) = self.knot_under().filter(|_| self.tool == Tool::Move) {
                    self.pick = Pick { piece: Some(i), knot: Some(k), edge: None, ..Pick::default() };
                    self.drag = Some(Drag::Knot);
                } else if let Some((i, e, t)) = self.edge_under() {
                    self.pick = Pick { piece: Some(i), knot: None, edge: Some(e), ..Pick::default() };
                    let g = self.pattern.pieces[i].edge(e);
                    self.drag = Some(if self.tool == Tool::Curve { Drag::Bend(t) } else { Drag::Edge(hand, g.a, g.b) });
                } else if let Some((i, k)) = self.line_under().filter(|_| self.tool == Tool::Move) {
                    self.pick = Pick { piece: Some(i), line: Some(k), ..Pick::default() };
                    self.tell_line();
                } else if let Some(i) = self.piece_under() {
                    self.pick = Pick { piece: Some(i), ..Pick::default() };
                    if self.tool == Tool::Move {
                        self.drag = Some(Drag::Piece(hand, self.pattern.pieces[i].middle()));
                    }
                } else {
                    self.pick = Pick::default();
                    self.drag = Some(Drag::Pan);
                }
            }
            Tool::Add => {
                if let Some((i, e, t)) = self.edge_under() {
                    self.before();
                    let k = self.pattern.pieces[i].split(e, t);
                    self.pick = Pick { piece: Some(i), knot: Some(k), edge: None, ..Pick::default() };
                    self.follow();
                    self.pattern.clean();
                    self.drag = Some(Drag::Knot);
                } else {
                    self.pick = Pick { piece: self.piece_under(), ..Pick::default() };
                }
            }
            Tool::Press | Tool::Stitch => {
                if let Some((i, k)) = self.line_under() {
                    self.pick = Pick { piece: Some(i), line: Some(k), ..Pick::default() };
                    self.tell_line();
                } else if let Some(i) = self.piece_under().or(self.edge_under().map(|e| e.0)) {
                    let at = self.snap(hand, None);
                    self.pick = Pick { piece: Some(i), ..Pick::default() };
                    self.drag = Some(Drag::Line(i, at));
                } else {
                    self.pick = Pick::default();
                    self.drag = Some(Drag::Pan);
                }
            }
            Tool::Button => {
                self.before();
                if let Some((i, k)) = self.button_under() {
                    self.pick = Pick { piece: Some(i), button: Some(k), ..Pick::default() };
                    self.drag = Some(Drag::Button);
                } else if let Some(i) = (0..self.pattern.pieces.len()).filter(|i| self.pattern.pieces[*i].holds(hand)).max_by_key(|i| (self.pattern.pieces[*i].layer, *i)) {
                    let at = self.snap(hand, None);
                    let p = &mut self.pattern.pieces[i];
                    let at = p.kept(at);
                    p.buttons.push(Button { at, wide: self.wide, colour: self.shade });
                    self.pick = Pick { piece: Some(i), button: Some(p.buttons.len() - 1), ..Pick::default() };
                    self.drag = Some(Drag::Button);
                    if self.pattern.beneath(i, at).is_some() { self.say = "it holds the piece under it too".into() }
                }
            }
            Tool::Trim | Tool::Down => {
                if let Some((i, e, _)) = self.edge_under() {
                    self.pick = Pick { piece: Some(i), edge: Some(e), ..Pick::default() };
                    self.before();
                    if self.tool == Tool::Trim {
                        let to = self.trim;
                        let k = self.pattern.pieces[i].edge_knot(e);
                        k.trim = if k.trim == to { Trim::None } else { to };
                    } else if self.pattern.seam_at(i, e).is_some() {
                        self.say = "that edge is in a seam already".into();
                    } else {
                        let under = self.pattern.beneath(i, self.pattern.pieces[i].edge(e).at(0.5)).is_some();
                        let k = self.pattern.pieces[i].edge_knot(e);
                        k.tack = !k.tack && under;
                        self.say = if k.tack { "sewn down" } else if under { "not sewn down any more" } else { "nothing lies under it: a pocket is drawn after what it goes on, or put in a higher layer" }.into();
                    }
                    self.after();
                } else if let Some(i) = self.piece_under() {
                    self.pick = Pick { piece: Some(i), ..Pick::default() };
                    if self.tool == Tool::Down { self.act(Do::Down) }
                } else {
                    self.pick = Pick::default();
                    self.drag = Some(Drag::Pan);
                }
            }
            Tool::Pin => {
                // (what was pinned to the body on the person)
                let r = NEAR / self.scale;
                if let Some((i, k)) = self.pattern.pieces.iter().enumerate().find_map(|(i, p)| p.held.iter().position(|q| q.at.distance(hand) < r).map(|k| (i, k))) {
                    self.before();
                    self.pattern.pieces[i].held.remove(k);
                    self.after();
                    self.say = "the pin is out".into();
                    return;
                }
                if let Some((i, k)) = self.knot_under() {
                    self.before();
                    let p = &mut self.pattern.pieces[i];
                    let own = p.own(k).0;
                    // (the first pin begins with the points it hung from by itself)
                    if !p.knots.iter().any(|k| k.pin) {
                        for h in p.hung() {
                            let o = p.own(h).0;
                            p.knots[o].pin = true;
                        }
                    }
                    p.knots[own].pin = !p.knots[own].pin;
                    self.pick = Pick { piece: Some(i), knot: Some(k), edge: None, ..Pick::default() };
                    self.after();
                } else {
                    self.pick = Pick { piece: self.piece_under(), ..Pick::default() };
                }
            }
            Tool::Elastic => {
                if let Some((i, e, _)) = self.edge_under() {
                    self.pick = Pick { piece: Some(i), knot: None, edge: Some(e), ..Pick::default() };
                    if self.pattern.pieces[i].elastic(e) > 0.999 {
                        self.elastic(0.8);
                    }
                    self.tell_elastic();
                } else {
                    self.pick = Pick::default();
                    self.drag = Some(Drag::Pan);
                }
            }
            Tool::Sew => {
                let Some((i, e, _)) = self.edge_under() else {
                    (self.thread, self.seam) = (None, None);
                    self.pick = Pick::default();
                    self.drag = Some(Drag::Pan);
                    return;
                };
                self.pick = Pick::default();
                // one more edge to the stretch that was clicked last
                if self.shift {
                    if let Some(r) = self.thread {
                        match self.pattern.longer(&r, i, e) {
                            Some(l) => self.thread = Some(l),
                            None => self.say = "only the edge next to it can be added".into(),
                        }
                        return;
                    }
                    if let Some(k) = self.seam {
                        let s = self.pattern.seams[k];
                        if let Some(b) = self.pattern.longer(&s.b, i, e) {
                            self.before();
                            for k in std::collections::BTreeSet::from_iter([Some(k), self.other_seam(k)].into_iter().flatten()).into_iter().rev() {
                                self.pattern.seams.remove(k);
                            }
                            self.seam = self.sew(s.a, b);
                            if let Some(n) = self.seam {
                                let m = self.other_seam(n);
                                [Some(n), m].into_iter().flatten().for_each(|n| self.pattern.seams[n].pleats = s.pleats);
                            }
                            self.after();
                            self.tell();
                        } else {
                            self.say = "only the edge next to it can be added".into();
                        }
                    }
                    return;
                }
                let on = self.pattern.seam_at(i, e);
                if let Some(a) = self.thread.take() {
                    let b = on.map_or(self.pattern.run(i, e), |o| o.1);
                    self.before();
                    self.seam = self.sew(a, b);
                    if self.seam.is_none() {
                        self.say = "an edge cannot be sewn to itself".into();
                    }
                    if self.hold == Hold::Flat {
                        self.hold = Hold::Hang;
                    }
                    self.after();
                    self.tell();
                } else if let Some((k, _)) = on {
                    self.seam = Some(k);
                    self.tell();
                } else {
                    self.seam = None;
                    self.thread = Some(self.pattern.run(i, e));
                }
            }
            Tool::Draw => {
                if self.pen.len() > 1 && self.to(self.pen[0].at).distance(Vec2::new(self.mouse.0, self.mouse.1)) < NEAR * 1.2 {
                    self.finish();
                } else {
                    let at = self.snap(hand, None);
                    if self.pen.last().is_none_or(|k| k.at.distance(at) > 0.004) {
                        self.pen.push(Knot { at, ..super::pattern::knot(0.0, 0.0) });
                        let n = self.pen.len();
                        // a curve that was begun at the last point ends here
                        if let Some(b) = n.checked_sub(2).and_then(|i| self.pen[i].bend.as_mut()) {
                            b[1] = Vec2::ZERO;
                        }
                        self.drag = Some(Drag::Pen);
                    }
                }
            }
            Tool::Box | Tool::Round => {
                let at = self.snap(hand, None);
                self.drag = Some(Drag::Span(at));
            }
        }
    }
    pub fn up(&mut self) {
        if let Some(Drag::Span(from)) = self.drag {
            let (a, b) = self.spanned(from);
            if (b - a).min_element() > 0.01 {
                self.add(if self.tool == Tool::Box { Piece::square(a, b) } else { Piece::round(a, b) });
            }
        }
        if let Some(Drag::Line(i, from)) = self.drag {
            let h = self.hand();
            let to = Vec2::new(self.lines.0.unwrap_or(h.x), self.lines.1.unwrap_or(h.y));
            let p = &self.pattern.pieces[i];
            if from.distance(to) > 0.01 && p.holds((from + to) * 0.5) {
                let (a, b) = (p.kept(from), p.kept(to));
                self.before();
                let l = &mut self.pattern.pieces[i].lines;
                l.push(Line { a, b, press: if self.tool == Tool::Press { 90.0 } else { 0.0 } });
                self.pick = Pick { piece: Some(i), line: Some(l.len() - 1), ..Pick::default() };
                self.tell_line();
            }
        }
        self.drag = None;
        self.lines = (None, None);
        self.after();
    }
    fn sew(&mut self, a: Run, b: Run) -> Option<usize> {
        if self.both { self.pattern.sew_both(a, b) } else { self.pattern.sew(a, b) }
    }
    // elastic in the picked edge; 1 takes it out
    fn elastic(&mut self, share: f32) {
        if let (Some(i), Some(e)) = (self.pick.piece, self.pick.edge) {
            self.before();
            self.pattern.pieces[i].set_pull(e, share);
            self.after();
        }
    }
    fn tell_elastic(&mut self) {
        if let (Some(i), Some(e)) = (self.pick.piece, self.pick.edge) {
            let p = &self.pattern.pieces[i];
            let (cm, k) = (p.edge(e).long() * 100.0, p.elastic(e));
            self.say = if k < 0.999 { format!("elastic: {cm:.1} cm of cloth pulled in to {:.1} cm ({:.0} %).  Type another percentage and press Enter", cm * k, k * 100.0) } else { "no elastic here".into() };
        }
    }
    // the longer side of the picked seam in pleats, so many; 0: gathered
    fn pleat(&mut self, n: i32) {
        let Some(k) = self.seam.filter(|k| *k < self.pattern.seams.len()) else { return };
        if n != 0 && self.pattern.share(&self.pattern.seams[k]) > 0.95 {
            self.say = "both sides are as long as each other: make one longer first (click its edge with V and type its length)".into();
            return;
        }
        self.before();
        for k in [Some(k), self.other_seam(k)].into_iter().flatten() {
            self.pattern.seams[k].press &= n != 0;
            self.pattern.seams[k].pleats = n.clamp(-super::pattern::MOST, super::pattern::MOST);
        }
        self.after();
        self.seam = Some(k);
        self.tell();
    }
    // how long both sides of the picked seam are: if they differ, one is gathered or stretched
    fn tell(&mut self) {
        if let Some(s) = self.seam.and_then(|k| self.pattern.seams.get(k)) {
            let (a, b) = (self.pattern.long(&s.a) * 100.0, self.pattern.long(&s.b) * 100.0);
            let (n, k) = (s.pleats.unsigned_abs(), a.max(b) / a.min(b).max(0.1));
            let how = if k < 1.05 { "".into() }
                else if n > 0 { format!(".  {n} pleats, {:.1} cm wide and {:.1} cm deep.  Type another number, Shift+P: they lie the other way, K: {}, P: gathers", a.min(b) / n as f32, (a - b).abs() / n as f32 / 2.0, if s.press { "ironed in, now" } else { "iron them in" }) }
                else if k < 1.15 { ".  The longer side is eased into the shorter one".into() }
                else { format!(".  Gathered, {k:.1} times as full.  P: pleats") };
            self.say = format!("sewn: {a:.1} cm to {b:.1} cm{how}");
        }
    }
    fn spanned(&self, from: Vec2) -> (Vec2, Vec2) {
        let h = self.hand();
        let half = |v: f32| if self.shift { v } else { (v * 200.0).round() / 200.0 };
        let mut to = Vec2::new(self.lines.0.unwrap_or(half(h.x)), self.lines.1.unwrap_or(half(h.y)));
        if self.ctrl {
            let d = to - from;
            let s = d.abs().max_element();
            to = from + Vec2::new(s * d.x.signum(), s * d.y.signum());
        }
        (from.min(to), from.max(to))
    }
    fn add(&mut self, p: Piece) {
        self.before();
        let (n, mut p) = (self.pattern.pieces.len(), p);
        let mut other = None;
        if self.both {
            let (c, (lo, hi)) = (p.centre(), p.span());
            if lo.x < c - 0.005 && hi.x > c + 0.005 {
                // over the middle: the same on both sides, if it nearly is
                let off = c - p.middle().x;
                let mut q = p.clone();
                q.shift(Vec2::new(off, 0.0));
                if off.abs() < 0.02 && q.fold_on(None).is_ok() && (q.area() / p.area() - 1.0).abs() < 0.04 { p = q }
            } else if let Some(e) = (0..p.count()).find(|e| { let g = p.edge(*e); g.bend.is_none() && (g.a.x - c).abs() < 0.005 && (g.b.x - c).abs() < 0.005 }) {
                // one half, drawn up to the middle: the other half hangs on to it
                if p.fold_on(Some(e)).is_err() { other = Some(p.mirrored(c)) }
            } else {
                other = Some(p.mirrored(c));
            }
        }
        let mate = other.is_some();
        self.pattern.pieces.push(p);
        self.pattern.pieces.extend(other);
        self.pick = Pick { piece: Some(n), ..Pick::default() };
        self.after();
        if mate { self.say = "drawn on both sides: what you change on one changes on the other".into() }
        self.tool = Tool::Move;
    }
    // the outline that is being drawn is closed
    fn finish(&mut self) {
        let mut l = std::mem::take(&mut self.pen);
        if l.len() < 3 && !(l.len() == 2 && l.iter().any(|k| k.bend.is_some())) {
            self.say = "a piece needs three points".into();
            self.pen = l;
            return;
        }
        // the last edge: a curve if it was drawn out of the last point, or if the first point was begun as one
        let n = l.len();
        let (a, b) = (l[n - 1].at, l[0].at);
        l[n - 1].bend = match (l[n - 1].bend, l[0].bend) {
            (None, None) => None,
            (Some(x), None) => Some([x[0], (a - b) / 3.0]),
            (None, Some(_)) => None,
            (Some(x), Some(y)) => Some([x[0], -y[0]]),
        };
        self.add(Piece::new(l));
        self.drag = None;
    }
    pub fn wheel(&mut self, dy: f32) {
        if self.mouse.0 > COL {
            let at = self.hand();
            self.scale = (self.scale * 1.14f32.powf(dy)).clamp(60.0, 6000.0);
            self.mid += at - self.hand();
        }
    }

    // ---- the keys. False: not one of the board's
    pub fn key(&mut self, k: K, text: &str) -> bool {
        if self.drag.is_some() {
            return true;
        }
        if let Some(t) = &mut self.naming {
            match k {
                K::Enter | K::NumpadEnter => {
                    let to = t.trim().to_string();
                    self.naming = None;
                    if to.is_empty() || to == self.name {
                    } else if std::path::Path::new(&file(&to)).exists() {
                        self.say = format!("there is a design called {to} already");
                    } else {
                        // (it may not have been written yet)
                        let _ = std::fs::rename(file(&self.name), file(&to));
                        self.outfit.iter_mut().filter(|n| **n == self.name).for_each(|n| *n = to.clone());
                        self.name = to;
                        self.save();
                        self.look_for();
                        self.wears();
                    }
                }
                K::Escape => self.naming = None,
                K::Backspace => { t.pop(); }
                _ if t.chars().count() < 24 => t.extend(text.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))),
                _ => {}
            }
            return true;
        }
        if let Some(t) = &mut self.typing {
            match k {
                K::Enter | K::NumpadEnter | K::Tab => {
                    let cm = t.replace(',', ".").parse::<f32>();
                    self.typing = None;
                    if self.tool == Tool::Sew && self.seam.is_some() {
                        if let Ok(n) = cm {
                            let way = self.seam.and_then(|k| self.pattern.seams.get(k)).map_or(1, |s| if s.pleats < 0 { -1 } else { 1 });
                            self.pleat(n.round() as i32 * way);
                        }
                    } else if self.tool == Tool::Elastic {
                        if let Ok(k) = cm {
                            self.elastic(if k >= 100.0 { 1.0 } else { (k / 100.0).max(0.3) });
                            self.tell_elastic();
                        }
                    } else if let (Ok(n), Some(i), Some(k)) = (cm.clone(), self.pick.piece, self.pick.line) {
                        self.before();
                        if let Some(l) = self.pattern.pieces[i].lines.get_mut(k).filter(|l| l.press != 0.0) {
                            l.press = n.clamp(5.0, 175.0) * l.press.signum();
                        }
                        self.after();
                        self.tell_line();
                    } else if let (Ok(n), Some(i), Some(k)) = (cm.clone(), self.pick.piece, self.pick.button) {
                        self.before();
                        self.wide = (n / 1000.0).clamp(0.006, 0.04);
                        if let Some(b) = self.pattern.pieces[i].buttons.get_mut(k) { b.wide = self.wide }
                        self.after();
                    } else if let (Ok(cm), Some(i), Some(e)) = (cm, self.pick.piece, self.pick.edge) {
                        self.before();
                        if !self.pattern.pieces[i].stretch(e, cm / 100.0) {
                            self.say = "that edge cannot be made that long".into();
                        }
                        self.after();
                    }
                }
                K::Escape => self.typing = None,
                K::Backspace => { t.pop(); }
                _ if t.len() < 6 => t.extend(text.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ','))),
                _ => {}
            }
            return true;
        }
        if self.ctrl {
            match k {
                K::KeyZ if !self.pen.is_empty() => { self.pen.pop(); }
                K::KeyZ => self.act(if self.shift { Do::Redo } else { Do::Undo }),
                K::KeyY => self.act(Do::Redo),
                K::KeyD | K::KeyC => self.act(Do::Copy),
                _ => return false,
            }
            return true;
        }
        if text.chars().all(|c| c.is_ascii_digit()) && !text.is_empty() {
            if self.pick.edge.is_some() || self.pick.line.is_some() || self.pick.button.is_some() || self.tool == Tool::Sew && self.seam.is_some() {
                self.typing = Some(text.into());
            } else {
                self.say = "click an edge first, then type its length".into();
            }
            return true;
        }
        match k {
            K::Escape if !self.pen.is_empty() => self.pen.clear(),
            K::Escape if self.thread.is_some() || self.seam.is_some() => (self.thread, self.seam) = (None, None),
            K::Escape if self.pick != Pick::default() || self.tool != Tool::Move => (self.pick, self.tool) = (Pick::default(), Tool::Move),
            K::Escape | K::KeyT => self.act(Do::Leave),
            K::Enter | K::NumpadEnter if !self.pen.is_empty() => self.finish(),
            K::Backspace if !self.pen.is_empty() => { self.pen.pop(); }
            K::Delete | K::Backspace => self.act(Do::Delete),
            K::KeyF => self.act(Do::Fold),
            K::KeyM => self.act(Do::Mirror),
            K::KeyX => self.act(Do::Across),
            K::KeyG => self.act(Do::Close),
            K::KeyP => match self.seam.and_then(|k| self.pattern.seams.get(k)).copied() {
                // (about 5 cm of what is seen to a pleat, to begin with)
                Some(s) => self.pleat(if self.shift { -s.pleats } else if s.pleats != 0 { 0 } else { (self.pattern.long(&s.a).min(self.pattern.long(&s.b)) / 0.05).round().max(1.0) as i32 }),
                None => self.say = "pleats: click a seam first, with the sewing tool (S)".into(),
            },
            K::KeyI => self.act(Do::Straight),
            // (a seam in pleats is picked: they are ironed in, or not)
            K::KeyK if self.tool == Tool::Sew && self.seam.is_some_and(|k| self.pattern.seams.get(k).is_some_and(|s| s.pleats != 0)) => self.act(Do::Pleats(2)),
            K::KeyR => self.act(Do::Twist),
            K::KeyQ => self.act(Do::Turn(1)),
            K::KeyE => self.act(Do::Turn(-1)),
            K::KeyL => self.act(Do::Stuff((self.look().stuff + 1) % FABRICS.len())),
            K::Tab => self.act(Do::Tab((self.tab + 1) % TABS.len())),
            K::Home => self.whole(),
            K::Space => {
                let l = [Hold::Flat, Hold::Hang, Hold::Loose];
                self.act(Do::Hold(l[(l.iter().position(|h| *h == self.hold).unwrap_or(0) + 1) % 3]));
            }
            K::ArrowLeft | K::ArrowRight | K::ArrowUp | K::ArrowDown => if let Some(i) = self.pick.piece {
                let far = if self.shift { 0.001 } else { 0.005 };
                let by = Vec2::new((k == K::ArrowRight) as i32 as f32 - (k == K::ArrowLeft) as i32 as f32, (k == K::ArrowUp) as i32 as f32 - (k == K::ArrowDown) as i32 as f32) * far;
                self.before();
                let p = &mut self.pattern.pieces[i];
                match self.pick.knot { Some(n) => p.put(n, p.at(n) + by), None => p.shift(by) }
                self.after();
            },
            _ => match TOOLS.iter().position(|t| t.2 == k) {
                Some(i) => self.act(Do::Tool(i)),
                None => return false,
            },
        }
        true
    }

    fn act(&mut self, d: Do) {
        // what says something about the look, and what is no change of the pattern
        match d {
            Do::Tab(t) => return self.tab = t,
            Do::Which(k) => return self.which = k,
            Do::Swatch(k) => {
                self.before();
                self.paint(swatch(k));
                return self.after();
            }
            Do::Print(k) => {
                self.before();
                self.dye(|l| l.print = k);
                return self.after();
            }
            Do::Stuff(k) => {
                self.before();
                if self.pick.piece.is_none() {
                    self.pattern.stuff = k;
                }
                self.dye(|l| {
                    // (its own colour goes with the fabric until somebody picks another)
                    let own = l.colour == Look::plain(l.stuff).colour;
                    l.stuff = k;
                    if own { l.colour = Look::plain(k).colour }
                });
                return self.after();
            }
            Do::Slide(_) => return,
            Do::Trim(k) => {
                self.trim = TRIMS[k].0;
                if let (Some(i), Some(e)) = (self.pick.piece, self.pick.edge) {
                    self.before();
                    self.pattern.pieces[i].edge_knot(e).trim = self.trim;
                    self.after();
                } else {
                    self.tool = Tool::Trim;
                }
                return;
            }
            Do::Pleats(how) => {
                let Some(k) = self.seam.filter(|k| *k < self.pattern.seams.len()) else {
                    self.say = "click a seam first, with the sewing tool (S)".into();
                    return;
                };
                let s = self.pattern.seams[k];
                let most = (self.pattern.long(&s.a).min(self.pattern.long(&s.b)) / 0.05).round().max(1.0) as i32;
                self.pleat(if how == 0 { 0 } else if s.pleats != 0 { s.pleats } else { most });
                if self.pattern.seams[k].pleats != 0 && how > 0 {
                    self.before();
                    let to = if how == 2 && s.pleats != 0 { !s.press } else { how == 2 };
                    [Some(k), self.other_seam(k)].into_iter().flatten().for_each(|k| self.pattern.seams[k].press = to);
                    self.after();
                    self.seam = Some(k);
                    self.tell();
                }
                return;
            }
            Do::Both => {
                self.both = !self.both;
                self.say = if self.both { "both sides at once: what is drawn, changed or sewn on one side is on the other too" } else { "every side for itself" }.into();
                return;
            }
            Do::Fit => return self.fit = !self.fit,
            Do::Under(_) | Do::Dye(_) => {
                match d { Do::Under(k) => self.base.how = k, Do::Dye(k) => self.base.colour = k, _ => {} }
                if self.keep {
                    if let Err(e) = self.base.save() { self.say = format!("not saved: {e}") }
                }
                return self.fresh = true;
            }
            Do::Close => {
                self.before();
                let there = |q: Vec2| on_person(&self.shadow, q);
                let n = self.pattern.close(&there);
                (self.thread, self.seam) = (None, None);
                self.after();
                self.say = match n { 0 => "nothing more that meets: put the edges beside each other, or sew them by hand (S)".into(), 1 => "one seam sewn".into(), n => format!("{n} seams sewn") };
                return;
            }
            Do::Finish(how) => {
                let (Some(i), Some(e)) = (self.pick.piece, self.pick.edge) else {
                    self.say = "click an edge where the cloth ends first: a hem, a wrist, a neck".into();
                    return;
                };
                self.before();
                let both = self.both;
                let done = self.pattern.finish(i, e, how, both);
                match done {
                    Ok(l) => {
                        let on = self.pattern.pieces[i].trim(e) == Trim::Hem;
                        self.say = match (how, l.len()) {
                            (Finish::Hem, _) => if on { "hemmed all round. Once more: off again" } else { "no hem any more" }.into(),
                            _ => { self.pick = Pick { piece: l.first().copied(), ..Pick::default() }; format!("sewn on all round, {} pieces. Its fabric and colour are under Cloth", l.len()) }
                        };
                    }
                    Err(e) => self.say = e.into(),
                }
                // (it did both sides already)
                let pick = std::mem::take(&mut self.pick);
                self.after();
                self.pick = pick;
                return;
            }
            Do::Name => return self.naming = Some(self.name.clone()),
            Do::Twin => {
                let n = (2..).map(|n| format!("{} {n}", self.name.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' '))).find(|n| !self.files.contains(n)).unwrap();
                self.name = n;
                (self.back, self.ahead) = (vec![], vec![]);
                self.save();
                self.fresh = true;
                return;
            }
            Do::Also(k) => {
                let Some(n) = self.files.get(k).cloned() else { return };
                if self.outfit.contains(&n) { self.outfit.retain(|o| *o != n) } else {
                    // (this one is worn as well: it has its place from now on, under what comes)
                    if !self.outfit.contains(&self.name) { self.outfit.push(self.name.clone()) }
                    if n != self.name { self.outfit.push(n) }
                }
                return self.wears();
            }
            Do::Town => {
                self.save();
                (self.hold, self.fresh) = (Hold::Hang, true);
                self.game = Some(true);
                self.say = "being made ready for the townspeople".into();
                return;
            }
            Do::Game => {
                if !self.outfit.contains(&self.name) && !self.pattern.pieces.is_empty() {
                    self.outfit.push(self.name.clone());
                }
                self.save();
                self.wears();
                (self.hold, self.fresh) = (Hold::Hang, true);
                self.game = Some(false);
                self.say = "being made ready for the game".into();
                return;
            }
            _ => {}
        }
        // the picked line or button
        if let (Do::Delete | Do::Twist, Some(i)) = (d, self.pick.piece) {
            if let Some(k) = self.pick.line.filter(|k| *k < self.pattern.pieces[i].lines.len()) {
                self.before();
                if d == Do::Delete {
                    self.pattern.pieces[i].lines.remove(k);
                    self.pick.line = None;
                } else {
                    self.pattern.pieces[i].lines[k].press *= -1.0;
                }
                self.after();
                return self.tell_line();
            }
            if let (Some(k), Do::Delete) = (self.pick.button.filter(|k| *k < self.pattern.pieces[i].buttons.len()), d) {
                self.before();
                self.pattern.pieces[i].buttons.remove(k);
                self.pick.button = None;
                return self.after();
            }
        }
        if d == Do::Delete && self.tool == Tool::Elastic && self.pick.edge.is_some() {
            self.elastic(1.0);
            return self.tell_elastic();
        }
        // the picked seam
        if let (Some(k), Do::Delete | Do::Twist) = (self.seam.filter(|k| *k < self.pattern.seams.len()), d) {
            self.before();
            let both = std::collections::BTreeSet::from_iter([Some(k), self.other_seam(k)].into_iter().flatten());
            for k in both.into_iter().rev() {
                if d == Do::Delete {
                    self.pattern.seams.remove(k);
                    self.seam = None;
                } else {
                    self.pattern.seams[k].turn ^= true;
                }
            }
            return self.after();
        }
        if d == Do::Twist {
            self.say = "click a seam first, with the sewing tool".into();
            return;
        }
        // (what follows can renumber them)
        if !matches!(d, Do::Hold(_)) {
            (self.thread, self.seam) = (None, None);
        }
        let i = self.pick.piece;
        if !matches!(d, Do::Tool(_)) {
            self.pen.clear();
        }
        let Some(i) = i.or(match d { Do::Fold | Do::Mirror | Do::Copy | Do::Across | Do::Turn(_) | Do::Straight | Do::Delete | Do::Layer(_) | Do::Down => None, _ => Some(0) }) else {
            self.say = "click a piece first".into();
            return;
        };
        match d {
            Do::Tool(t) => {
                self.tool = TOOLS[t].0;
                if self.tool != Tool::Draw { self.pen.clear() }
                return;
            }
            Do::Undo => return self.undo(false),
            Do::Redo => return self.undo(true),
            Do::Hold(h) => {
                (self.hold, self.fresh) = (h, true);
                return;
            }
            Do::New => {
                let n = (1..).find(|n| !self.files.contains(&format!("design {n}")) && self.name != format!("design {n}")).unwrap();
                (self.name, self.pattern) = (format!("design {n}"), Pattern { stuff: self.pattern.stuff, ..Pattern::new() });
                self.outfit.retain(|o| self.files.contains(o));
                (self.back, self.ahead, self.pick) = (vec![], vec![], Pick::default());
                return self.changed();
            }
            Do::Open(k) => {
                if let Some(f) = self.files.get(k).cloned() { self.load(&f); }
                return;
            }
            Do::Leave => {
                self.open = false;
                return;
            }
            _ => {}
        }
        self.before();
        let mate = self.mate();
        let all = &mut self.pattern;
        let l = &mut all.pieces;
        match d {
            Do::Fold => {
                let mut i = i;
                if let Err(e) = all.fold(i, self.pick.edge) {
                    self.say = e.into();
                } else if let Some(j) = mate.filter(|_| { let p = &all.pieces[i]; p.fold.is_some_and(|f| (f - p.centre()).abs() < 0.005) }) {
                    // (its other half is part of it now)
                    all.remove(j);
                    i -= (i > j) as usize;
                }
                self.pick = Pick { piece: Some(i), ..Pick::default() };
            }
            Do::Mirror => {
                // over the middle of the person; what lies on the middle gets its twin beside it
                let x = if l[i].back() { BACK } else { 0.0 };
                let (a, b) = l[i].span();
                // (one like it is there already: that becomes its mirror image)
                if all.partner(i).is_some() {
                    self.say = "its mirror image is there already".into();
                    self.held = None;
                    return;
                }
                if (a.x > x - 0.005 || b.x < x + 0.005) && all.match_sides(i).is_some() {
                    self.pick = Pick { piece: Some(i), ..Pick::default() };
                    self.say = "the other side is its mirror image now".into();
                    return self.after();
                }
                let l = &mut all.pieces;
                let p = l[i].mirrored(if a.x < x - 0.005 && b.x > x + 0.005 { b.x + 0.015 } else { x });
                self.pick = Pick { piece: Some(all.like(i, p, true)), ..Pick::default() };
            }
            Do::Copy => {
                let mut p = l[i].clone();
                p.shift(Vec2::new(0.03, -0.03));
                self.pick = Pick { piece: Some(all.like(i, p, false)), ..Pick::default() };
            }
            Do::Across => {
                // the same cut for the other side of the body: seen from behind, left and right change places
                let p = l[i].mirrored(BACK * 0.5);
                let q = mate.map(|j| (j, l[j].mirrored(BACK * 0.5)));
                self.pick = Pick { piece: Some(all.like(i, p, false)), ..Pick::default() };
                if let Some((j, q)) = q { all.like(j, q, false); }
            }
            Do::Turn(by) => {
                if !l[i].turn((by as f32 * if self.shift { 1.0 } else { 15.0 }).to_radians()) {
                    self.say = "same both sides is on: its line is upright".into();
                }
            }
            Do::Straight => match self.pick.edge {
                Some(e) => l[i].shape(e, None),
                None => self.say = "click an edge first".into(),
            },
            Do::Delete => match self.pick.knot {
                Some(k) => {
                    if all.drop_knot(i, k) { if let Some(j) = mate { all.drop_knot(j, k); } self.pick.knot = None } else { self.say = "this point is needed".into() }
                }
                None => {
                    all.remove(i);
                    if let Some(j) = mate { all.remove(j - (j > i) as usize) }
                    self.pick = Pick::default();
                }
            },
            Do::Layer(by) => {
                l[i].layer = (l[i].layer + by).clamp(0, 9);
                self.say = format!("layer {}: {}", l[i].layer, if l[i].layer == 0 { "next to the skin" } else { "over everything in a lower one" });
            }
            Do::Down => {
                let top = (0..l[i].count()).max_by(|a, b| l[i].edge(*a).at(0.5).y.total_cmp(&l[i].edge(*b).at(0.5).y)).unwrap();
                let to = !(0..l[i].count()).any(|e| l[i].tacked(e));
                let under: Vec<bool> = (0..all.pieces[i].count()).map(|e| all.beneath(i, all.pieces[i].edge(e).at(0.5)).is_some()).collect();
                if to && !under.iter().enumerate().any(|(e, u)| *u && e != top) {
                    self.say = "nothing lies under it: a pocket is drawn after what it goes on, or put in a higher layer".into();
                } else {
                    for e in 0..all.pieces[i].count() { let k = all.pieces[i].edge_knot(e); k.tack = to && e != top && under[e] }
                    self.say = if to { "sewn down all round, open at the top" } else { "not sewn down any more" }.into();
                }
            }
            _ => {}
        }
        self.after();
    }

    // ---- painting
    // the column: what a click there does, where it is, what is written on it. No action: a heading
    fn rows(&self) -> Vec<(Option<Do>, [f32; 4], String)> {
        let mut o: Vec<(Option<Do>, [f32; 4], String)> = vec![];
        let mut y = 42.0;
        let mut put = |head: &str, per: usize, l: Vec<(Do, String)>| {
            if !head.is_empty() {
                o.push((None, [8.0, y, COL - 8.0, y + 20.0], head.into()));
                y += 22.0;
            }
            let w = (COL - 16.0) / per as f32;
            let n = l.len();
            for (i, (d, s)) in l.into_iter().enumerate() {
                let (cx, cy) = ((i % per) as f32, (i / per) as f32);
                o.push((Some(d), [8.0 + cx * w + 1.5, y + cy * 26.0, 8.0 + (cx + 1.0) * w - 1.5, y + cy * 26.0 + 23.0], s));
            }
            y += n.div_ceil(per) as f32 * 26.0 + 6.0;
        };
        let s = |s: &str| s.to_string();
        put("", 4, TABS.iter().enumerate().map(|(i, t)| (Do::Tab(i), s(t))).collect());
        let colours = |put: &mut dyn FnMut(&str, usize, Vec<(Do, String)>)| {
            put("", 8, (0..32).map(|i| (Do::Swatch(i), String::new())).collect());
            put("", 1, (0..3).map(|i| (Do::Slide(i), String::new())).collect());
        };
        match self.tab {
            0 => {
                put("", 2, vec![(Do::Both, s(if self.both { "both sides: on" } else { "both sides: off" })), (Do::Close, s("G  sew all"))]);
                put("", 1, vec![(Do::Fit, s(if self.fit { "fit marks on the person: on" } else { "fit marks on the person: off" }))]);
                put("Tools", 2, TOOLS.iter().enumerate().map(|(i, t)| (Do::Tool(i), s(t.1))).collect());
                put("The picked piece", 2, vec![(Do::Fold, s("F  same sides")), (Do::Mirror, s("M  mirror copy")), (Do::Across, s("X  front / back")), (Do::Copy, s("Ctrl+D  copy")), (Do::Turn(1), s("Q  turn left")), (Do::Turn(-1), s("E  turn right")), (Do::Straight, s("I  straight")), (Do::Delete, s("Del  remove"))]);
                put(if self.pick.piece.is_some() { "How it fits" } else { "How all of it fits" }, 1, vec![(Do::Slide(6), String::new())]);
                put("Layer (over and under)", 2, vec![(Do::Layer(-1), s("lower")), (Do::Layer(1), s("higher"))]);
            }
            1 => {
                put(if self.pick.piece.is_some() { "Fabric of the picked piece   L" } else { "Fabric of all pieces   L" }, 3, FABRICS.iter().enumerate().map(|(i, f)| (Do::Stuff(i), s(f.name))).collect());
                put("Print", 3, PRINTS.iter().enumerate().map(|(i, f)| (Do::Print(i), s(f))).collect());
                put("", 1, (3..5).map(|i| (Do::Slide(i), String::new())).collect());
                put("Colour", 2, vec![(Do::Which(0), s("cloth")), (Do::Which(1), s("print, thread"))]);
                colours(&mut put);
            }
            2 => {
                put("Along the picked edge   H", 3, TRIMS.iter().enumerate().filter(|t| t.1.0 != Trim::Hem).map(|(i, t)| (Do::Trim(i), s(t.1))).collect());
                put("Finish the opening there", 3, vec![(Do::Finish(Finish::Hem), s("hem")), (Do::Finish(Finish::Rib), s("rib cuff")), (Do::Finish(Finish::Collar), s("collar"))]);
                put("Longer side of a seam", 3, vec![(Do::Pleats(0), s("gathered")), (Do::Pleats(1), s("pleats")), (Do::Pleats(2), s("pressed"))]);
                put("On the piece", 3, vec![(Do::Tool(9), s("crease")), (Do::Tool(10), s("stitches")), (Do::Tool(11), s("button"))]);
                put("", 1, vec![(Do::Down, s("Y  sew it down as a pocket"))]);
                put("Buttons", 1, vec![(Do::Slide(5), String::new())]);
                colours(&mut put);
            }
            _ => {
                put("This design", 1, vec![(Do::Name, format!("rename: {}", self.naming.as_ref().map_or(self.name.clone(), |n| format!("{n}_"))))]);
                put("", 2, vec![(Do::New, s("new")), (Do::Twin, s("copy"))]);
                if !self.files.is_empty() {
                    let from = self.files.len().saturating_sub(11);
                    put("Open it      Wear it too, over the rest", 2, self.files.iter().enumerate().skip(from).flat_map(|(i, f)| [(Do::Open(i), f.chars().take(14).collect()), (Do::Also(i), self.outfit.iter().position(|o| o == f).map_or("wear".into(), |k| format!("worn, {}", k + 1)))]).collect());
                }
                put("Underwear", 4, [(3, "none"), (0, "auto"), (1, "full"), (2, "small")].map(|(i, t)| (Do::Under(i), s(t))).to_vec());
                put("", 8, (0..BASES.len()).map(|i| (Do::Dye(i), String::new())).collect());
                put("", 1, vec![(Do::Game, s("Wear it in the game"))]);
                if super::worn::TOWN {
                    put("", 1, vec![(Do::Town, s("Give it to the townspeople"))]);
                }
            }
        }
        put("On the person   Space", 3, [(Hold::Flat, "flat"), (Hold::Hang, "wear"), (Hold::Loose, "let go")].map(|h| (Do::Hold(h.0), s(h.1))).to_vec());
        put("", 3, vec![(Do::Undo, s("undo")), (Do::Redo, s("redo")), (Do::Leave, s("T  back"))]);
        o
    }
    fn over(&self, b: &[f32; 4]) -> bool {
        self.mouse.0 >= b[0] && self.mouse.0 < b[2] && self.mouse.1 >= b[1] && self.mouse.1 < b[3]
    }

    // a stretch of outline as a chain of short lines
    fn stretch(&self, r: &Run) -> Vec<Vec2> {
        self.pattern.edges(r).iter().flat_map(|e| self.pattern.pieces[r.piece].edge(*e).line(24)).collect()
    }
    // the whole board, `w` pixels wide
    pub fn draw(&mut self, ui: &mut ui::Panel, buf: &mut [u32], w: usize, h: usize, info: &str) {
        self.background(w, h);
        buf.copy_from_slice(&self.paper);
        let rect = ui::Panel::rect;
        let px = |v: Vec2| self.to(v);
        for (x, s) in [(0.0, "front"), (BACK, "back")] {
            let p = px(Vec2::new(x, 0.0));
            ui.text(buf, w, h, p.x - 14.0, (p.y + 22.0).min(h as f32 - 34.0), 13, s, [138, 146, 160]);
        }
        let c = FABRICS[self.pattern.stuff].colour.map(|c| ((c.powf(1.0 / 2.2) * 215.0 + 30.0) as u8).min(235));
        let mate = self.mate();
        let spots = |p: &Piece| -> Vec<Vec2> { p.outline().iter().map(|q| px(*q)).collect() };
        for i in self.order().into_iter().rev() {
            let p = &self.pattern.pieces[i];
            let on = Some(i) == self.pick.piece;
            let bad = self.faults.get(i).copied().flatten();
            let l = spots(p);
            let look = self.pattern.look(i);
            let (lo, hi) = p.span();
            let (ink, eased) = (Ink::new(&look, lo, hi, self.scale), p.eased());
            fill(buf, w, h, &l, |x, y| if bad.is_some() { [190, 60, 52] } else { let q = self.from((x, y)); ink.at(eased(q), q.y) }, if on { 0.90 } else { 0.74 });
            let col = if on { [255, 244, 230] } else if mate == Some(i) { [244, 190, 140] } else { [196, 202, 212] };
            for k in 0..l.len() {
                line(buf, w, h, l[k], l[(k + 1) % l.len()], if on { 1.9 } else { 1.3 }, col, 1.0);
            }
            if let Some(f) = p.fold {
                let (a, b) = p.span();
                dashes(buf, w, h, px(Vec2::new(f, a.y)), px(Vec2::new(f, b.y)), [240, 196, 120]);
            }
            if on {
                if let Some(e) = self.pick.edge {
                    for (e, a) in [(Some(e), 1.0), (p.twin(e), 0.5)] {
                        if let Some(e) = e {
                            let l = p.edge(e).line(32);
                            l.windows(2).for_each(|s| line(buf, w, h, px(s[0]), px(s[1]), 3.2, [240, 146, 82], a));
                        }
                    }
                }
            }
            // elastic: a zigzag along the edge
            for (e, g) in p.edges().enumerate().filter(|e| p.elastic(e.0) < 0.999) {
                let l = g.line(48);
                let n = ((g.long() * self.scale / 5.0) as usize).clamp(4, 400);
                let at = |i: usize| {
                    let t = i as f32 / n as f32;
                    let way = (px(share(&l, (t + 0.02).min(1.0))) - px(share(&l, (t - 0.02).max(0.0)))).normalize_or(Vec2::X);
                    px(share(&l, t)) + way.perp() * if i % 2 == 0 { 4.0 } else { -4.0 }
                };
                (0..n).for_each(|i| line(buf, w, h, at(i), at(i + 1), 1.5, [255, 214, 120], 1.0));
            }
            // what is sewn along an edge, or down on what is under it
            for (e, g) in p.edges().enumerate() {
                let (t, down) = (p.trim(e), p.tacked(e));
                if t == Trim::None && !down {
                    continue;
                }
                let l = g.line(48);
                let n = ((g.long() * self.scale / 9.0) as usize).clamp(3, 300);
                for k in 0..n {
                    let at = |t: f32| px(share(&l, ((k as f32 + t) / n as f32).clamp(0.0, 1.0)));
                    let (a, b) = (at(0.15), at(0.75));
                    let mut side = (b - a).perp().normalize_or_zero();
                    if self.from(((a + side * 4.0).x, (a + side * 4.0).y)).distance(p.middle()) > self.from(((a - side * 4.0).x, (a - side * 4.0).y)).distance(p.middle()) { side = -side }
                    match t {
                        Trim::Stitch => line(buf, w, h, a + side * 4.0, b + side * 4.0, 1.3, look.second, 1.0),
                        Trim::Double => [3.0, 7.0].iter().for_each(|d| line(buf, w, h, a + side * *d, b + side * *d, 1.3, look.second, 1.0)),
                        Trim::Zip => line(buf, w, h, a - side * 4.0, a + side * 4.0, 2.2, [220, 218, 208], 1.0),
                        Trim::Piping => line(buf, w, h, at(0.0), at(1.0), 5.0, look.second, 1.0),
                        Trim::Hem => [0.0, 0.018].iter().for_each(|d| { let d = side * (*d * self.scale); if d.length() > 0.0 { line(buf, w, h, a + d, b + d, 1.3, look.second, 1.0) } else { line(buf, w, h, at(0.0), at(1.0), 3.4, [214, 220, 230], 0.8) } }),
                        Trim::None => {}
                    }
                    if down { line(buf, w, h, a - (b - a).perp() * 0.5, b + (b - a).perp() * 0.5, 1.2, [120, 230, 150], 0.9) }
                }
            }
            for (k, l) in p.all_lines().iter().enumerate() {
                let hot = on && self.pick.line.is_some_and(|n| p.lines.get(n).is_some_and(|m| (m.a == l.a && m.b == l.b) || p.fold.is_some() && p.kept(l.a) == m.a && p.kept(l.b) == m.b));
                let _ = k;
                let (a, b) = (px(l.a), px(l.b));
                if l.press == 0.0 { dashes(buf, w, h, a, b, if hot { [240, 146, 82] } else { look.second }) } else { line(buf, w, h, a, b, if hot { 3.0 } else { 1.8 }, if hot { [240, 146, 82] } else if l.press > 0.0 { [255, 226, 150] } else { [150, 200, 255] }, 1.0) }
            }
            for b in p.all_buttons() {
                let (q, wide) = (px(b.at), (b.wide * 0.5 * self.scale).max(3.5));
                disc(buf, w, h, q, wide + 1.0, if on && self.picked_button().is_some_and(|x| x.at == p.kept(b.at)) { [240, 146, 82] } else { [20, 22, 26] });
                disc(buf, w, h, q, wide, b.colour);
            }
            for q in &p.held {
                disc(buf, w, h, px(q.at), 5.0, [70, 150, 255]);
                ring(buf, w, h, px(q.at), 7.0, [230, 240, 255]);
            }
            for k in 0..p.count() {
                let q = px(p.at(k));
                let hot = on && self.pick.knot == Some(k);
                if on || matches!(self.tool, Tool::Move | Tool::Pin) && self.drag.is_none() {
                    disc(buf, w, h, q, if hot { 5.5 } else if on { 4.0 } else { 2.8 }, if hot { [240, 146, 82] } else { col });
                }
            }
            if self.hold == Hold::Hang && bad.is_none() && (!self.pattern.sewn(i) || p.knots.iter().any(|k| k.pin)) {
                for k in p.hung() {
                    ring(buf, w, h, px(p.at(k)), 7.5, [120, 200, 250]);
                }
            }
            if let Some(b) = bad {
                let m = px(p.middle());
                tag(ui, buf, w, h, m.x - 60.0, m.y, b, [255, 200, 190]);
            }
        }
        // the marks on the person, over the cloth: what it is cut to
        let mut last = f32::MIN;
        for (name, l) in self.marks.iter().filter(|_| self.fit) {
            const MARK: [u8; 3] = [120, 206, 220];
            for (x, by) in [(0.0, 1.0f32), (BACK, -1.0)] {
                let q: Vec<Vec2> = l.iter().map(|p| px(Vec2::new(x + p.x * by, p.y))).collect();
                if let [one] = q[..] {
                    if by > 0.0 { ring(buf, w, h, one, 4.0, MARK) }
                }
                for s in q.windows(2) {
                    let n = (s[0].distance(s[1]) / 9.0).ceil().clamp(1.0, 400.0) as usize;
                    (0..n).for_each(|k| line(buf, w, h, s[0].lerp(s[1], k as f32 / n as f32), s[0].lerp(s[1], (k as f32 + 0.5) / n as f32), 1.1, MARK, 0.75));
                }
                if by > 0.0 && !name.is_empty() {
                    let e = q[q.len() - 1];
                    // (none written over the one above it)
                    last = (e.y + 4.0).max(last + 13.0);
                    ui.text(buf, w, h, e.x + 7.0, last, 11, name, MARK);
                }
            }
        }
        // the seams, each in its colour, with a few threads over to the other side for the picked one
        for (k, s) in self.pattern.seams.iter().enumerate() {
            let hot = self.seam == Some(k);
            for (n, s) in [Some(*s), self.pattern.twin(s)].into_iter().flatten().enumerate() {
                let l = [&s.a, &s.b].map(|r| self.stretch(r));
                for l in &l {
                    l.windows(2).for_each(|q| line(buf, w, h, px(q[0]), px(q[1]), if hot { 5.0 } else { 3.4 }, THREADS[k % 6], if n == 0 || hot { 1.0 } else { 0.75 }));
                }
                // where the pleats are: a mark across the longer side for each
                if s.pleats != 0 && self.pattern.share(&s) < 0.95 {
                    let l = &l[(self.pattern.long(&s.a) < self.pattern.long(&s.b)) as usize];
                    let n = s.pleats.unsigned_abs();
                    for i in 0..n {
                        let t = (i as f32 + 0.5) / n as f32;
                        let (at, way) = (px(share(l, t)), (px(share(l, (t + 0.01).min(1.0))) - px(share(l, (t - 0.01).max(0.0)))).normalize_or(Vec2::X).perp() * 7.0);
                        line(buf, w, h, at - way, at + way, 2.0, THREADS[k % 6], 1.0);
                    }
                }
                if hot && n == 0 {
                    for t in 0..=6 {
                        let t = t as f32 / 6.0;
                        let b = if self.pattern.reversed(&s) { 1.0 - t } else { t };
                        line(buf, w, h, px(share(&l[0], t)), px(share(&l[1], b)), 1.0, THREADS[k % 6], 0.8);
                    }
                }
            }
        }
        if let Some(r) = self.thread {
            let l = self.stretch(&r);
            l.windows(2).for_each(|q| line(buf, w, h, px(q[0]), px(q[1]), 5.0, [240, 146, 82], 1.0));
            line(buf, w, h, px(share(&l, 0.5)), Vec2::new(self.mouse.0, self.mouse.1), 1.2, [240, 146, 82], 0.9);
        }
        // the edge a click would take
        if matches!(self.tool, Tool::Sew | Tool::Elastic | Tool::Trim | Tool::Down) && self.drag.is_none() && self.mouse.0 > COL {
            if let Some((i, e, _)) = self.edge_under() {
                self.pattern.pieces[i].edge(e).line(32).windows(2).for_each(|q| line(buf, w, h, px(q[0]), px(q[1]), 4.0, [255, 255, 255], 0.55));
            }
        }
        for (e, far, at) in self.handles() {
            let g = self.pattern.pieces[self.pick.piece.unwrap()].edge(e);
            line(buf, w, h, px(if far { g.b } else { g.a }), px(at), 1.2, [240, 196, 120], 1.0);
            disc(buf, w, h, px(at), 4.5, [240, 196, 120]);
        }
        // what the hand is in line with
        if let Some(x) = self.lines.0 {
            let a = px(Vec2::new(x, 0.0)).x;
            line(buf, w, h, Vec2::new(a, 0.0), Vec2::new(a, h as f32), 1.0, [90, 170, 220], 0.7);
        }
        if let Some(y) = self.lines.1 {
            let a = px(Vec2::new(0.0, y)).y;
            line(buf, w, h, Vec2::new(COL, a), Vec2::new(w as f32, a), 1.0, [90, 170, 220], 0.7);
        }
        // what is being drawn
        let hand = self.hand();
        let half = |v: f32| if self.shift { v } else { (v * 200.0).round() / 200.0 };
        let at = Vec2::new(self.lines.0.unwrap_or(half(hand.x)), self.lines.1.unwrap_or(half(hand.y)));
        if let Some(Drag::Span(from)) = self.drag {
            let (a, b) = self.spanned(from);
            let l = spots(&if self.tool == Tool::Box { Piece::square(a, b) } else { Piece::round(a, b) });
            fill(buf, w, h, &l, |_, _| c, 0.4);
            (0..l.len()).for_each(|k| line(buf, w, h, l[k], l[(k + 1) % l.len()], 1.8, [255, 244, 230], 1.0));
            tag(ui, buf, w, h, self.mouse.0 + 16.0, self.mouse.1 + 4.0, &format!("{:.1} x {:.1} cm", (b.x - a.x) * 100.0, (b.y - a.y) * 100.0), [255, 255, 255]);
        }
        if let Some(Drag::Line(_, from)) = self.drag {
            line(buf, w, h, px(from), px(at), 2.2, [240, 146, 82], 1.0);
            tag(ui, buf, w, h, self.mouse.0 + 16.0, self.mouse.1 + 4.0, &format!("{:.1} cm", from.distance(at) * 100.0), [255, 255, 255]);
        }
        if !self.pen.is_empty() {
            let n = self.pen.len();
            let edge = |i: usize| super::pattern::Edge { a: self.pen[i].at, b: self.pen[i + 1].at, bend: self.pen[i].bend };
            for i in 0..n - 1 {
                edge(i).line(32).windows(2).for_each(|s| line(buf, w, h, px(s[0]), px(s[1]), 1.9, [255, 244, 230], 1.0));
            }
            if self.drag.is_none() {
                let g = super::pattern::Edge { a: self.pen[n - 1].at, b: at, bend: self.pen[n - 1].bend.map(|b| [b[0], Vec2::ZERO]) };
                g.line(24).windows(2).for_each(|s| line(buf, w, h, px(s[0]), px(s[1]), 1.4, [240, 146, 82], 1.0));
                tag(ui, buf, w, h, self.mouse.0 + 16.0, self.mouse.1 + 4.0, &format!("{:.1} cm", g.long() * 100.0), [255, 255, 255]);
            } else if let Some(b) = self.pen[n - 1].bend {
                line(buf, w, h, px(self.pen[n - 1].at - b[0]), px(self.pen[n - 1].at + b[0]), 1.2, [240, 196, 120], 1.0);
            }
            for (i, k) in self.pen.iter().enumerate() {
                disc(buf, w, h, px(k.at), if i == 0 { 6.0 } else { 4.0 }, if i == 0 { [240, 146, 82] } else { [255, 244, 230] });
            }
        }
        // how long the edges of the picked piece are
        if let Some(p) = self.pick.piece.map(|i| &self.pattern.pieces[i]) {
            let (m, r) = (px(p.middle()), 15.0);
            for (e, g) in p.edges().enumerate() {
                let picked = self.pick.edge == Some(e);
                let (long, at) = (g.long(), px(g.at(0.5)));
                // (only what there is room for, and one side of a piece that is the same on both)
                if !picked && (long * self.scale < 44.0 || p.own_edge(e).1) {
                    continue;
                }
                let d = px(g.at(0.52)) - px(g.at(0.48));
                let mut out = d.perp().normalize_or(Vec2::Y);
                if out.dot(at - m) < 0.0 { out = -out }
                let s = match &self.typing { Some(t) if picked => format!("{t}_ {}", if self.tool == Tool::Elastic { "%" } else { "cm" }), _ => format!("{:.1}", long * 100.0) };
                let half = s.len() as f32 * 3.4;
                let q = at + out * (r + half * out.x.abs() * 0.8);
                tag(ui, buf, w, h, q.x - half, q.y + 5.0, &s, if picked { [255, 190, 140] } else { [222, 227, 235] });
            }
        }
        // the column
        rect(buf, w, h, 0.0, 0.0, COL, h as f32, [14, 16, 20], 1.0);
        rect(buf, w, h, w as f32 - 2.0, 0.0, w as f32, h as f32, [58, 64, 76], 1.0);
        ui.text(buf, w, h, 10.0, 24.0, 16, &self.name, [255, 255, 255]);
        ui.text(buf, w, h, COL - 52.0, 24.0, 12, info, [140, 148, 162]);
        let fold = self.pick.piece.is_some_and(|i| self.pattern.pieces[i].fold.is_some());
        for (d, b, s) in self.rows() {
            let Some(d) = d else {
                ui.text(buf, w, h, b[0] + 2.0, b[1] + 16.0, 12, &s, [140, 148, 162]);
                continue;
            };
            let on = match d {
                Do::Tool(i) => TOOLS[i].0 == self.tool,
                Do::Hold(h) => h == self.hold,
                Do::Stuff(i) => i == self.look().stuff,
                Do::Tab(i) => i == self.tab,
                Do::Print(i) => i == self.look().print,
                Do::Which(i) => i == self.which,
                Do::Trim(i) => match (self.pick.piece, self.pick.edge) { (Some(p), Some(e)) => self.pattern.pieces[p].trim(e) == TRIMS[i].0, _ => self.trim == TRIMS[i].0 },
                Do::Pleats(k) => self.seam.and_then(|n| self.pattern.seams.get(n)).is_some_and(|s| k == if s.pleats == 0 { 0 } else if s.press { 2 } else { 1 }),
                Do::Also(i) => self.outfit.contains(&self.files[i]),
                Do::Name => self.naming.is_some(),
                Do::Fold => fold,
                Do::Both => self.both,
                Do::Fit => self.fit,
                Do::Under(k) => k == self.base.how,
                Do::Open(i) => self.files[i] == self.name,
                _ => false,
            };
            let idle = match d {
                Do::Fold | Do::Mirror | Do::Copy | Do::Across | Do::Delete | Do::Layer(_) | Do::Down => self.pick.piece.is_none(),
                Do::Turn(_) => self.pick.piece.is_none() || fold,
                Do::Straight | Do::Finish(_) => self.pick.edge.is_none(),
                Do::Undo => self.back.is_empty(),
                Do::Redo => self.ahead.is_empty(),
                _ => false,
            };
            let hot = self.over(&b) && !idle;
            if let Do::Swatch(_) | Do::Dye(_) = d {
                let (c, on) = match d { Do::Swatch(k) => (swatch(k), self.colour() == swatch(k)), Do::Dye(k) => (BASES[k], k == self.base.colour), _ => continue };
                rect(buf, w, h, b[0], b[1], b[2], b[3], if on || hot { [255, 255, 255] } else { [44, 48, 57] }, 1.0);
                rect(buf, w, h, b[0] + 2.0, b[1] + 2.0, b[2] - 2.0, b[3] - 2.0, c, 1.0);
                continue;
            }
            if let Do::Slide(k) = d {
                let (t, s) = self.slider(k);
                let m = self.mixed();
                if k < 3 {
                    for x in b[0] as usize..b[2] as usize {
                        let t = (x as f32 - b[0]) / (b[2] - b[0]);
                        let c = rgb(match k { 0 => [t * 0.999, 0.75, 0.85], 1 => [m[0], t, m[2].max(0.25)], _ => [m[0], m[1], t] });
                        rect(buf, w, h, x as f32, b[1], x as f32 + 1.0, b[3], c, 1.0);
                    }
                } else {
                    rect(buf, w, h, b[0], b[1], b[2], b[3], [44, 48, 57], 1.0);
                    rect(buf, w, h, b[0], b[1], b[0] + (b[2] - b[0]) * t.clamp(0.0, 1.0), b[3], [96, 78, 64], 1.0);
                }
                let x = b[0] + (b[2] - b[0]) * t.clamp(0.0, 1.0);
                rect(buf, w, h, x - 2.0, b[1], x + 2.0, b[3], [20, 22, 26], 1.0);
                rect(buf, w, h, x - 1.0, b[1], x + 1.0, b[3], [255, 255, 255], 1.0);
                if k > 2 { ui.text(buf, w, h, b[0] + 6.0, b[1] + 16.0, 12, &s, [230, 233, 240]); }
                continue;
            }
            rect(buf, w, h, b[0], b[1], b[2], b[3], if on { [196, 120, 74] } else if hot { [74, 80, 92] } else { [44, 48, 57] }, if idle { 0.45 } else { 1.0 });
            ui.text(buf, w, h, b[0] + 6.0, b[1] + 16.0, 12, &s, if on || hot { [255, 255, 255] } else if idle { [104, 110, 122] } else { [206, 211, 220] });
        }
        // the line at the top (the lower edge of the window may be behind the taskbar): what went wrong, or what this tool does
        rect(buf, w, h, COL, 0.0, w as f32, 28.0, [14, 16, 20], 0.86);
        let tool = TOOLS.iter().find(|t| t.0 == self.tool).unwrap();
        let typed = self.typing.as_ref().filter(|_| self.pick.edge.is_none()).map(|t| format!("{t}_"));
        let (s, col) = if let Some(t) = &typed { (t.as_str(), [255, 190, 140]) } else if self.say.is_empty() { (tool.3, [170, 178, 190]) } else { (self.say.as_str(), [250, 204, 120]) };
        ui.text(buf, w, h, COL + 12.0, 18.0, 12, s, col);
        let s = match self.pick.piece.map(|i| &self.pattern.pieces[i]) {
            Some(p) => { let (a, b) = p.span(); format!("{:.1} x {:.1} cm", (b.x - a.x) * 100.0, (b.y - a.y) * 100.0) }
            None => "Wheel: closer   Drag the paper to move it   Home: all of it   Shift: no snapping   On the person: drag the cloth, right click pins it".into(),
        };
        tag(ui, buf, w, h, COL + 14.0, 48.0, &s, [190, 197, 208]);
    }
    // the paper: lines every 10 cm (every one from close by), and the person twice, lit softly
    fn background(&mut self, w: usize, h: usize) {
        let key = (w, h, self.mid, self.scale, self.folks);
        if self.paper_for == key && self.paper.len() == w * h {
            return;
        }
        self.paper_for = key;
        let mut o = vec![0x00_20_24_2bu32; w * h];
        let (a, b) = (self.from((COL, h as f32)), self.from((w as f32, 0.0)));
        // the person
        let mut deep = vec![f32::MIN; w * h];
        for (behind, x) in [(false, 0.0f32), (true, BACK)] {
            let s = if behind { -1.0 } else { 1.0 };
            let at: Vec<Vec3> = self.folk.iter().map(|p| self.to(Vec2::new(x + p.x * s, p.y)).extend(p.z * s)).collect();
            for t in &self.tris {
                let [p, q, r] = t.map(|i| at[i as usize]);
                let n = { let [a, b, c] = t.map(|i| self.folk[i as usize]); (b - a).cross(c - a).normalize_or_zero() };
                if n.z * s <= 0.0 {
                    continue;
                }
                let lit = 0.30 + 0.70 * (n.z * s * 0.8 + n.y * 0.25 + n.x * s * 0.2).max(0.0);
                let col = [44.0, 49.0, 58.0].map(|c: f32| (c + 52.0 * lit) as u32);
                let col = col[0] << 16 | col[1] << 8 | col[2];
                let (lo, hi) = (p.min(q).min(r), p.max(q).max(r));
                let area = (q - p).truncate().perp_dot((r - p).truncate());
                if area.abs() < 1e-6 {
                    continue;
                }
                for y in lo.y.floor().max(0.0) as usize..(hi.y.ceil().max(0.0) as usize).min(h) {
                    for x in lo.x.floor().max(0.0) as usize..(hi.x.ceil().max(0.0) as usize).min(w) {
                        let m = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                        let u = (q.truncate() - m).perp_dot(r.truncate() - m) / area;
                        let v = (r.truncate() - m).perp_dot(p.truncate() - m) / area;
                        if u >= -0.001 && v >= -0.001 && u + v <= 1.001 {
                            let z = p.z * u + q.z * v + r.z * (1.0 - u - v);
                            let k = y * w + x;
                            if z > deep[k] {
                                (deep[k], o[k]) = (z, col);
                            }
                        }
                    }
                }
            }
        }
        let mut rule = |step: f32, alpha: f32| {
            for i in (a.x / step).floor() as i32..=(b.x / step).ceil() as i32 {
                let x = self.to(Vec2::new(i as f32 * step, 0.0)).x.round();
                ui::Panel::rect(&mut o, w, h, x, 0.0, x + 1.0, h as f32, [150, 168, 196], alpha);
            }
            for i in (a.y / step).floor() as i32..=(b.y / step).ceil() as i32 {
                let y = self.to(Vec2::new(0.0, i as f32 * step)).y.round();
                ui::Panel::rect(&mut o, w, h, COL, y, w as f32, y + 1.0, [150, 168, 196], alpha);
            }
        };
        rule(0.1, 0.13);
        if self.scale > 700.0 {
            rule(0.01, 0.06);
        }
        for x in [0.0, BACK] {
            let x = self.to(Vec2::new(x, 0.0)).x;
            dashes(&mut o, w, h, Vec2::new(x, 0.0), Vec2::new(x, h as f32), [104, 112, 128]);
        }
        self.paper = o;
    }
}
fn file(name: &str) -> String {
    format!("{DIR}/{name}.txt")
}

// ---- lines and shapes with soft edges
fn dot(buf: &mut [u32], i: usize, col: [u8; 3], a: f32) {
    let ch = |sh: u32, v: u8| ((((buf[i] >> sh) & 255) as f32) * (1.0 - a) + v as f32 * a) as u32;
    buf[i] = (ch(16, col[0]) << 16) | (ch(8, col[1]) << 8) | ch(0, col[2]);
}
fn line(buf: &mut [u32], w: usize, h: usize, a: Vec2, b: Vec2, wide: f32, col: [u8; 3], alpha: f32) {
    if !(a.is_finite() && b.is_finite()) {
        return;
    }
    let d = b - a;
    let long = d.length_squared().max(1e-9);
    let r = wide * 0.5 + 0.5;
    let flat = d.x.abs() > d.y.abs();
    // along the longer way, and only the few pixels beside the line
    let (lo, hi, side) = if flat { (a.x.min(b.x), a.x.max(b.x), h) } else { (a.y.min(b.y), a.y.max(b.y), w) };
    let end = if flat { w } else { h };
    let reach = r * d.length() / if flat { d.x.abs() } else { d.y.abs() }.max(1e-6) + 1.0;
    for i in (lo - r).max(0.0) as usize..((hi + r + 1.0).max(0.0) as usize).min(end) {
        let m = i as f32 + 0.5;
        let mid = if flat { a.y + d.y * ((m - a.x) / d.x).clamp(0.0, 1.0) } else { a.x + d.x * ((m - a.y) / if d.y == 0.0 { 1e-6 } else { d.y }).clamp(0.0, 1.0) };
        for j in (mid - reach.min(r + 4.0)).max(0.0) as usize..((mid + reach.min(r + 4.0) + 1.0).max(0.0) as usize).min(side) {
            let p = if flat { Vec2::new(m, j as f32 + 0.5) } else { Vec2::new(j as f32 + 0.5, m) };
            let t = ((p - a).dot(d) / long).clamp(0.0, 1.0);
            let c = (r - p.distance(a + d * t)).clamp(0.0, 1.0);
            if c > 0.0 {
                dot(buf, if flat { j * w + i } else { i * w + j }, col, c * alpha);
            }
        }
    }
}
fn dashes(buf: &mut [u32], w: usize, h: usize, a: Vec2, b: Vec2, col: [u8; 3]) {
    // (only what is on the board: from close by a line is thousands of pixels long)
    let (a, b) = if a.y > b.y { (b, a) } else { (a, b) };
    let mut y = a.y.max(a.y.rem_euclid(12.0) - 12.0);
    while y < b.y.min(h as f32) {
        line(buf, w, h, Vec2::new(a.x, y), Vec2::new(a.x, (y + 7.0).min(b.y)), 1.2, col, 0.9);
        y += 12.0;
    }
}
fn disc(buf: &mut [u32], w: usize, h: usize, at: Vec2, r: f32, col: [u8; 3]) {
    line(buf, w, h, at, at + Vec2::new(0.01, 0.0), r * 2.0 + 2.0, [18, 20, 25], 1.0);
    line(buf, w, h, at, at + Vec2::new(0.01, 0.0), r * 2.0, col, 1.0);
}
fn ring(buf: &mut [u32], w: usize, h: usize, at: Vec2, r: f32, col: [u8; 3]) {
    for k in 0..20 {
        let q = |k: i32| at + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 20.0) * r;
        line(buf, w, h, q(k), q(k + 1), 1.4, col, 1.0);
    }
}
// where there is some of the person, seen from the front, every centimetre
const WIDE: usize = 240;
const HIGH: usize = 240;
fn shadow(folk: &[Vec3], tris: &[[u32; 3]]) -> Vec<bool> {
    let mut o = vec![false; WIDE * HIGH];
    for t in tris {
        let p = t.map(|i| folk[i as usize].truncate() * 100.0 + Vec2::new(WIDE as f32 * 0.5, 0.0));
        let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
        let all = (p[1] - p[0]).perp_dot(p[2] - p[0]);
        for y in lo.y.max(0.0) as usize..=(hi.y.max(0.0) as usize).min(HIGH - 1) {
            for x in lo.x.max(0.0) as usize..=(hi.x.max(0.0) as usize).min(WIDE - 1) {
                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let side = |a: usize, b: usize| (p[b] - p[a]).perp_dot(q - p[a]) * all.signum();
                o[y * WIDE + x] |= side(0, 1) >= 0.0 && side(1, 2) >= 0.0 && side(2, 0) >= 0.0;
            }
        }
    }
    o
}
fn on_person(l: &[bool], q: Vec2) -> bool {
    let (x, y) = (q.x * 100.0 + WIDE as f32 * 0.5, q.y * 100.0);
    x >= 0.0 && y >= 0.0 && (x as usize) < WIDE && l.get(y as usize * WIDE + x as usize).copied().unwrap_or(false)
}
// the shape of the person as they were saved last (for tests on real designs)
#[cfg(test)]
pub fn somebody() -> impl Fn(Vec2) -> bool {
    let l: Vec<Vec3> = std::fs::read_to_string("out/somebody.txt").unwrap_or_default().lines().filter_map(|l| { let v: Vec<f32> = l.split(' ').filter_map(|x| x.parse().ok()).collect(); (v.len() == 3).then(|| Vec3::new(v[0], v[1], v[2])) }).collect();
    let l = shadow(&l, &(0..l.len() as u32 / 3).map(|i| [i * 3, i * 3 + 1, i * 3 + 2]).collect::<Vec<_>>());
    move |q| on_person(&l, q)
}
// The print of a piece just as inhand.wgsl puts it on the person (`printed` there: the two have to stay the same)
struct Ink {
    turn: (f32, f32),
    size: f32,
    print: usize,
    wide: f32, // how much of a repeat a pixel is
    a: Vec3,
    b: Vec3,
    lo: f32,
    high: f32,
}
fn chance(x: f32, y: f32) -> f32 {
    let q = |v: f32| (v.floor() as i32).wrapping_add(32768) as u32;
    let mut h = q(x).wrapping_mul(374761393).wrapping_add(q(y).wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}
fn cloudy(p: Vec2) -> f32 {
    let f = p - p.floor();
    let s = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let m = |a: f32, b: f32, t: f32| a + (b - a) * t;
    m(m(chance(p.x, p.y), chance(p.x + 1.0, p.y), s.x), m(chance(p.x, p.y + 1.0), chance(p.x + 1.0, p.y + 1.0), s.x), s.y)
}
impl Ink {
    fn new(l: &Look, lo: Vec2, hi: Vec2, scale: f32) -> Ink {
        let (s, c) = l.turn.to_radians().sin_cos();
        let lin = |c: [u8; 3]| Vec3::from(c.map(|c| (c as f32 / 255.0).powf(2.2)));
        Ink { turn: (s, c), size: l.size, print: l.print, wide: (s.abs() + c.abs()) / (l.size * scale), a: lin(l.colour), b: lin(l.second), lo: lo.y, high: (hi.y - lo.y).max(1e-4) }
    }
    // p: the place on the cloth as it is cut; y: how high it is on the piece as it is drawn
    fn at(&self, p: Vec2, y: f32) -> [u8; 3] {
        // (a pixel is a pixel's light: worked out in light, shown as the screen wants it)
        static OUT: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        let out = OUT.get_or_init(|| (0..=4096).map(|i| ((i as f32 / 4096.0).powf(1.0 / 2.2) * 255.0).round() as u8).collect());
        self.light(p, y).to_array().map(|x| out[(x.clamp(0.0, 1.0) * 4096.0) as usize])
    }
    fn light(&self, p: Vec2, y: f32) -> Vec3 {
        let (s, c) = self.turn;
        let q = Vec2::new(p.x * c + p.y * s, p.y * c - p.x * s) / self.size;
        let (w, a, b) = (self.wide, self.a, self.b);
        let band = |x: f32, w: f32, d: f32| {
            let r = w.max(1e-4);
            let (a, b) = (x - r * 0.5, x + r * 0.5);
            let f = |x: f32| x.floor() * d + (x - x.floor()).min(d);
            ((f(b) - f(a)) / r).clamp(0.0, 1.0)
        };
        let step = |lo: f32, hi: f32, x: f32| { let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        let k = match self.print {
            0 => return a,
            1 => band(q.x, w, 0.5),
            2 => band(q.y, w, 0.5),
            3 => 0.5 * (band(q.x, w, 0.5) + band(q.y, w, 0.5)),
            4 => {
                let x = 0.55 * band(q.x, w, 0.42) + 0.45 * band(q.x + 0.31, w, 0.045);
                let y = 0.55 * band(q.y, w, 0.42) + 0.45 * band(q.y + 0.31, w, 0.045);
                let thin = band(q.x + 0.28, w, 0.02).max(band(q.y + 0.28, w, 0.02));
                return a.lerp(b, (x + y) * 0.62).lerp(Vec3::new(0.62, 0.55, 0.36), thin * 0.75);
            }
            5 => {
                let row = q.y.floor();
                let x = q.x + 0.5 * (row - 2.0 * (row * 0.5).floor());
                let f = Vec2::new(x - x.floor(), q.y - row) - 0.5;
                let k = 1.0 - step(0.24 - w, 0.24 + w, f.length());
                k + (0.18 - k) * step(0.35, 0.8, w)
            }
            6 => {
                let (d, dw) = (Vec2::new(q.x + q.y * 0.6, q.x - q.y * 0.6), w * 1.3);
                let (x, y) = (band(d.x, dw, 0.5), band(d.y, dw, 0.5));
                let line = band(d.x + 0.27, dw, 0.03).max(band(d.y + 0.27, dw, 0.03));
                return a.lerp(b, x + y - 2.0 * x * y).lerp(a.lerp(b, 0.5) * 0.45, line);
            }
            7 => {
                let cell = q.floor();
                let r = Vec2::new(chance(cell.x, cell.y), chance(cell.x + 57.0, cell.y + 57.0));
                let f = q - cell - 0.5 - (r - 0.5) * 0.36;
                let (far, leaf) = (f.length(), 0.17 + 0.09 * ((f.y.atan2(f.x) + r.x * 6.28) * 5.0).cos());
                let k = 1.0 - step(leaf - w, leaf + w, far);
                let heart = 1.0 - step(0.06 - w, 0.06 + w, far);
                let stem = (1.0 - step(0.02, 0.02 + w * 2.0, (f.x - f.y * 0.4).abs())) * step(0.0, 0.1, -f.y) * (1.0 - step(0.34, 0.42, -f.y));
                return a.lerp(Vec3::new(0.05, 0.12, 0.04), stem * 0.8).lerp(b, k).lerp(Vec3::new(0.62, 0.36, 0.05), heart).lerp(a.lerp(b, 0.2), step(0.4, 1.0, w));
            }
            8 => {
                let x = cloudy(q) * 0.65 + cloudy(q * 2.3 + 11.0) * 0.35;
                let y = cloudy(q * 1.1 + 37.0) * 0.65 + cloudy(q * 2.7 + 5.0) * 0.35;
                let e = w * 0.8 + 0.01;
                let o = a.lerp(b, step(0.52 - e, 0.52 + e, x)).lerp(a * 0.32, step(0.60 - e, 0.60 + e, y));
                return o.lerp(a.lerp(b, 0.45) * 0.55, step(0.64 - e, 0.64 + e, cloudy(q * 1.3 + 71.0) * 0.7 + cloudy(q * 3.1) * 0.3));
            }
            _ => step(0.0, 1.0, (y - self.lo) / self.high),
        };
        a.lerp(b, k)
    }
}
fn fill(buf: &mut [u32], w: usize, h: usize, l: &[Vec2], col: impl Fn(f32, f32) -> [u8; 3], a: f32) {
    let (lo, hi) = l.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
    let mut cross = vec![];
    for y in lo.max(0.0) as usize..((hi + 1.0).max(0.0) as usize).min(h) {
        let m = y as f32 + 0.5;
        cross.clear();
        for i in 0..l.len() {
            let (a, b) = (l[i], l[(i + 1) % l.len()]);
            if (a.y > m) != (b.y > m) {
                cross.push(a.x + (b.x - a.x) * (m - a.y) / (b.y - a.y));
            }
        }
        cross.sort_by(f32::total_cmp);
        for c in cross.chunks_exact(2) {
            for x in (c[0] + 0.5).max(0.0) as usize..((c[1] + 0.5).max(0.0) as usize).min(w) {
                dot(buf, y * w + x, col(x as f32 + 0.5, m), a);
            }
        }
    }
}
fn tag(ui: &mut ui::Panel, buf: &mut [u32], w: usize, h: usize, x: f32, y: f32, s: &str, col: [u8; 3]) {
    ui::Panel::rect(buf, w, h, x - 4.0, y - 12.0, x + ui.wide(12, s) + 4.0, y + 4.0, [16, 18, 23], 0.78);
    ui.text(buf, w, h, x, y, 12, s, col);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board() -> Board {
        let mut b = Board::new();
        b.size(1600.0, 900.0);
        b.both = false;
        b
    }
    fn go(b: &mut Board, x: f32, y: f32) {
        let p = b.to(Vec2::new(x, y));
        b.moved(p.x, p.y);
    }
    fn drag(b: &mut Board, from: (f32, f32), to: (f32, f32)) {
        go(b, from.0, from.1);
        b.down(MouseButton::Left);
        go(b, to.0, to.1);
        b.up();
    }
    fn click(b: &mut Board, x: f32, y: f32) {
        drag(b, (x, y), (x, y));
    }

    #[test]
    fn what_is_drawn_on_one_side_is_on_the_other() {
        let mut b = board();
        b.both = true;
        b.key(K::KeyB, "b");
        drag(&mut b, (0.10, 0.50), (0.30, 0.90));
        assert_eq!((b.pattern.pieces.len(), b.pattern.partner(0)), (2, Some(1)));
        // a corner is dragged, a point added, one taken out: the other side goes along
        drag(&mut b, (0.30, 0.90), (0.35, 0.95));
        assert!(b.pattern.pieces[1].span().0.distance(Vec2::new(-0.35, 0.50)) < 1e-4);
        b.key(K::KeyA, "a");
        click(&mut b, 0.20, 0.50);
        assert_eq!((b.pattern.pieces[1].count(), b.pattern.partner(0)), (5, Some(1)));
        b.key(K::Delete, "");
        assert_eq!((b.pattern.pieces[1].count(), b.pattern.partner(0)), (4, Some(1)));
        // cut wider with the slider: both, and it is one step back
        b.before();
        b.slide(6, 1.0);
        b.after();
        assert!(b.pattern.pieces.iter().all(|p| p.ease == EASE[1]));
        assert_eq!(Pattern::read(&b.pattern.text()).unwrap().pieces[1].ease, EASE[1]);
        b.undo(false);
        assert!(b.pattern.pieces.iter().all(|p| p.ease == 1.0));
        // up to the middle it is one piece, the same on both sides; over the middle too
        b.key(K::KeyB, "b");
        drag(&mut b, (0.0, 1.0), (0.2, 1.2));
        assert!(b.pattern.pieces.len() == 3 && b.pattern.pieces[2].fold == Some(0.0));
        // gone on both sides, and with the switch off every side is for itself
        click(&mut b, 0.2, 0.7);
        b.key(K::Delete, "");
        assert_eq!(b.pattern.pieces.len(), 1);
        b.undo(false);
        b.act(Do::Both);
        drag(&mut b, (0.2, 0.7), (0.25, 0.7));
        assert_eq!((b.pattern.pieces.len(), b.pattern.partner(0)), (3, None));
        // M makes them the same again instead of a third one
        b.key(K::KeyM, "m");
        assert_eq!((b.pattern.pieces.len(), b.pattern.partner(0)), (3, Some(1)));
    }
    #[test]
    fn a_piece_is_drawn_changed_and_taken_back() {
        let mut b = board();
        b.key(K::KeyD, "d");
        for (x, y) in [(0.0, 1.4), (0.2, 1.4), (0.25, 0.8), (0.0, 0.8)] {
            click(&mut b, x, y);
        }
        assert!(b.pattern.pieces.is_empty());
        click(&mut b, 0.0, 1.4);
        assert_eq!(b.pattern.pieces.len(), 1);
        assert!(b.fresh && b.faults == [None]);
        // the straight edge at the middle of the person: doubled over it
        click(&mut b, 0.0, 1.1);
        assert_eq!(b.pick.edge, Some(3));
        b.key(K::KeyF, "f");
        assert_eq!(b.pattern.pieces[0].fold, Some(0.0));
        // a point on the left takes the one on the right along
        drag(&mut b, (-0.25, 0.8), (-0.3, 0.7));
        assert!(b.pattern.pieces[0].knots.iter().any(|k| k.at.distance(Vec2::new(0.3, 0.7)) < 1e-4), "{:?}", b.pattern.pieces[0].knots);
        // a length typed on an edge
        click(&mut b, 0.1, 1.4);
        for (k, t) in [(K::Digit1, "1"), (K::Digit6, "6"), (K::Enter, "")] {
            b.key(k, t);
        }
        let e = b.pick.edge.unwrap();
        assert!((b.pattern.pieces[0].edge(e).long() - 0.16).abs() < 1e-4);
        b.ctrl = true;
        for _ in 0..4 {
            b.key(K::KeyZ, "");
        }
        assert!(b.pattern.pieces.is_empty());
        for _ in 0..4 {
            b.key(K::KeyY, "");
        }
        assert!(b.pattern.pieces[0].fold.is_some());
    }
    #[test]
    fn a_click_that_changes_nothing_is_no_step_back() {
        let mut b = board();
        b.key(K::KeyB, "b");
        drag(&mut b, (0.1, 1.0), (0.4, 1.3));
        assert_eq!((b.pattern.pieces.len(), b.back.len()), (1, 1));
        click(&mut b, 0.25, 1.15);
        click(&mut b, 0.1, 1.0);
        assert_eq!(b.back.len(), 1);
        b.key(K::KeyM, "m");
        b.key(K::KeyX, "x");
        assert_eq!(b.pattern.pieces.len(), 3);
        assert!((b.pattern.pieces[1].middle().x + 0.25).abs() < 1e-4 && b.pattern.pieces[2].back());
    }
    #[test]
    fn two_clicks_sew_and_shift_adds_the_next_edge() {
        let mut b = board();
        b.key(K::KeyB, "b");
        drag(&mut b, (-0.25, 0.8), (0.25, 1.3));
        b.key(K::KeyX, "x");
        b.key(K::KeyS, "s");
        click(&mut b, 0.25, 1.0);
        click(&mut b, BACK - 0.25, 1.0);
        assert_eq!((b.pattern.seams.len(), b.seam), (1, Some(0)));
        assert!(b.say.contains("50.0 cm to 50.0 cm"), "{}", b.say);
        // the other side in two parts
        b.key(K::KeyA, "a");
        click(&mut b, -0.25, 1.1);
        b.key(K::KeyS, "s");
        click(&mut b, -0.25, 1.2);
        b.shift = true;
        click(&mut b, -0.25, 0.9);
        b.shift = false;
        click(&mut b, BACK + 0.25, 1.0);
        assert_eq!(b.pattern.seams.len(), 2);
        assert_eq!(b.pattern.edges(&b.pattern.seams[1].a).len(), 2);
        let mut ui = ui::Panel::new();
        let (w, h) = (b.width as usize, b.height as usize);
        b.draw(&mut ui, &mut vec![0; w * h], w, h, "");
        b.key(K::Delete, "");
        assert_eq!(b.pattern.seams.len(), 1);
        b.ctrl = true;
        b.key(K::KeyZ, "");
        assert_eq!(b.pattern.seams.len(), 2);
    }
    #[test]
    fn a_seam_is_laid_in_pleats() {
        let mut b = board();
        for (from, to) in [((-0.2, 1.0), (0.2, 1.05)), ((-0.4, 0.5), (0.4, 0.95))] {
            b.key(K::KeyB, "b");
            drag(&mut b, from, to);
        }
        b.key(K::KeyS, "s");
        click(&mut b, 0.05, 1.0);
        click(&mut b, 0.25, 0.95);
        assert_eq!(b.pattern.seams.len(), 1);
        b.key(K::KeyP, "p");
        assert_eq!(b.pattern.seams[0].pleats, 8);
        for (k, t) in [(K::Digit1, "1"), (K::Digit2, "2"), (K::Enter, "")] {
            b.key(k, t);
        }
        assert_eq!(b.pattern.seams[0].pleats, 12);
        b.shift = true;
        b.key(K::KeyP, "P");
        b.shift = false;
        assert_eq!(b.pattern.seams[0].pleats, -12);
        b.key(K::KeyR, "r");
        assert_eq!((b.pattern.seams[0].pleats, b.pattern.seams[0].turn), (-12, true));
        b.key(K::KeyP, "p");
        assert_eq!((b.pattern.seams.len(), b.pattern.seams[0].pleats), (1, 0));
    }
    #[test]
    fn elastic_is_put_in_changed_and_taken_out() {
        let mut b = board();
        b.key(K::KeyB, "b");
        drag(&mut b, (-0.25, 0.8), (0.25, 1.3));
        b.key(K::KeyW, "w");
        click(&mut b, 0.05, 1.3);
        let e = b.pick.edge.unwrap();
        assert_eq!(b.pattern.pieces[0].elastic(e), 0.8);
        for (k, t) in [(K::Digit6, "6"), (K::Digit5, "5"), (K::Enter, "")] {
            b.key(k, t);
        }
        assert!((b.pattern.pieces[0].elastic(e) - 0.65).abs() < 1e-6 && (b.pattern.pieces[0].edge(e).long() - 0.5).abs() < 1e-3);
        b.key(K::Delete, "");
        assert_eq!((b.pattern.pieces.len(), b.pattern.pieces[0].elastic(e)), (1, 1.0));
    }
    #[test]
    fn creases_buttons_trims_and_pockets_are_put_on_and_taken_off() {
        let mut b = board();
        b.key(K::KeyB, "b");
        drag(&mut b, (-0.25, 0.8), (0.25, 1.3));
        b.key(K::KeyK, "k");
        drag(&mut b, (0.1, 0.85), (0.1, 1.25));
        assert_eq!((b.pattern.pieces[0].lines.len(), b.pattern.pieces[0].lines[0].press), (1, 90.0));
        for (k, t) in [(K::Digit4, "4"), (K::Digit5, "5"), (K::Enter, "")] {
            b.key(k, t);
        }
        b.key(K::KeyR, "r");
        assert_eq!(b.pattern.pieces[0].lines[0].press, -45.0);
        b.key(K::Delete, "");
        assert_eq!((b.pattern.pieces.len(), b.pattern.pieces[0].lines.len()), (1, 0));
        b.key(K::KeyU, "u");
        click(&mut b, -0.1, 1.0);
        assert_eq!(b.pattern.pieces[0].buttons.len(), 1);
        b.key(K::Delete, "");
        assert_eq!((b.pattern.pieces.len(), b.pattern.pieces[0].buttons.len()), (1, 0));
        b.act(Do::Trim(3));
        b.key(K::KeyH, "h");
        click(&mut b, 0.25, 1.0);
        let e = b.pick.edge.unwrap();
        assert!(b.pattern.pieces[0].trim(e) == TRIMS[3].0);
        // a pocket
        b.key(K::KeyB, "b");
        drag(&mut b, (0.05, 1.0), (0.17, 1.12));
        b.act(Do::Down);
        assert_eq!((0..4).filter(|e| b.pattern.pieces[1].tacked(*e)).count(), 3);
        // the look: of the picked piece only, and it is the same cut
        let was = b.pattern.bare();
        b.act(Do::Tab(1));
        b.act(Do::Swatch(17));
        b.act(Do::Print(4));
        assert_eq!((b.pattern.look(1).colour, b.pattern.look(1).print), (swatch(17), 4));
        assert!(b.pattern.look(0).print == 0 && was == b.pattern.bare());
        for k in 0..32 {
            let c = swatch(k);
            assert!(rgb(hsv(c)).iter().zip(c).all(|(a, b)| a.abs_diff(b) <= 1));
        }
        assert_eq!(Pattern::read(&b.pattern.text()), Some(b.pattern.clone()));
    }
    #[test]
    fn everything_can_be_painted_from_near_and_far() {
        let mut b = board();
        b.show(vec![Vec3::new(-0.2, 0.0, 0.0), Vec3::new(0.2, 0.0, 0.0), Vec3::new(0.0, 1.7, 0.0)], vec![[0, 1, 2]]);
        b.key(K::KeyO, "o");
        drag(&mut b, (0.1, 1.0), (0.4, 1.3));
        b.key(K::KeyC, "c");
        drag(&mut b, (0.4, 1.15), (0.5, 1.2));
        let mut ui = ui::Panel::new();
        let (w, h) = (b.width as usize, b.height as usize);
        let mut buf = vec![0; w * h];
        for z in [0.0, 30.0, -60.0] {
            b.wheel(z);
            b.draw(&mut ui, &mut buf, w, h, "");
        }
    }
}
