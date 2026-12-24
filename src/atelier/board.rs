//! The board clothes are drawn on (T in the creator): the person flat on paper, from the front and from behind, in their own size, and the
//! pieces of cloth over them (pattern.rs). It knows its mouse, its keys and how it is painted; the creator hands those on and takes the
//! pattern back whenever `fresh` says it changed. Painted on the CPU like the panel (ui.rs), but only when something moved.
use super::pattern::{Knot, Pattern, Piece, Run, BACK};
use super::pieces::Hold;
use super::FABRICS;
use crate::ui;
use glam::{Vec2, Vec3};
use winit::event::MouseButton;
use winit::keyboard::KeyCode as K;

pub const COL: f32 = 214.0; // the column with the tools
const NEAR: f32 = 9.0; // pixels: this close is on it
const DIR: &str = "patterns";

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
}
// of the seams, one after the other
const THREADS: [[u8; 3]; 6] = [[96, 214, 176], [232, 120, 196], [122, 170, 255], [240, 208, 92], [170, 226, 96], [255, 138, 110]];
const TOOLS: [(Tool, &str, K, &str); 9] = [
    (Tool::Move, "V  move", K::KeyV, "Drag a point, an edge or a whole piece. Type a number to give the picked edge that length."),
    (Tool::Draw, "D  draw", K::KeyD, "Click from point to point, hold and drag for a curve. Click the first point or press Enter to finish."),
    (Tool::Box, "B  box", K::KeyB, "Drag from corner to corner."),
    (Tool::Round, "O  round", K::KeyO, "Drag from corner to corner. Ctrl: a circle."),
    (Tool::Curve, "C  curve", K::KeyC, "Drag an edge to bend it. Drag the round handles for more. Right click: straight again."),
    (Tool::Add, "A  add point", K::KeyA, "Click on an edge to put a point there."),
    (Tool::Pin, "N  pin", K::KeyN, "Click the points the piece hangs from."),
    (Tool::Sew, "S  sew", K::KeyS, "Click one edge, then the edge it is sewn to. Shift+click: the next edge belongs to it too. Del: undo a seam. R: the other way round. P: pleats (type how many)."),
    (Tool::Elastic, "W  elastic", K::KeyW, "Click an edge: it pulls in and holds on to the body. Type how long it shall be, in percent. Del: take it out."),
];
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
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Pick {
    piece: Option<usize>,
    knot: Option<usize>, // of the whole outline
    edge: Option<usize>,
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
    name: String,
    files: Vec<String>,
    folk: Vec<Vec3>, // the person, standing in the middle
    tris: Vec<[u32; 3]>,
    paper: Vec<u32>, // the person and the lines behind the pieces
    paper_for: (usize, usize, Vec2, f32, usize),
    folks: usize,
    keep: bool, // written to disk after every change
}

impl Board {
    pub fn new() -> Board {
        Board {
            open: false, pattern: Pattern::new(), hold: Hold::Hang, fresh: false, ctrl: false, shift: false, say: String::new(), width: 900.0, height: 900.0, tool: Tool::Move,
            mid: Vec2::new(BACK * 0.5, 0.92), scale: 300.0, mouse: (0.0, 0.0), pick: Pick::default(), drag: None, smooth: None, pen: vec![], thread: None, seam: None, back: vec![], ahead: vec![], held: None, typing: None,
            lines: (None, None), faults: vec![], name: "design 1".into(), files: vec![], folk: vec![], tris: vec![], paper: vec![], paper_for: (0, 0, Vec2::ZERO, 0.0, 0), folks: 0, keep: false,
        }
    }
    // the person as they stand, their middle at x = 0, their soles at y = 0. The last design is on the board when it is opened the first time
    pub fn enter(&mut self, folk: Vec<Vec3>, tris: Vec<[u32; 3]>) {
        self.show(folk, tris);
        if !self.keep {
            self.keep = true;
            self.look_for();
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
        self.pick.piece.into_iter().chain((0..self.pattern.pieces.len()).rev().filter(|i| Some(*i) != self.pick.piece)).collect()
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
        let points = self.pattern.pieces.iter().enumerate().flat_map(|(i, p)| (0..p.count()).filter(move |k| Some((i, p.own(*k).0)) != same).map(move |k| p.at(k))).chain(self.pen.iter().map(|k| k.at));
        for q in points {
            if (q.x - at.x).abs() < best.0 { (best.0, self.lines.0) = ((q.x - at.x).abs(), Some(q.x)) }
            if (q.y - at.y).abs() < best.1 { (best.1, self.lines.1) = ((q.y - at.y).abs(), Some(q.y)) }
        }
        for x in [0.0, BACK] {
            if (x - at.x).abs() < best.0 { (best.0, self.lines.0) = ((x - at.x).abs(), Some(x)) }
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
            Some(Drag::Span(_)) => { self.snap(hand, None); }
            None => {
                self.lines = (None, None);
                if !self.pen.is_empty() || matches!(self.tool, Tool::Draw | Tool::Box | Tool::Round) && x > COL {
                    self.snap(hand, None);
                }
            }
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
        self.say.clear();
        if self.mouse.0 < COL {
            if button == MouseButton::Left {
                if let Some(d) = self.rows().into_iter().find(|r| self.over(&r.1)).and_then(|r| r.0) {
                    self.act(d);
                }
            }
            return;
        }
        if button != MouseButton::Left {
            if button == MouseButton::Right && self.tool == Tool::Curve {
                if let Some((i, e, _)) = self.edge_under() {
                    self.pick = Pick { piece: Some(i), knot: None, edge: Some(e) };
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
                } else if let Some((i, k)) = self.knot_under().filter(|_| self.tool == Tool::Move) {
                    self.pick = Pick { piece: Some(i), knot: Some(k), edge: None };
                    self.drag = Some(Drag::Knot);
                } else if let Some((i, e, t)) = self.edge_under() {
                    self.pick = Pick { piece: Some(i), knot: None, edge: Some(e) };
                    let g = self.pattern.pieces[i].edge(e);
                    self.drag = Some(if self.tool == Tool::Curve { Drag::Bend(t) } else { Drag::Edge(hand, g.a, g.b) });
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
                    self.pattern.clean();
                    self.pick = Pick { piece: Some(i), knot: Some(k), edge: None };
                    self.drag = Some(Drag::Knot);
                } else {
                    self.pick = Pick { piece: self.piece_under(), ..Pick::default() };
                }
            }
            Tool::Pin => {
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
                    self.pick = Pick { piece: Some(i), knot: Some(k), edge: None };
                    self.after();
                } else {
                    self.pick = Pick { piece: self.piece_under(), ..Pick::default() };
                }
            }
            Tool::Elastic => {
                if let Some((i, e, _)) = self.edge_under() {
                    self.pick = Pick { piece: Some(i), knot: None, edge: Some(e) };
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
                            self.pattern.seams.remove(k);
                            self.seam = self.pattern.sew(s.a, b);
                            if let Some(n) = self.seam {
                                self.pattern.seams[n].pleats = s.pleats;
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
                    self.seam = self.pattern.sew(a, b);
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
                        self.pen.push(Knot { at, bend: None, pin: false, pull: 1.0, id: 0 });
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
        self.drag = None;
        self.lines = (None, None);
        self.after();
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
        self.pattern.seams[k].pleats = n.clamp(-super::pattern::MOST, super::pattern::MOST);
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
                else if n > 0 { format!(".  {n} pleats, {:.1} cm wide and {:.1} cm deep.  Type another number, Shift+P: they lie the other way, P: gathers", a.min(b) / n as f32, (a - b).abs() / n as f32 / 2.0) }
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
        self.pattern.pieces.push(p);
        self.pick = Pick { piece: Some(self.pattern.pieces.len() - 1), ..Pick::default() };
        self.after();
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
            if self.pick.edge.is_some() || self.tool == Tool::Sew && self.seam.is_some() {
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
            K::KeyP => match self.seam.and_then(|k| self.pattern.seams.get(k)).copied() {
                // (about 5 cm of what is seen to a pleat, to begin with)
                Some(s) => self.pleat(if self.shift { -s.pleats } else if s.pleats != 0 { 0 } else { (self.pattern.long(&s.a).min(self.pattern.long(&s.b)) / 0.05).round().max(1.0) as i32 }),
                None => self.say = "pleats: click a seam first, with the sewing tool (S)".into(),
            },
            K::KeyI => self.act(Do::Straight),
            K::KeyR => self.act(Do::Twist),
            K::KeyQ => self.act(Do::Turn(1)),
            K::KeyE => self.act(Do::Turn(-1)),
            K::KeyL => self.act(Do::Stuff((self.pattern.stuff + 1) % FABRICS.len())),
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
        if d == Do::Delete && self.tool == Tool::Elastic && self.pick.edge.is_some() {
            self.elastic(1.0);
            return self.tell_elastic();
        }
        // the picked seam
        if let (Some(k), Do::Delete | Do::Twist) = (self.seam.filter(|k| *k < self.pattern.seams.len()), d) {
            self.before();
            if d == Do::Delete {
                self.pattern.seams.remove(k);
                self.seam = None;
            } else {
                self.pattern.seams[k].turn ^= true;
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
        let Some(i) = i.or(match d { Do::Fold | Do::Mirror | Do::Copy | Do::Across | Do::Turn(_) | Do::Straight | Do::Delete => None, _ => Some(0) }) else {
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
        let all = &mut self.pattern;
        let l = &mut all.pieces;
        match d {
            Do::Fold => {
                if let Err(e) = all.fold(i, self.pick.edge) {
                    self.say = e.into();
                }
                self.pick = Pick { piece: Some(i), ..Pick::default() };
            }
            Do::Mirror => {
                // over the middle of the person; what lies on the middle gets its twin beside it
                let x = if l[i].back() { BACK } else { 0.0 };
                let (a, b) = l[i].span();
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
                self.pick = Pick { piece: Some(all.like(i, p, false)), ..Pick::default() };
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
                    if all.drop_knot(i, k) { self.pick.knot = None } else { self.say = "this point is needed".into() }
                }
                None => {
                    all.remove(i);
                    self.pick = Pick::default();
                }
            },
            Do::Stuff(k) => self.pattern.stuff = k,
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
            o.push((None, [8.0, y, COL - 8.0, y + 20.0], head.into()));
            y += 22.0;
            let w = (COL - 16.0) / per as f32;
            let n = l.len();
            for (i, (d, s)) in l.into_iter().enumerate() {
                let (cx, cy) = ((i % per) as f32, (i / per) as f32);
                o.push((Some(d), [8.0 + cx * w + 1.5, y + cy * 26.0, 8.0 + (cx + 1.0) * w - 1.5, y + cy * 26.0 + 23.0], s));
            }
            y += n.div_ceil(per) as f32 * 26.0 + 6.0;
        };
        let s = |s: &str| s.to_string();
        put("Tools", 2, TOOLS.iter().enumerate().map(|(i, t)| (Do::Tool(i), s(t.1))).collect());
        put("The picked piece", 2, vec![(Do::Fold, s("F  same sides")), (Do::Mirror, s("M  mirror copy")), (Do::Across, s("X  front / back")), (Do::Copy, s("Ctrl+D  copy")), (Do::Turn(1), s("Q  turn left")), (Do::Turn(-1), s("E  turn right")), (Do::Straight, s("I  straight")), (Do::Delete, s("Del  remove"))]);
        put("On the person   Space", 3, [(Hold::Flat, "flat"), (Hold::Hang, "wear"), (Hold::Loose, "let go")].map(|h| (Do::Hold(h.0), s(h.1))).to_vec());
        put("Fabric   L", 3, FABRICS.iter().enumerate().map(|(i, f)| (Do::Stuff(i), s(f.name))).collect());
        put("Design", 3, vec![(Do::Undo, s("undo")), (Do::Redo, s("redo")), (Do::New, s("new"))]);
        if !self.files.is_empty() {
            // (the last ones, if there are more than fit)
            let from = self.files.len().saturating_sub(10);
            put("Saved by itself", 2, self.files.iter().enumerate().skip(from).map(|(i, f)| (Do::Open(i), f.chars().take(13).collect())).collect());
        }
        put("", 1, vec![(Do::Leave, s("T  back to the body"))]);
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
        let spots = |p: &Piece| -> Vec<Vec2> { p.outline().iter().map(|q| px(*q)).collect() };
        for i in (0..self.pattern.pieces.len()).filter(|i| Some(*i) != self.pick.piece).chain(self.pick.piece) {
            let p = &self.pattern.pieces[i];
            let on = Some(i) == self.pick.piece;
            let bad = self.faults.get(i).copied().flatten();
            let l = spots(p);
            fill(buf, w, h, &l, if bad.is_some() { [190, 60, 52] } else { c }, if on { 0.62 } else { 0.46 });
            let col = if on { [255, 244, 230] } else { [196, 202, 212] };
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
        if matches!(self.tool, Tool::Sew | Tool::Elastic) && self.drag.is_none() && self.mouse.0 > COL {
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
            fill(buf, w, h, &l, c, 0.4);
            (0..l.len()).for_each(|k| line(buf, w, h, l[k], l[(k + 1) % l.len()], 1.8, [255, 244, 230], 1.0));
            tag(ui, buf, w, h, self.mouse.0 + 16.0, self.mouse.1 + 4.0, &format!("{:.1} x {:.1} cm", (b.x - a.x) * 100.0, (b.y - a.y) * 100.0), [255, 255, 255]);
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
                Do::Stuff(i) => i == self.pattern.stuff,
                Do::Fold => fold,
                Do::Open(i) => self.files[i] == self.name,
                _ => false,
            };
            let idle = match d {
                Do::Fold | Do::Mirror | Do::Copy | Do::Across | Do::Delete => self.pick.piece.is_none(),
                Do::Turn(_) => self.pick.piece.is_none() || fold,
                Do::Straight => self.pick.edge.is_none(),
                Do::Undo => self.back.is_empty(),
                Do::Redo => self.ahead.is_empty(),
                _ => false,
            };
            let hot = self.over(&b) && !idle;
            rect(buf, w, h, b[0], b[1], b[2], b[3], if on { [196, 120, 74] } else if hot { [74, 80, 92] } else { [44, 48, 57] }, if idle { 0.45 } else { 1.0 });
            ui.text(buf, w, h, b[0] + 6.0, b[1] + 16.0, 12, &s, if on || hot { [255, 255, 255] } else if idle { [104, 110, 122] } else { [206, 211, 220] });
        }
        // the line at the top (the lower edge of the window may be behind the taskbar): what went wrong, or what this tool does
        rect(buf, w, h, COL, 0.0, w as f32, 28.0, [14, 16, 20], 0.86);
        let tool = TOOLS.iter().find(|t| t.0 == self.tool).unwrap();
        let (s, col) = if self.say.is_empty() { (tool.3, [170, 178, 190]) } else { (self.say.as_str(), [250, 204, 120]) };
        ui.text(buf, w, h, COL + 12.0, 18.0, 12, s, col);
        let s = match self.pick.piece.map(|i| &self.pattern.pieces[i]) {
            Some(p) => { let (a, b) = p.span(); format!("{:.1} x {:.1} cm", (b.x - a.x) * 100.0, (b.y - a.y) * 100.0) }
            None => "Wheel: closer   Drag the paper to move it   Home: all of it   Shift: no snapping".into(),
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
// the place that share of the way along a chain of lines
fn share(l: &[Vec2], t: f32) -> Vec2 {
    let all: f32 = l.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = all * t;
    for w in l.windows(2) {
        let d = w[0].distance(w[1]);
        if d >= left && d > 0.0 {
            return w[0].lerp(w[1], left / d);
        }
        left -= d;
    }
    l.last().copied().unwrap_or_default()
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
fn fill(buf: &mut [u32], w: usize, h: usize, l: &[Vec2], col: [u8; 3], a: f32) {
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
                dot(buf, y * w + x, col, a);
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
