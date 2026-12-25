//! What is drawn on the board: flat pieces of cloth, each an outline of points joined by straight lines or curves, in metres.
//!
//! The board is the person's own size. x = 0 is the middle of the person seen from the front, x = BACK the middle of the person seen from
//! behind, y is the height above the floor: where a piece is drawn is where it hangs. A piece can be the same on both sides of a line
//! (`fold`): then only one half is kept, from the line round to the line again, and the other follows it.
//! A seam joins two stretches of outline, of two pieces or of one. Its ends are named by the points they lie at, so it lives through changes.
//! Inside a piece there are straight lines (pressed creases, rows of stitches) and buttons; an edge can be trimmed, or sewn down on the piece
//! it lies on (a pocket). Every piece can have a fabric, colours and a print of its own, and lies in a layer: a higher one is worn over a lower.
//! `cut` fills a piece with even triangles for the solver, and says which of their points lie along which edge (for sewing).
use glam::Vec2;
use spade::Triangulation;

pub const BACK: f32 = 1.3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Knot {
    pub at: Vec2,
    pub bend: Option<[Vec2; 2]>, // the edge from here to the next is a curve: its handles, from this point and from the next
    pub pin: bool,               // held in the air when the piece hangs
    pub pull: f32,               // elastic along the edge from here to the next: how long it wants to be, a share of how long it is cut. 1: none
    pub id: u32,                 // its name within the piece, for the seams
    pub trim: Trim,              // what is sewn along the edge from here to the next
    pub tack: bool,              // that edge is sewn down on the piece under it
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Trim {
    #[default]
    None,
    Stitch,
    Double,
    Zip,
    Piping,
    Hem, // turned over and sewn down
}
pub const TRIMS: [(Trim, &str); 6] = [(Trim::None, "none"), (Trim::Stitch, "stitch"), (Trim::Double, "double"), (Trim::Zip, "zip"), (Trim::Piping, "piping"), (Trim::Hem, "hem")];
// a line inside a piece
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Line {
    pub a: Vec2,
    pub b: Vec2,
    pub press: f32, // a crease, folded this far: degrees, 180 is flat on itself, below 0 it goes inwards. 0: only a row of stitches
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Button {
    pub at: Vec2,
    pub wide: f32, // metres across
    pub colour: [u8; 3],
}
// a place of the piece that somebody pinned to the body: the point of the skin, and how far off it on the body as modelled
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Held {
    pub at: Vec2,
    pub v: u32,
    pub off: glam::Vec3,
}
pub const PRINTS: [&str; 10] = ["plain", "stripes", "hoops", "check", "tartan", "dots", "diamonds", "flowers", "camo", "fade"];
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub stuff: usize, // of FABRICS
    pub colour: [u8; 3],
    pub second: [u8; 3], // of the print
    pub print: usize,    // of PRINTS
    pub size: f32,       // metres from one to the next
    pub turn: f32,       // degrees
}
impl Look {
    pub fn plain(stuff: usize) -> Look {
        let colour = super::FABRICS[stuff].colour.map(|c| (c.powf(1.0 / 2.2) * 255.0).round() as u8);
        Look { stuff, colour, second: [236, 230, 218], print: 0, size: 0.04, turn: 0.0 }
    }
}
#[derive(Clone, PartialEq, Debug)]
pub struct Piece {
    pub knots: Vec<Knot>,
    pub fold: Option<f32>, // the x of the line it is the same on both sides of; the knots begin and end on it
    pub look: Option<Look>, // None: the fabric of the pattern, as it is
    pub layer: i32,         // 0: next to the skin
    pub ease: f32,          // how wide it is cut round the body: a share of what is drawn. Above 1 it is loose, below it is tight (tailor.rs)
    // (of a piece that is the same on both sides: those of the kept half)
    pub lines: Vec<Line>,
    pub buttons: Vec<Button>,
    pub held: Vec<Held>,
}
impl Default for Piece {
    fn default() -> Piece {
        Piece { knots: vec![], fold: None, look: None, layer: 0, ease: 1.0, lines: vec![], buttons: vec![], held: vec![] }
    }
}
#[derive(Clone, PartialEq, Debug)]
pub struct Pattern {
    pub pieces: Vec<Piece>,
    pub seams: Vec<Seam>,
    pub stuff: usize, // of FABRICS
}

// a point of an outline by name, and whether it is the one in the mirror
pub type End = (u32, bool);
// the outline of a piece from one of its points on to another (the same one: all the way round)
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Run {
    pub piece: usize,
    pub from: End,
    pub to: End,
}
// Two of them, sewn. Which end meets which follows from both pieces being seen from outside; turn: the other way round
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Seam {
    pub a: Run,
    pub b: Run,
    pub turn: bool,
    pub pleats: i32, // the longer side lies in this many folds, below 0 the other way over; 0: it is gathered evenly
    pub press: bool, // and they are ironed in, all the way down
}
// Where a stretch is sewn to a shorter one: the points along it, where each of them goes (None: not on this side of the person), and how high
// it lies on the others (0..2, pleats). share: how much shorter the other side is
pub struct Drawn {
    pub piece: usize,
    pub line: Vec<(Vec2, Option<Vec2>, f32)>,
    pub share: f32,
    pub pleats: bool,
    pub press: bool,
    pub lie: Vec<[f32; 3]>, // of pleats, along `line`: how far along the long side, the short side, and how high it lies there (`folds`)
}
// how pleats lie: how far along the long side (0..1), how far along the short one that is, and how high it lies there
fn folds(pleats: i32, share: f32) -> Vec<[f32; 3]> {
    // (more than three layers everywhere there is no room for: what is left over is gathered)
    let long = (1.0 / share.max(0.01)).clamp(1.0, 3.0);
    let n = pleats.unsigned_abs().max(1);
    let w = 1.0 / n as f32;
    let deep = (long - 1.0) * 0.5 * w;
    let out = (w + deep) * 0.5;
    let mut l = vec![[0.0, 0.0, 0.0]];
    for i in 0..n {
        let at = i as f32 * w;
        l.push([(at * long + out) / long, at + out, 2.0]);
        l.push([(at * long + out + deep) / long, at + out - deep, 0.0]);
        l.push([(at + w).min(1.0), (at + w).min(1.0), 0.0]);
    }
    if pleats < 0 {
        l = l.iter().rev().map(|p| [1.0 - p[0], 1.0 - p[1], p[2]]).collect();
    }
    l
}
fn on(l: &[[f32; 3]], x: f32) -> [f32; 3] {
    let i = l.windows(2).position(|w| x <= w[1][0]).unwrap_or(l.len() - 2);
    let (a, b) = (l[i], l[i + 1]);
    let t = ((x - a[0]) / (b[0] - a[0]).max(1e-6)).clamp(0.0, 1.0);
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

pub const MOST: i32 = 80; // pleats in a seam
pub fn knot(x: f32, y: f32) -> Knot {
    Knot { at: Vec2::new(x, y), bend: None, pin: false, pull: 1.0, id: 0, trim: Trim::None, tack: false }
}
// the place that share of the way along a chain of lines
pub fn share(l: &[Vec2], t: f32) -> Vec2 {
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
fn over(p: Vec2, line: f32) -> Vec2 {
    Vec2::new(2.0 * line - p.x, p.y)
}
fn flip(p: Vec2) -> Vec2 {
    Vec2::new(-p.x, p.y)
}

// an edge by itself: its two ends and its handles
#[derive(Clone, Copy)]
pub struct Edge {
    pub a: Vec2,
    pub b: Vec2,
    pub bend: Option<[Vec2; 2]>,
}
impl Edge {
    pub fn at(&self, t: f32) -> Vec2 {
        let Some([p, q]) = self.bend else { return self.a.lerp(self.b, t) };
        let u = 1.0 - t;
        self.a * u * u * u + (self.a + p) * 3.0 * u * u * t + (self.b + q) * 3.0 * u * t * t + self.b * t * t * t
    }
    pub fn line(&self, n: usize) -> Vec<Vec2> {
        (0..=n).map(|i| self.at(i as f32 / n as f32)).collect()
    }
    pub fn long(&self) -> f32 {
        if self.bend.is_none() {
            return self.a.distance(self.b);
        }
        self.line(64).windows(2).map(|w| w[0].distance(w[1])).sum()
    }
    // n equal steps along it, both ends too
    pub fn even(&self, n: usize) -> Vec<Vec2> {
        self.along(&(0..=n).map(|i| i as f32 / n as f32).collect::<Vec<_>>())
    }
    // the places these shares of its length along it, from 0 rising to 1
    pub fn along(&self, at: &[f32]) -> Vec<Vec2> {
        if self.bend.is_none() {
            return at.iter().map(|t| if *t >= 1.0 { self.b } else { self.a.lerp(self.b, *t) }).collect();
        }
        let fine = self.line(256);
        let mut far = vec![0.0f32];
        for w in fine.windows(2) {
            far.push(far[far.len() - 1] + w[0].distance(w[1]));
        }
        let all = far[256];
        let mut k = 0;
        at.iter()
            .map(|t| {
                if *t <= 0.0 { return self.a }
                if *t >= 1.0 { return self.b }
                let want = all * t;
                while k < 255 && far[k + 1] < want {
                    k += 1;
                }
                fine[k].lerp(fine[k + 1], ((want - far[k]) / (far[k + 1] - far[k]).max(1e-9)).clamp(0.0, 1.0))
            })
            .collect()
    }
    // the place of it nearest to p: how far along (0..1), and how far away
    pub fn near(&self, p: Vec2) -> (f32, f32) {
        let n = if self.bend.is_some() { 48 } else { 1 };
        let l = self.line(n);
        let mut best = (0.0, f32::MAX);
        for (i, w) in l.windows(2).enumerate() {
            let d = w[1] - w[0];
            let t = ((p - w[0]).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
            let far = p.distance(w[0] + d * t);
            if far < best.1 {
                best = ((i as f32 + t) / n as f32, far);
            }
        }
        best
    }
}

impl Piece {
    pub fn new(knots: Vec<Knot>) -> Piece {
        let mut p = Piece { knots, ..Piece::default() };
        p.name();
        p
    }
    // every point gets a name of its own
    fn name(&mut self) {
        (0..).zip(&mut self.knots).for_each(|(i, k)| k.id = i + 1);
    }
    pub fn square(a: Vec2, b: Vec2) -> Piece {
        Piece::new(vec![knot(a.x, a.y), knot(b.x, a.y), knot(b.x, b.y), knot(a.x, b.y)])
    }
    pub fn round(a: Vec2, b: Vec2) -> Piece {
        let (m, r) = ((a + b) * 0.5, (b - a) * 0.5);
        let k = 0.5522848;
        let (x, y) = (Vec2::new(r.x, 0.0), Vec2::new(0.0, r.y));
        let one = |at: Vec2, p: Vec2, q: Vec2| Knot { at, bend: Some([p * k, q * k]), pin: false, pull: 1.0, id: 0, trim: Trim::None, tack: false };
        Piece::new(vec![one(m + x, y, x), one(m + y, -x, y), one(m - x, -y, -x), one(m - y, x, -y)])
    }

    // ---- the whole outline, both halves. Points and edges are counted along it; an edge has the number of the point it begins at
    pub fn count(&self) -> usize {
        let n = self.knots.len();
        if self.fold.is_some() { 2 * n - 2 } else { n }
    }
    // which kept point that is, and whether it is seen in the mirror
    pub fn own(&self, i: usize) -> (usize, bool) {
        let n = self.knots.len();
        if self.fold.is_some() && i >= n { (2 * n - 2 - i, true) } else { (i, false) }
    }
    // the same for an edge
    pub fn own_edge(&self, e: usize) -> (usize, bool) {
        let n = self.knots.len();
        if self.fold.is_some() && e >= n - 1 { (2 * n - 3 - e, true) } else { (e, false) }
    }
    // the edge that lies the same on the other side
    pub fn twin(&self, e: usize) -> Option<usize> {
        self.fold.map(|_| 2 * self.knots.len() - 3 - e)
    }
    // the name of a point of the outline, and the point of that name
    pub fn end(&self, i: usize) -> End {
        let (k, m) = self.own(i % self.count());
        (self.knots[k].id, m)
    }
    pub fn find(&self, e: End) -> Option<usize> {
        let k = self.knots.iter().position(|k| k.id == e.0)?;
        Some(if e.1 && self.fold.is_some() && !self.on_fold(k) { 2 * self.knots.len() - 2 - k } else { k })
    }
    // the same place on the other side
    fn across(&self, e: End) -> End {
        let k = self.knots.iter().position(|k| k.id == e.0).unwrap_or(0);
        (e.0, !e.1 && !self.on_fold(k))
    }
    // does it go round against the clock?
    pub fn left(&self) -> bool {
        area(&self.outline()) > 0.0
    }
    // the ends of the kept half stay on the line
    pub fn on_fold(&self, i: usize) -> bool {
        self.fold.is_some() && (i == 0 || i == self.knots.len() - 1)
    }
    pub fn at(&self, i: usize) -> Vec2 {
        let (k, m) = self.own(i);
        if m { over(self.knots[k].at, self.fold.unwrap()) } else { self.knots[k].at }
    }
    pub fn edge(&self, e: usize) -> Edge {
        let (k, m) = self.own_edge(e);
        let b = self.knots[k].bend;
        let bend = if m { b.map(|[p, q]| [flip(q), flip(p)]) } else { b };
        Edge { a: self.at(e), b: self.at((e + 1) % self.count()), bend }
    }
    pub fn elastic(&self, e: usize) -> f32 {
        self.knots[self.own_edge(e).0].pull
    }
    pub fn set_pull(&mut self, e: usize, to: f32) {
        let k = self.own_edge(e).0;
        self.knots[k].pull = to;
    }
    // the knot that says what the edge is like
    pub fn edge_knot(&mut self, e: usize) -> &mut Knot {
        let k = self.own_edge(e).0;
        &mut self.knots[k]
    }
    pub fn trim(&self, e: usize) -> Trim {
        self.knots[self.own_edge(e).0].trim
    }
    pub fn tacked(&self, e: usize) -> bool {
        self.knots[self.own_edge(e).0].tack
    }
    // the lines and buttons on both sides
    pub fn all_lines(&self) -> Vec<Line> {
        self.lines.iter().flat_map(|l| [Some(*l), self.fold.filter(|f| (l.a.x - f).abs() + (l.b.x - f).abs() > 0.004).map(|f| Line { a: over(l.a, f), b: over(l.b, f), press: l.press })]).flatten().collect()
    }
    pub fn all_buttons(&self) -> Vec<Button> {
        self.buttons.iter().flat_map(|b| [Some(*b), self.fold.filter(|f| (b.at.x - f).abs() > 0.004).map(|f| Button { at: over(b.at, f), ..*b })]).flatten().collect()
    }
    // a place of the piece as it is kept: on the half that is
    pub fn kept(&self, q: Vec2) -> Vec2 {
        match self.fold {
            Some(f) if (q.x - f) * (self.knots.iter().map(|k| k.at.x - f).sum::<f32>()) < 0.0 => over(q, f),
            _ => q,
        }
    }
    fn inner(&mut self, go: impl Fn(Vec2) -> Vec2) {
        self.lines.iter_mut().for_each(|l| (l.a, l.b) = (go(l.a), go(l.b)));
        self.buttons.iter_mut().for_each(|b| b.at = go(b.at));
        self.held.iter_mut().for_each(|b| b.at = go(b.at));
    }
    // where the elastic is: every triangle of a cut within this far of an edge that has it, the way that edge runs there and how much it pulls
    pub fn snug(&self, c: &Cut, wide: f32) -> Vec<Option<(Vec2, f32)>> {
        let l: Vec<(Edge, f32)> = self.edges().enumerate().map(|(i, e)| (e, self.elastic(i))).filter(|e| e.1 < 0.999).collect();
        c.tris.iter().map(|t| {
            let m = t.iter().map(|i| c.flat[*i as usize]).sum::<Vec2>() / 3.0;
            l.iter().map(|(e, k)| (e, k, e.near(m))).filter(|x| x.2.1 < wide).min_by(|a, b| a.2.1.total_cmp(&b.2.1)).map(|(e, k, (t, _))| ((e.at((t + 0.02).min(1.0)) - e.at((t - 0.02).max(0.0))).normalize_or(Vec2::X), *k))
        }).collect()
    }
    pub fn edges(&self) -> impl Iterator<Item = Edge> + '_ {
        (0..self.count()).map(|e| self.edge(e))
    }
    // the outline as a chain of short lines
    pub fn outline(&self) -> Vec<Vec2> {
        self.edges().flat_map(|e| { let mut l = e.line(if e.bend.is_some() { 32 } else { 1 }); l.pop(); l }).collect()
    }
    pub fn span(&self) -> (Vec2, Vec2) {
        self.outline().iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)))
    }
    pub fn middle(&self) -> Vec2 {
        let (a, b) = self.span();
        (a + b) * 0.5
    }
    pub fn holds(&self, p: Vec2) -> bool {
        inside(&self.outline(), p)
    }
    pub fn area(&self) -> f32 {
        area(&self.outline()).abs()
    }
    pub fn back(&self) -> bool {
        self.middle().x > BACK * 0.5
    }

    // ---- changing it
    pub fn put(&mut self, i: usize, at: Vec2) {
        let (k, m) = self.own(i);
        let at = match self.fold {
            Some(f) if self.on_fold(k) => Vec2::new(f, at.y),
            Some(f) if m => over(at, f),
            _ => at,
        };
        self.knots[k].at = at;
    }
    pub fn shape(&mut self, e: usize, bend: Option<[Vec2; 2]>) {
        let (k, m) = self.own_edge(e);
        self.knots[k].bend = if m { bend.map(|[p, q]| [flip(q), flip(p)]) } else { bend };
    }
    // bends an edge so that the place t of it comes to lie at `to`
    pub fn pull(&mut self, e: usize, t: f32, to: Vec2) {
        let mut g = self.edge(e);
        let third = (g.b - g.a) / 3.0;
        let [p, q] = g.bend.unwrap_or([third, -third]);
        g.bend = Some([p, q]);
        let t = t.clamp(0.12, 0.88);
        let by = to - g.at(t);
        // (near one end mostly the handle of that end moves)
        let w = if t < 1.0 / 6.0 { 0.0 } else if t < 0.5 { ((6.0 * t - 1.0) / 2.0).powi(3) / 2.0 } else if t < 5.0 / 6.0 { (1.0 - ((6.0 * (1.0 - t) - 1.0) / 2.0).powi(3)) / 2.0 + 0.5 } else { 1.0 };
        let u = 1.0 - t;
        self.shape(e, Some([p + by * ((1.0 - w) / (3.0 * t * u * u)), q + by * (w / (3.0 * t * t * u))]));
    }
    // a new point on an edge, which keeps its shape. Says which point of the outline it is
    pub fn split(&mut self, e: usize, t: f32) -> usize {
        let (k, m) = self.own_edge(e);
        let t = (if m { 1.0 - t } else { t }).clamp(0.02, 0.98);
        let next = self.knots[(k + 1) % self.knots.len()].at;
        let here = self.knots[k];
        let g = Edge { a: here.at, b: next, bend: here.bend };
        let mut new = Knot { at: g.at(t), bend: None, pin: false, pull: here.pull, id: self.knots.iter().map(|k| k.id).max().unwrap_or(0) + 1, trim: here.trim, tack: here.tack };
        if let Some([p, q]) = here.bend {
            let (a, b, c, d) = (g.a, g.a + p, g.b + q, g.b);
            let (ab, bc, cd) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
            let (abc, bcd) = (ab.lerp(bc, t), bc.lerp(cd, t));
            self.knots[k].bend = Some([ab - a, abc - new.at]);
            new.bend = Some([bcd - new.at, cd - d]);
        }
        self.knots.insert(k + 1, new);
        if m { self.count() - (k + 1) } else { k + 1 }
    }
    // takes a point out; false: it is needed
    pub fn drop_knot(&mut self, i: usize) -> bool {
        let (k, _) = self.own(i);
        let n = self.knots.len();
        if self.on_fold(k) || n <= 3 {
            return false;
        }
        let before = (k + n - 1) % n;
        let (a, b) = (self.knots[before].bend, self.knots[k].bend);
        self.knots[before].bend = match (a, b) {
            (None, None) => None,
            _ => {
                let (from, to) = (self.knots[before].at, self.knots[(k + 1) % n].at);
                let third = (to - from) / 3.0;
                // (one curve over both edges: its handles reach about as much further as it is longer)
                Some([a.map_or(third, |a| a[0] * 1.6), b.map_or(-third, |b| b[1] * 1.6)])
            }
        };
        self.knots.remove(k);
        true
    }
    pub fn shift(&mut self, by: Vec2) {
        self.knots.iter_mut().for_each(|k| k.at += by);
        self.inner(|q| q + by);
        self.fold = self.fold.map(|f| f + by.x);
    }
    // turned round its middle. (On the fold it cannot be: the line is upright)
    pub fn turn(&mut self, angle: f32) -> bool {
        if self.fold.is_some() {
            return false;
        }
        let (m, r) = (self.middle(), Vec2::from_angle(angle));
        for k in &mut self.knots {
            k.at = m + r.rotate(k.at - m);
            k.bend = k.bend.map(|b| b.map(|h| r.rotate(h)));
        }
        self.inner(|q| m + r.rotate(q - m));
        true
    }
    // seen in a mirror that stands at x
    pub fn mirrored(&self, x: f32) -> Piece {
        let mut p = self.clone();
        for k in &mut p.knots {
            k.at = over(k.at, x);
            k.bend = k.bend.map(|b| b.map(flip));
        }
        p.fold = p.fold.map(|f| 2.0 * x - f);
        p.inner(|q| over(q, x));
        // (pinned to the left arm on the left: its copy is pinned by hand)
        p.held.clear();
        p
    }
    // An edge as long as asked. The edge and its curve grow or shrink as they are; the far end moves (the near one if the far one is on the fold)
    pub fn stretch(&mut self, e: usize, long: f32) -> bool {
        let g = self.edge(e);
        let now = g.long();
        if !(now > 1e-4 && long > 0.004 && long < 9.0) {
            return false;
        }
        let k = long / now;
        let far = (e + 1) % self.count();
        let (stuck, stuck_too) = (self.on_fold(self.own(far).0), self.on_fold(self.own(e).0));
        // (both ends on the fold, or an end that can only go up and down while the edge goes askew: it is not a matter of moving one point)
        if stuck && stuck_too {
            return false;
        }
        if stuck {
            self.put(e, g.b + (g.a - g.b) * k);
        } else {
            self.put(far, g.a + (g.b - g.a) * k);
        }
        self.shape(e, g.bend.map(|b| b.map(|h| h * k)));
        true
    }
    // Both sides the same from now on. With an upright straight edge picked that edge is the line and the piece is doubled over it;
    // else the line is the piece's own middle, and what is left of it follows what is right of it
    pub fn fold_on(&mut self, edge: Option<usize>) -> Result<(), &'static str> {
        if self.fold.is_some() {
            return Ok(());
        }
        let n = self.knots.len();
        if let Some(e) = edge {
            let g = self.edge(e);
            let x = (g.a.x + g.b.x) * 0.5;
            if g.bend.is_none() && (g.a.x - g.b.x).abs() < 0.004 {
                let mut l: Vec<Knot> = (0..n).map(|i| self.knots[(e + 1 + i) % n]).collect();
                let side = (self.middle().x - x).signum();
                if l[1..n - 1].iter().all(|k| (k.at.x - x) * side > 0.001) {
                    (l[0].at.x, l[n - 1].at.x, l[n - 1].bend, l[n - 1].pull) = (x, x, None, 1.0);
                    (self.knots, self.fold) = (l, Some(x));
                    return Ok(());
                }
            }
        }
        let x = self.middle().x;
        let mut p = self.clone();
        p.knots.iter_mut().filter(|k| (k.at.x - x).abs() < 0.002).for_each(|k| k.at.x = x);
        // a point wherever an edge goes over the line
        let mut e = 0;
        while e < p.knots.len() {
            let g = p.edge(e);
            let side = |t: f32| g.at(t).x - x;
            let mut cut = None;
            for i in 0..64 {
                let (mut a, mut b) = (i as f32 / 64.0, (i + 1) as f32 / 64.0);
                if side(a) * side(b) < 0.0 || side(b) == 0.0 && b < 1.0 {
                    for _ in 0..24 {
                        let m = (a + b) * 0.5;
                        if side(a) * side(m) <= 0.0 { b = m } else { a = m }
                    }
                    if a > 0.001 && b < 0.999 {
                        cut = Some((a + b) * 0.5);
                        break;
                    }
                }
            }
            if let Some(t) = cut {
                let k = p.split(e, t);
                p.knots[k].at.x = x;
            }
            e += 1;
        }
        let on: Vec<usize> = (0..p.knots.len()).filter(|i| p.knots[*i].at.x == x).collect();
        let [a, b] = on[..] else { return Err("the middle line has to go through the piece just once") };
        let n = p.knots.len();
        let half = |from: usize, to: usize| -> Vec<Knot> { (0..=(to + n - from) % n).map(|i| p.knots[(from + i) % n]).collect() };
        let right = |l: &Vec<Knot>| l.len() > 2 && l[1..l.len() - 1].iter().all(|k| k.at.x > x);
        let one = |l: &Vec<Knot>| l.len() == 2 && l[0].bend.is_some_and(|b| b[0].x + b[1].x > 0.0);
        let l = [half(a, b), half(b, a)].into_iter().find(|l| right(l) || one(l)).ok_or("the middle line has to go through the piece just once")?;
        (self.knots, self.fold) = (l, Some(x));
        // (what is on the other half goes: it would be there twice)
        self.lines.retain(|l| l.a.x + l.b.x >= 2.0 * x - 1e-4);
        self.buttons.retain(|b| b.at.x >= x - 1e-4);
        let last = self.knots.len() - 1;
        (self.knots[last].bend, self.knots[last].pull) = (None, 1.0);
        // (level where it goes over the line, or there would be a corner)
        if let Some(b) = &mut self.knots[0].bend { if b[0].y.abs() < 0.35 * b[0].x.abs() { b[0].y = 0.0 } }
        if let Some(b) = &mut self.knots[last - 1].bend { if b[1].y.abs() < 0.35 * b[1].x.abs() { b[1].y = 0.0 } }
        Ok(())
    }
    pub fn fold_off(&mut self) {
        if self.fold.is_some() {
            let l = (0..self.count()).map(|i| Knot { at: self.at(i), bend: self.edge(i).bend, pull: self.elastic(i), trim: self.trim(i), tack: self.tacked(i), ..self.knots[self.own(i).0] }).collect();
            (self.lines, self.buttons) = (self.all_lines(), self.all_buttons());
            (self.knots, self.fold) = (l, None);
            self.name();
        }
    }
    // the points it hangs from: those that are pinned, or else the highest
    pub fn hung(&self) -> Vec<usize> {
        let n = self.count();
        let l: Vec<usize> = (0..n).filter(|i| self.knots[self.own(*i).0].pin).collect();
        if !l.is_empty() {
            return l;
        }
        let top = (0..n).map(|i| self.at(i).y).fold(f32::MIN, f32::max);
        (0..n).filter(|i| self.at(*i).y > top - 0.02).collect()
    }
}

fn area(l: &[Vec2]) -> f32 {
    (0..l.len()).map(|i| l[i].perp_dot(l[(i + 1) % l.len()])).sum::<f32>() * 0.5
}
fn inside(l: &[Vec2], p: Vec2) -> bool {
    let mut odd = false;
    for i in 0..l.len() {
        let (a, b) = (l[i], l[(i + 1) % l.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) {
            odd = !odd;
        }
    }
    odd
}
fn crosses(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    if a.min(b).cmpgt(c.max(d)).any() || c.min(d).cmpgt(a.max(b)).any() {
        return false;
    }
    let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
    side(a, b, c) * side(a, b, d) <= 0.0 && side(c, d, a) * side(c, d, b) <= 0.0
}

// a piece filled with triangles
#[derive(Debug)]
pub struct Cut {
    pub flat: Vec<Vec2>,
    pub tris: Vec<[u32; 3]>,
    pub along: Vec<Vec<u32>>, // for every edge of the outline: the points on it, both ends too
    pub lines: Vec<Vec<u32>>, // for every line that was asked for: the points on it
    pub dots: Vec<Option<u32>>, // for every place that was asked for: the point there. None: it is not on the piece
}
impl Cut {
    // the triangle a place is in and its share of each corner; for one just beside the cloth the nearest
    pub fn find(&self, q: Vec2) -> (usize, [f32; 3]) {
        let mut best = (0, [1.0, 0.0, 0.0], f32::MIN);
        for (i, t) in self.tris.iter().enumerate() {
            let [a, b, c] = t.map(|v| self.flat[v as usize]);
            let all = (b - a).perp_dot(c - a);
            let w = [(b - q).perp_dot(c - q) / all, (c - q).perp_dot(a - q) / all, (a - q).perp_dot(b - q) / all];
            let least = w[0].min(w[1]).min(w[2]);
            if least > best.2 {
                best = (i, w, least);
                if least >= 0.0 {
                    break;
                }
            }
        }
        (best.0, best.1)
    }
}

// gap: how far apart its points are. marks: where on an edge they have to be (shares of its length, 0 to 1), for those that are sewn
// lines: stretches of straight line whose points it has to have, and edges between them; dots: single places
pub fn cut(p: &Piece, gap: f32, marks: &[Vec<f32>], lines: &[[Vec2; 2]], dots: &[Vec2]) -> Result<Cut, &'static str> {
    let n = p.count();
    if n < 2 || p.area() < 0.0004 {
        return Err("too small");
    }
    let (mut flat, mut along): (Vec<Vec2>, Vec<Vec<u32>>) = (vec![], vec![]);
    for (k, e) in p.edges().enumerate() {
        let long = e.long();
        if long < 0.002 {
            return Err("two points lie on each other");
        }
        let l = match marks.get(k).filter(|m| m.len() > 1) {
            Some(m) => e.along(m),
            None => e.even(((long / gap).round() as usize).max(if e.bend.is_some() { 2 } else { 1 })),
        };
        let from = flat.len() as u32;
        along.push((0..l.len() as u32).map(|i| from + i).collect());
        flat.extend(&l[..l.len() - 1]);
    }
    let rim = flat.len();
    *along.last_mut().unwrap().last_mut().unwrap() = 0;
    for i in 0..rim {
        for j in i + 2..rim {
            if (i > 0 || j < rim - 1) && crosses(flat[i], flat[(i + 1) % rim], flat[j], flat[(j + 1) % rim]) {
                return Err("its outline crosses itself");
            }
        }
    }
    let edge = flat.clone();
    let free = |q: Vec2| (0..rim).all(|i| {
        let (a, d) = (edge[i], edge[(i + 1) % rim] - edge[i]);
        let t = ((q - a).dot(d) / d.length_squared()).clamp(0.0, 1.0);
        q.distance_squared(a + d * t) > gap * gap * 0.36
    });
    // a place that is wanted: a point there, unless there is one so near that it can serve
    let want = |flat: &mut Vec<Vec2>, q: Vec2, near: f32| -> Option<u32> {
        let i = (0..flat.len()).min_by(|a, b| flat[*a].distance_squared(q).total_cmp(&flat[*b].distance_squared(q)))?;
        if flat[i].distance(q) < near * gap {
            return Some(i as u32);
        }
        // (none so near the outline that nothing fits between)
        (inside(&edge, q) && (0..rim).all(|i| { let (a, d) = (edge[i], edge[(i + 1) % rim] - edge[i]); q.distance(a + d * ((q - a).dot(d) / d.length_squared()).clamp(0.0, 1.0)) > 0.12 * gap })).then(|| { flat.push(q); flat.len() as u32 - 1 })
    };
    let mut ties: Vec<(u32, u32)> = vec![];
    let lines: Vec<Vec<u32>> = lines.iter().map(|[a, b]| {
        let n = (a.distance(*b) / gap).round().max(1.0) as usize;
        let mut l: Vec<u32> = (0..=n).filter_map(|i| want(&mut flat, a.lerp(*b, i as f32 / n as f32), if i == 0 || i == n { 0.55 } else { 0.35 })).collect();
        l.dedup();
        ties.extend(l.windows(2).map(|w| (w[0], w[1])));
        l
    }).collect();
    let dots: Vec<Option<u32>> = dots.iter().map(|q| want(&mut flat, *q, 0.4)).collect();
    let set = flat.len();
    let fixed: Vec<Vec2> = flat[rim..].to_vec();
    // inside: rows of points, every other row half a step over, so that the triangles are nearly all alike
    let (lo, hi) = edge.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), q| (a.min(*q), b.max(*q)));
    let up = gap * 0.8660254;
    let mid = (lo + hi) * 0.5;
    let (rows, cols) = (((hi.y - lo.y) / up * 0.5) as i32 + 1, ((hi.x - lo.x) / gap * 0.5) as i32 + 2);
    for j in -rows..=rows {
        for i in -cols..=cols {
            let q = mid + Vec2::new((i as f32 + if j % 2 != 0 { 0.5 } else { 0.0 }) * gap, j as f32 * up);
            if inside(&edge, q) && free(q) && fixed.iter().all(|f| f.distance_squared(q) > gap * gap * 0.36) {
                flat.push(q);
            }
        }
    }
    let mut tris = fill(&flat, rim, &ties)?;
    // those near the outline move to the middle of their neighbours: no thin triangles there
    for _ in 0..3 {
        let mut sum = vec![(Vec2::ZERO, 0.0f32); flat.len()];
        for t in &tris {
            for k in 0..3 {
                for o in [t[(k + 1) % 3], t[(k + 2) % 3]] {
                    let s = &mut sum[t[k] as usize];
                    *s = (s.0 + flat[o as usize], s.1 + 1.0);
                }
            }
        }
        for i in set..flat.len() {
            if sum[i].1 > 0.0 {
                flat[i] = sum[i].0 / sum[i].1;
            }
        }
        tris = fill(&flat, rim, &ties)?;
    }
    Ok(Cut { flat, tris, along, lines, dots })
}

// Delaunay triangles between the points, the first `rim` of which are the outline, in turn
// ties: other points with an edge between them
fn fill(flat: &[Vec2], rim: usize, ties: &[(u32, u32)]) -> Result<Vec<[u32; 3]>, &'static str> {
    const BAD: &str = "it cannot be filled with cloth";
    let mut t = spade::ConstrainedDelaunayTriangulation::<spade::Point2<f64>>::new();
    let mut who = vec![];
    for (i, p) in flat.iter().enumerate() {
        let h = t.insert(spade::Point2::new(p.x as f64, p.y as f64)).map_err(|_| BAD)?;
        if h.index() != i {
            return Err(BAD);
        }
        who.push(h);
    }
    for i in 0..rim {
        let (a, b) = (who[i], who[(i + 1) % rim]);
        if !t.can_add_constraint(a, b) {
            return Err(BAD);
        }
        t.add_constraint(a, b);
    }
    for (a, b) in ties {
        let (a, b) = (who[*a as usize], who[*b as usize]);
        if a != b && t.can_add_constraint(a, b) {
            t.add_constraint(a, b);
        }
    }
    let edge = &flat[..rim];
    let l: Vec<[u32; 3]> = t
        .inner_faces()
        .map(|f| f.vertices().map(|v| v.fix().index() as u32))
        .filter(|t| {
            let [a, b, c] = t.map(|i| flat[i as usize]);
            // (one with a point that is not on the outline is inside: no triangle goes over the outline)
            (b - a).perp_dot(c - a) > 1e-7 && (t.iter().any(|i| *i as usize >= rim) || inside(edge, (a + b + c) / 3.0))
        })
        .collect();
    if l.is_empty() { Err(BAD) } else { Ok(l) }
}

const FINE: f32 = 0.7;
const CROWD: f32 = 0.16; // points that are sewn lie no nearer to each other than this share of the usual

impl Pattern {
    pub fn new() -> Pattern {
        Pattern { pieces: vec![], seams: vec![], stuff: 1 }
    }

    // ---- seams
    // the edges of a run, in turn. Empty: one of its ends is no more
    pub fn edges(&self, r: &Run) -> Vec<usize> {
        let Some(p) = self.pieces.get(r.piece) else { return vec![] };
        let (Some(a), Some(b)) = (p.find(r.from), p.find(r.to)) else { return vec![] };
        let n = p.count();
        let many = if a == b { n } else { (b + n - a) % n };
        (0..many).map(|i| (a + i) % n).collect()
    }
    pub fn run(&self, piece: usize, edge: usize) -> Run {
        let p = &self.pieces[piece];
        Run { piece, from: p.end(edge), to: p.end(edge + 1) }
    }
    // One more edge at either end of a run. None: it is not next to it
    pub fn longer(&self, r: &Run, piece: usize, edge: usize) -> Option<Run> {
        let l = self.edges(r);
        let p = &self.pieces[r.piece];
        let n = p.count();
        if piece != r.piece || l.contains(&edge) || l.is_empty() {
            return None;
        }
        if (l[l.len() - 1] + 1) % n == edge {
            Some(Run { to: p.end(edge + 1), ..*r })
        } else if (edge + 1) % n == l[0] {
            Some(Run { from: p.end(edge), ..*r })
        } else {
            None
        }
    }
    pub fn long(&self, r: &Run) -> f32 {
        self.edges(r).iter().map(|e| self.pieces[r.piece].edge(*e).long()).sum()
    }
    fn other(&self, r: &Run) -> Run {
        let p = &self.pieces[r.piece];
        Run { piece: r.piece, from: p.across(r.to), to: p.across(r.from) }
    }
    fn touch(&self, a: &Run, b: &Run) -> bool {
        a.piece == b.piece && { let l = self.edges(b); self.edges(a).iter().any(|e| l.contains(e)) }
    }
    // both pieces are the same on both sides: what is sewn on one side is sewn on the other as well
    pub fn twin(&self, s: &Seam) -> Option<Seam> {
        if [&s.a, &s.b].iter().any(|r| self.pieces[r.piece].fold.is_none()) {
            return None;
        }
        let t = Seam { a: self.other(&s.a), b: self.other(&s.b), ..*s };
        let free = [&t.a, &t.b].iter().all(|x| [&s.a, &s.b].iter().all(|y| !self.touch(x, y)));
        free.then_some(t)
    }
    // Seen from outside, two edges that meet run against each other. Is the beginning of one sewn to the end of the other?
    pub fn reversed(&self, s: &Seam) -> bool {
        (self.pieces[s.a.piece].left() == self.pieces[s.b.piece].left()) != s.turn
    }
    pub fn all(&self) -> Vec<Seam> {
        self.seams.iter().flat_map(|s| [Some(*s), self.twin(s)]).flatten().collect()
    }
    pub fn sewn(&self, piece: usize) -> bool {
        self.seams.iter().any(|s| s.a.piece == piece || s.b.piece == piece)
    }
    // the seam an edge is in, and the stretch of it that edge lies on
    pub fn seam_at(&self, piece: usize, edge: usize) -> Option<(usize, Run)> {
        let r = self.run(piece, edge);
        self.seams.iter().enumerate().find_map(|(i, s)| [Some(*s), self.twin(s)].into_iter().flatten().flat_map(|s| [s.a, s.b]).find(|x| self.touch(x, &r)).map(|x| (i, x)))
    }
    // Where a stretch is on the person: x from the middle, y the height
    fn place(&self, r: &Run) -> Vec2 {
        let p = &self.pieces[r.piece];
        let l = self.edges(r);
        let m = l.iter().map(|e| p.edge(*e).at(0.5)).sum::<Vec2>() / l.len().max(1) as f32;
        if p.back() { Vec2::new(BACK - m.x, m.y) } else { m }
    }
    // Two stretches are sewn. A piece that is the same on both sides offers two places: the one on the side of the other is meant.
    // What was sewn there before is undone. None: they cannot be sewn to each other
    pub fn sew(&mut self, a: Run, b: Run) -> Option<usize> {
        let mut b = b;
        if a.piece != b.piece && self.pieces[b.piece].fold.is_some() {
            let o = self.other(&b);
            if self.place(&o).distance(self.place(&a)) + 0.01 < self.place(&b).distance(self.place(&a)) {
                b = o;
            }
        }
        if self.edges(&a).is_empty() || self.edges(&b).is_empty() || self.touch(&a, &b) {
            return None;
        }
        self.seams.push(Seam { a, b, turn: false, pleats: 0, press: false });
        self.clean();
        Some(self.seams.len() - 1)
    }
    // no edge in two seams (the later one stays), none whose ends are gone
    pub fn clean(&mut self) {
        let mut taken: Vec<Run> = vec![];
        let mut keep = vec![];
        for s in self.seams.iter().rev() {
            if s.a.piece >= self.pieces.len() || s.b.piece >= self.pieces.len() || self.edges(&s.a).is_empty() || self.edges(&s.b).is_empty() || self.touch(&s.a, &s.b) {
                continue;
            }
            let l: Vec<Run> = [Some(*s), self.twin(s)].into_iter().flatten().flat_map(|s| [s.a, s.b]).collect();
            if l.iter().all(|r| taken.iter().all(|t| !self.touch(r, t))) {
                taken.extend(l);
                keep.push(*s);
            }
        }
        keep.reverse();
        self.seams = keep;
    }
    // ---- changes of a piece that its seams have to follow
    pub fn remove(&mut self, i: usize) {
        self.pieces.remove(i);
        self.seams.retain(|s| s.a.piece != i && s.b.piece != i);
        for s in &mut self.seams {
            for r in [&mut s.a, &mut s.b] {
                r.piece -= (r.piece > i) as usize;
            }
        }
    }
    pub fn drop_knot(&mut self, i: usize, k: usize) -> bool {
        let p = &self.pieces[i];
        let n = p.count();
        let (gone, before, after) = (p.end(k), p.end(k + n - 1), p.end(k + 1));
        let twins = [(gone, before, after), (p.across(gone), p.across(after), p.across(before))];
        if !self.pieces[i].drop_knot(k) {
            return false;
        }
        // (a seam that ended there goes on to the next point)
        for s in &mut self.seams {
            for r in [&mut s.a, &mut s.b].into_iter().filter(|r| r.piece == i) {
                for t in &twins {
                    if r.from == t.0 { r.from = t.1 }
                    if r.to == t.0 { r.to = t.2 }
                }
            }
        }
        self.clean();
        true
    }
    // the same on both sides, or not any more: the ends of the seams are found again where they lay
    pub fn fold(&mut self, i: usize, edge: Option<usize>) -> Result<(), &'static str> {
        let mut new = self.pieces[i].clone();
        let mut seams = self.seams.clone();
        if new.fold.is_some() {
            new.fold_off();
            seams = self.all();
        } else {
            new.fold_on(edge)?;
        }
        let old = &self.pieces[i];
        let to = |e: End| -> Option<End> {
            let at = old.at(old.find(e)?);
            let k = (0..new.count()).min_by(|a, b| new.at(*a).distance(at).total_cmp(&new.at(*b).distance(at)))?;
            (new.at(k).distance(at) < 0.01).then(|| new.end(k))
        };
        seams.retain_mut(|s| [&mut s.a, &mut s.b].into_iter().filter(|r| r.piece == i).all(|r| match (to(r.from), to(r.to)) {
            (Some(a), Some(b)) => { (r.from, r.to) = (a, b); true }
            _ => false,
        }));
        (self.pieces[i], self.seams) = (new, seams);
        self.clean();
        Ok(())
    }
    // Another piece like this one (already changed to `p`), sewn to itself as this one is. `sides`: it is its mirror image, and is sewn to the
    // other side of whatever this one is sewn to
    pub fn like(&mut self, i: usize, p: Piece, sides: bool) -> usize {
        self.pieces.push(p);
        let n = self.pieces.len() - 1;
        let mut new = vec![];
        for s in &self.seams {
            let mut t = *s;
            if s.a.piece == i && s.b.piece == i {
                (t.a.piece, t.b.piece) = (n, n);
                new.push(t);
            } else if sides && (s.a.piece == i || s.b.piece == i) {
                let (me, it) = if s.a.piece == i { (&mut t.a, &mut t.b) } else { (&mut t.b, &mut t.a) };
                me.piece = n;
                if self.pieces[it.piece].fold.is_some() && !self.touch(it, &self.other(it)) {
                    *it = self.other(it);
                    if self.edges(it).first().is_some_and(|e| self.seam_at(it.piece, *e).is_none()) {
                        new.push(t);
                    }
                }
            }
        }
        self.seams.extend(new);
        self.clean();
        n
    }

    // ---- all pieces filled with cloth, and which of their points are one: ((piece, point), (piece, point))
    pub fn cut(&self) -> (Vec<Result<Cut, &'static str>>, Vec<[(usize, u32); 2]>) {
        let c = self.cut_all();
        (c.0, c.1)
    }
    // how much shorter the shorter side of a seam is
    pub fn share(&self, s: &Seam) -> f32 {
        let (a, b) = (self.long(&s.a), self.long(&s.b));
        a.min(b) / a.max(b).max(1e-6)
    }
    // The creases that are ironed in: those drawn on a piece, and those of pressed pleats, from the seam straight on over the piece
    pub fn creases(&self) -> Vec<Vec<Line>> {
        let mut o: Vec<Vec<Line>> = self.pieces.iter().map(|p| p.all_lines()).collect();
        for s in self.all().iter().filter(|s| s.press && s.pleats != 0 && self.share(s) < 0.95) {
            let l = self.long(&s.a) < self.long(&s.b);
            let (r, back) = if l { (&s.b, self.reversed(s)) } else { (&s.a, false) };
            let p = &self.pieces[r.piece];
            let line: Vec<Vec2> = self.edges(r).iter().flat_map(|e| p.edge(*e).line(32)).collect();
            let edge = p.outline();
            let round = if p.left() { 1.0 } else { -1.0 };
            for f in folds(s.pleats, self.share(s)).windows(3).filter(|w| w[1][2] != w[0][2] || w[1][2] != w[2][2]) {
                let (x, turns) = (f[1][0], (f[1][1] - f[0][1]) * (f[2][1] - f[1][1]) < 0.0);
                if !turns {
                    continue;
                }
                let x = if back { 1.0 - x } else { x };
                let from = share(&line, x);
                let way = (share(&line, (x + 0.02).min(1.0)) - share(&line, (x - 0.02).max(0.0))).normalize_or(Vec2::X).perp() * round;
                // to where it leaves the piece
                let mut far = f32::MAX;
                for i in 0..edge.len() {
                    let (a, d) = (edge[i], edge[(i + 1) % edge.len()] - edge[i]);
                    let k = way.perp_dot(d);
                    if k.abs() > 1e-9 {
                        let (t, u) = ((a - from).perp_dot(d) / k, (a - from).perp_dot(way) / k);
                        if t > 0.01 && (-1e-4..=1.0001).contains(&u) { far = far.min(t) }
                    }
                }
                if far < 9.0 {
                    o[r.piece].push(Line { a: from, b: from + way * far, press: if f[1][2] > 1.0 { 155.0 } else { -155.0 } });
                }
            }
        }
        o
    }
    // the piece that lies under a place of another one, on the same side
    pub fn beneath(&self, i: usize, q: Vec2) -> Option<usize> {
        let key = |j: usize| (self.pieces[j].layer, j);
        (0..self.pieces.len()).filter(|j| key(*j) < key(i) && self.pieces[*j].holds(q)).max_by_key(|j| key(*j))
    }
    pub fn cut_all(&self) -> (Vec<Result<Cut, &'static str>>, Vec<[(usize, u32); 2]>, Vec<Drawn>) {
        let gap = self.gap();
        // what is bunched up needs finer cloth: four points to a wave
        let mut gaps: Vec<f32> = self.pieces.iter().map(|p| if (0..p.count()).any(|e| p.elastic(e) < 0.8) || p.ease > 1.18 { gap * FINE } else { gap }).collect();
        for s in self.all().iter().filter(|s| self.share(s) < 0.85) {
            gaps[if self.long(&s.a) > self.long(&s.b) { s.a.piece } else { s.b.piece }] = gap * FINE;
        }
        let creases = self.creases();
        for s in self.all().iter().filter(|s| s.press && s.pleats != 0) {
            gaps[if self.long(&s.a) > self.long(&s.b) { s.a.piece } else { s.b.piece }] = gap * FINE;
        }
        let mut marks: Vec<Vec<Vec<f32>>> = self.pieces.iter().map(|p| vec![vec![]; p.count()]).collect();
        // of every seam: where along each of the two stretches the points lie that are sewn
        let mut pairs: Vec<(Seam, Vec<[f32; 2]>)> = vec![];
        // how far along (0..1) the points of a run are
        let shares = |r: &Run| -> Vec<f32> {
            let mut o = vec![0.0f32];
            for e in self.edges(r) {
                o.push(o[o.len() - 1] + self.pieces[r.piece].edge(e).long());
            }
            let all = o[o.len() - 1].max(1e-6);
            o.iter().map(|x| x / all).collect()
        };
        for s in self.all() {
            let (la, lb) = (self.long(&s.a), self.long(&s.b));
            if la < 0.004 || lb < 0.004 {
                continue;
            }
            let back = self.reversed(&s);
            let gap = gaps[s.a.piece].min(gaps[s.b.piece]);
            let there = |f: f32| if back { 1.0 - f } else { f };
            let (a, mut b) = (shares(&s.a), shares(&s.b).into_iter().map(there).collect::<Vec<_>>());
            b.sort_by(f32::total_cmp);
            // a corner of one side meets the corner of the other if there is one near, else the same share of the way
            let near = 0.5 * gap / la.max(lb);
            let mut at: Vec<[f32; 2]> = vec![[0.0, 0.0], [1.0, 1.0]];
            let mut met = vec![];
            for &x in &a[1..a.len() - 1] {
                let y = b[1..b.len() - 1].iter().copied().filter(|y| (y - x).abs() < near).min_by(|p, q| (p - x).abs().total_cmp(&(q - x).abs()));
                met.extend(y);
                at.push([x, y.unwrap_or(x)]);
            }
            at.extend(b[1..b.len() - 1].iter().filter(|y| !met.contains(y)).map(|y| [*y, *y]));
            at.sort_by(|p, q| p[0].total_cmp(&q[0]));
            // (none so near the last that nothing fits between)
            let mut stops: Vec<[f32; 2]> = vec![at[0]];
            for p in &at[1..] {
                let l = stops[stops.len() - 1];
                let end = p[0] >= 1.0;
                if (p[0] - l[0]) * la > 0.0015 && (p[1] - l[1]) * lb > 0.0015 {
                    stops.push(*p);
                } else if end && stops.len() > 1 {
                    *stops.last_mut().unwrap() = *p;
                }
            }
            let mut all = vec![stops[0]];
            for w in stops.windows(2) {
                let (x, y) = ((w[1][0] - w[0][0]) * la, (w[1][1] - w[0][1]) * lb);
                // (a long edge on a very short one: as many as the short one has room for, or whole fans of thin triangles end in one point)
                let n = (x.max(y) / gap).min(x.min(y) / (CROWD * gap)).round().max(1.0) as usize;
                all.extend((1..=n).map(|i| { let t = i as f32 / n as f32; [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t] }));
            }
            // Pleats: the long side goes forward, back and forward again over the short one. Wherever something begins or ends on either
            // side (a fold, a corner) all layers there get a point, and as many between as the cloth has
            if s.pleats != 0 && la.min(lb) / la.max(lb) < 0.95 {
                let (l, s_) = if la > lb { (0, 1) } else { (1, 0) };
                let f = folds(s.pleats, la.min(lb) / la.max(lb));
                let corners = |k: usize| if k == 0 { &a } else { &b };
                let mut y: Vec<f32> = f.iter().map(|p| p[1].clamp(0.0, 1.0)).chain(corners(s_).iter().copied()).chain(corners(l).iter().map(|x| on(&f, *x)[1].clamp(0.0, 1.0))).collect();
                y.sort_by(f32::total_cmp);
                let mut some = vec![0.0f32];
                for q in y {
                    if (q - some[some.len() - 1]) * la.min(lb) > 0.0015 {
                        some.push(q);
                    }
                }
                *some.last_mut().unwrap() = 1.0;
                let y: Vec<f32> = some.windows(2).flat_map(|w| { let n = ((w[1] - w[0]) * la.min(lb) / gap).round().max(1.0) as usize; let w = [w[0], w[1]]; (0..n).map(move |i| w[0] + (w[1] - w[0]) * i as f32 / n as f32) }).chain([1.0]).collect();
                all.clear();
                for w in f.windows(2) {
                    let (lo, hi) = (w[0][1].min(w[1][1]), w[0][1].max(w[1][1]));
                    if hi - lo < 1e-5 {
                        continue;
                    }
                    let mut row: Vec<[f32; 2]> = y.iter().filter(|q| **q > lo - 5e-4 && **q < hi + 5e-4).map(|q| { let mut p = [0.0; 2]; p[l] = w[0][0] + (w[1][0] - w[0][0]) * ((*q - w[0][1]) / (w[1][1] - w[0][1])).clamp(0.0, 1.0); p[s_] = *q; p }).collect();
                    if w[1][1] < w[0][1] {
                        row.reverse();
                    }
                    all.extend(row);
                }
                all.dedup_by(|p, q| (p[l] - q[l]).abs() * la.max(lb) < 0.0012);
            }
            for p in &mut all {
                p[1] = there(p[1]);
            }
            for (k, r) in [(0, &s.a), (1, &s.b)] {
                let f = shares(r);
                for (j, e) in self.edges(r).into_iter().enumerate() {
                    let (lo, hi) = (f[j], f[j + 1]);
                    let slack = 0.02 * gap / la.max(lb);
                    let mut m: Vec<f32> = all.iter().map(|p| p[k]).filter(|x| *x > lo + slack && *x < hi - slack).map(|x| (x - lo) / (hi - lo)).chain([0.0, 1.0]).collect();
                    m.sort_by(f32::total_cmp);
                    m.dedup_by(|p, q| (*p - *q).abs() < 1e-4);
                    marks[r.piece][e] = m;
                }
            }
            pairs.push((s, all));
        }
        // a crease that ends on an edge that is free has a point there
        for (i, p) in self.pieces.iter().enumerate() {
            for (e, g) in p.edges().enumerate() {
                let long = g.long();
                if !marks[i][e].is_empty() || long < 0.002 {
                    continue;
                }
                let n = ((long / gaps[i]).round() as usize).max(if g.bend.is_some() { 2 } else { 1 });
                let mut stops: Vec<f32> = creases[i].iter().flat_map(|l| [l.a, l.b]).filter_map(|q| {
                    let (t, far) = g.near(q);
                    // (`near` counts along the curve's own measure)
                    let on = if g.bend.is_none() { t } else { let l = g.line(64); let k = (t * 64.0) as usize; l[..=k.min(64)].windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() / long };
                    (far < 0.004 && on * long > 0.003 && (1.0 - on) * long > 0.003).then_some(on)
                }).collect();
                if stops.is_empty() {
                    if p.tacked(e) { marks[i][e] = (0..=n).map(|k| k as f32 / n as f32).collect() }
                    continue;
                }
                stops.extend([0.0, 1.0]);
                stops.sort_by(f32::total_cmp);
                stops.dedup_by(|a, b| (*a - *b) * long < 0.003);
                *stops.last_mut().unwrap() = 1.0;
                marks[i][e] = stops.windows(2).flat_map(|w| { let (a, b) = (w[0], w[1]); let n = ((b - a) * long / gaps[i]).round().max(1.0) as usize; (0..n).map(move |k| a + (b - a) * k as f32 / n as f32) }).chain([1.0]).collect();
            }
        }
        // what is sewn down on another piece, and buttons that go through two: a point in both
        let mut dots: Vec<Vec<Vec2>> = vec![vec![]; self.pieces.len()];
        enum Of { Edge(usize, usize), Dot(usize) }
        let mut down: Vec<(usize, Of, usize, usize)> = vec![]; // piece, point of it, piece under it, which of its dots
        for (i, p) in self.pieces.iter().enumerate() {
            for (e, g) in p.edges().enumerate().filter(|(e, _)| p.tacked(*e) && self.seam_at(i, *e).is_none()) {
                let l = g.along(&marks[i][e]);
                for (k, q) in l.iter().enumerate() {
                    // (the corner of a pocket's opening lies on the same piece as the rest of the edge)
                    if let Some(j) = self.beneath(i, *q) {
                        dots[j].push(*q);
                        down.push((i, Of::Edge(e, k), j, dots[j].len() - 1));
                    }
                }
            }
            for b in p.all_buttons() {
                dots[i].push(b.at);
                let mine = dots[i].len() - 1;
                if let Some(j) = self.beneath(i, b.at) {
                    dots[j].push(b.at);
                    down.push((i, Of::Dot(mine), j, dots[j].len() - 1));
                }
            }
        }
        let cuts: Vec<_> = self.pieces.iter().enumerate().map(|(i, p)| cut(p, gaps[i], &marks[i], &creases[i].iter().map(|l| [l.a, l.b]).collect::<Vec<_>>(), &dots[i])).collect();
        let (mut same, mut drawn) = (vec![], vec![]);
        for (i, of, j, n) in down {
            let (Ok(a), Ok(b)) = (&cuts[i], &cuts[j]) else { continue };
            let mine = match of { Of::Edge(e, k) => a.along[e].get(k).copied(), Of::Dot(k) => a.dots[k] };
            if let (Some(a), Some(b)) = (mine, b.dots[n]) {
                same.push([(i, a), (j, b)]);
            }
        }
        for (s, all) in &pairs {
            let (Ok(ca), Ok(cb)) = (&cuts[s.a.piece], &cuts[s.b.piece]) else { continue };
            // the points along a stretch with their shares, and the one at a share
            let line = |r: &Run, c: &Cut| -> Vec<(f32, u32)> {
                let f = shares(r);
                self.edges(r).into_iter().enumerate().flat_map(|(j, e)| {
                    let m = marks[r.piece][e].clone();
                    let (lo, hi) = (f[j], f[j + 1]);
                    c.along[e].clone().into_iter().zip(m).map(move |(i, t)| (lo + (hi - lo) * t, i)).collect::<Vec<_>>()
                }).collect()
            };
            let (a, b) = (line(&s.a, ca), line(&s.b, cb));
            let at = |l: &[(f32, u32)], f: f32| l.iter().min_by(|p, q| (p.0 - f).abs().total_cmp(&(q.0 - f).abs())).unwrap().1;
            same.extend(all.iter().map(|p| [(s.a.piece, at(&a, p[0])), (s.b.piece, at(&b, p[1]))]));
            let share = self.share(s);
            if share < 0.93 {
                let l = (self.long(&s.a) < self.long(&s.b)) as usize;
                let (from, to) = if l == 0 { (s.a.piece, s.b.piece) } else { (s.b.piece, s.a.piece) };
                let beside = from != to && self.pieces[from].back() == self.pieces[to].back();
                let f = folds(s.pleats, share);
                let mut lie = vec![];
                let line = all.iter().map(|p| {
                    let (i, j) = if l == 0 { (at(&a, p[0]), at(&b, p[1])) } else { (at(&b, p[1]), at(&a, p[0])) };
                    // (`folds` counts along the first side)
                    let x = if l == 1 && self.reversed(s) { 1.0 - p[l] } else { p[l] };
                    if s.pleats != 0 { lie.push(on(&f, x)) }
                    (cuts[from].as_ref().unwrap().flat[i as usize], beside.then(|| cuts[to].as_ref().unwrap().flat[j as usize]), if s.pleats != 0 { on(&f, x)[2] } else { 0.0 })
                }).collect();
                drawn.push(Drawn { piece: from, line, share, pleats: s.pleats != 0, press: s.press && s.pleats != 0, lie });
            }
        }
        (cuts, same, drawn)
    }

    // how far apart the points of the cloth are (what is gathered: FINE of it): finer where there is little of it
    pub fn gap(&self) -> f32 {
        let all: f32 = self.pieces.iter().map(|p| p.area()).sum();
        (all / 7000.0 / 0.866).sqrt().max(0.014)
    }
    // The same cut, whatever it looks like: two patterns that agree in this fall the same way
    pub fn bare(&self) -> Pattern {
        let mut p = self.clone();
        for i in 0..p.pieces.len() {
            let l = self.look(i);
            let q = &mut p.pieces[i];
            q.look = Some(Look { stuff: l.stuff, colour: [0; 3], second: [0; 3], print: 0, size: 0.0, turn: 0.0 });
            q.knots.iter_mut().for_each(|k| k.trim = Trim::None);
            q.buttons.iter_mut().for_each(|b| (b.wide, b.colour) = (0.0, [0; 3]));
            // (a pin is put in while it is worn: it is there already)
            q.held.clear();
        }
        p.stuff = 0;
        p
    }
    // what a piece is made of
    pub fn look(&self, i: usize) -> Look {
        self.pieces[i].look.unwrap_or(Look::plain(self.stuff))
    }
    // Something worn over (or, before it, under) this: all of it one pattern
    pub fn over(&mut self, top: &Pattern) {
        let (n, up) = (self.pieces.len(), self.pieces.iter().map(|p| p.layer + 1).max().unwrap_or(0));
        self.pieces.extend(top.pieces.iter().map(|p| Piece { look: Some(p.look.unwrap_or(Look::plain(top.stuff))), layer: (p.layer + up).min(9), ..p.clone() }));
        self.seams.extend(top.seams.iter().map(|s| { let mut s = *s; s.a.piece += n; s.b.piece += n; s }));
    }
    pub fn text(&self) -> String {
        let mut o = format!("pattern 1\nfabric {}\n", super::FABRICS[self.stuff].name);
        for p in &self.pieces {
            o += "piece";
            if let Some(f) = p.fold {
                o += &format!(" fold {f:.5}");
            }
            if p.layer != 0 {
                o += &format!(" layer {}", p.layer);
            }
            if p.ease != 1.0 {
                o += &format!(" ease {:.3}", p.ease);
            }
            o += "\n";
            let hex = |c: [u8; 3]| format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
            if let Some(l) = p.look {
                o += &format!("  look {} {} {} {} {:.4} {:.1}\n", super::FABRICS[l.stuff].name, hex(l.colour), hex(l.second), PRINTS[l.print], l.size, l.turn);
            }
            for l in &p.lines {
                o += &format!("  line {:.5} {:.5} {:.5} {:.5} {:.1}\n", l.a.x, l.a.y, l.b.x, l.b.y, l.press);
            }
            for b in &p.buttons {
                o += &format!("  button {:.5} {:.5} {:.4} {}\n", b.at.x, b.at.y, b.wide, hex(b.colour));
            }
            for h in &p.held {
                o += &format!("  held {:.5} {:.5} {} {:.4} {:.4} {:.4}\n", h.at.x, h.at.y, h.v, h.off.x, h.off.y, h.off.z);
            }
            for k in &p.knots {
                o += &format!("  {:.5} {:.5}", k.at.x, k.at.y);
                if let Some([a, b]) = k.bend {
                    o += &format!(" curve {:.5} {:.5} {:.5} {:.5}", a.x, a.y, b.x, b.y);
                }
                if k.pull < 0.999 {
                    o += &format!(" elastic {:.3}", k.pull);
                }
                if k.trim != Trim::None {
                    o += &format!(" trim {}", TRIMS.iter().find(|t| t.0 == k.trim).unwrap().1);
                }
                o += if k.tack { " down" } else { "" };
                o += if k.pin { " pin\n" } else { "\n" };
            }
        }
        // a stretch: its piece, then the points it begins and ends at (counted from 0; m: the one in the mirror)
        let end = |r: &Run, e: End| format!(" {}{}", self.pieces[r.piece].knots.iter().position(|k| k.id == e.0).unwrap_or(0), if e.1 { "m" } else { "" });
        for s in &self.seams {
            o += "seam";
            for r in [&s.a, &s.b] {
                o += &format!(" {}{}{}", r.piece, end(r, r.from), end(r, r.to));
            }
            o += if s.turn { " turned" } else { "" };
            o += &if s.pleats != 0 { format!(" pleats {}{}\n", s.pleats, if s.press { " pressed" } else { "" }) } else { "\n".into() };
        }
        o
    }
    // none: it is not a pattern, or not a whole one
    pub fn read(text: &str) -> Option<Pattern> {
        let mut lines = text.lines().filter(|l| !l.trim().is_empty());
        if lines.next()?.trim() != "pattern 1" {
            return None;
        }
        let mut o = Pattern::new();
        let hex = |t: &str| -> Option<[u8; 3]> { let n = u32::from_str_radix(t, 16).ok().filter(|_| t.len() == 6)?; Some([(n >> 16) as u8, (n >> 8) as u8, n as u8]) };
        for l in lines {
            let w: Vec<&str> = l.split_whitespace().collect();
            let num = |i: usize| w.get(i).and_then(|x| x.parse::<f32>().ok()).filter(|x| x.abs() < 100.0);
            match w[0] {
                "fabric" => o.stuff = super::fabric(w.get(1)?).unwrap_or(1),
                "piece" => o.pieces.push(Piece { fold: if w.get(1) == Some(&"fold") { Some(num(2)?) } else { None }, layer: w.iter().position(|w| *w == "layer").and_then(|i| w.get(i + 1)?.parse().ok()).unwrap_or(0).clamp(0, 9), ease: w.iter().position(|w| *w == "ease").and_then(|i| w.get(i + 1)?.parse::<f32>().ok()).filter(|x| x.is_finite()).unwrap_or(1.0).clamp(super::tailor::EASE[0], super::tailor::EASE[1]), ..Piece::default() }),
                "look" => {
                    let stuff = super::fabric(w.get(1)?).unwrap_or(1);
                    o.pieces.last_mut()?.look = Some(Look { stuff, colour: hex(w.get(2)?)?, second: hex(w.get(3)?)?, print: PRINTS.iter().position(|p| p == w.get(4).unwrap_or(&"")).unwrap_or(0), size: num(5)?.clamp(0.004, 0.6), turn: w.get(6).and_then(|x| x.parse::<f32>().ok()).filter(|x| x.is_finite()).unwrap_or(0.0) % 360.0 });
                }
                "line" => { let press = w.get(5).and_then(|x| x.parse::<f32>().ok()).filter(|x| x.is_finite()).unwrap_or(0.0).clamp(-175.0, 175.0); o.pieces.last_mut()?.lines.push(Line { a: Vec2::new(num(1)?, num(2)?), b: Vec2::new(num(3)?, num(4)?), press }) }
                "button" => o.pieces.last_mut()?.buttons.push(Button { at: Vec2::new(num(1)?, num(2)?), wide: num(3)?.clamp(0.004, 0.06), colour: hex(w.get(4)?)? }),
                "held" => o.pieces.last_mut()?.held.push(Held { at: Vec2::new(num(1)?, num(2)?), v: w.get(3)?.parse().ok()?, off: glam::Vec3::new(num(4)?, num(5)?, num(6)?) }),
                "seam" => {
                    let end = |i: usize| -> Option<End> { let t = w.get(i)?; Some((t.trim_end_matches('m').parse::<u32>().ok()? + 1, t.ends_with('m'))) };
                    let run = |i: usize| -> Option<Run> { Some(Run { piece: w.get(i)?.parse().ok()?, from: end(i + 1)?, to: end(i + 2)? }) };
                    o.seams.push(Seam { a: run(1)?, b: run(4)?, turn: w.get(7) == Some(&"turned"), pleats: w.iter().position(|w| *w == "pleats").and_then(|i| w.get(i + 1)?.parse().ok()).unwrap_or(0).clamp(-MOST, MOST), press: w.last() == Some(&"pressed") });
                }
                _ => {
                    let mut k = knot(num(0)?, num(1)?);
                    if w.get(2) == Some(&"curve") {
                        k.bend = Some([Vec2::new(num(3)?, num(4)?), Vec2::new(num(5)?, num(6)?)]);
                    }
                    if let Some(i) = w.iter().position(|w| *w == "elastic") {
                        k.pull = num(i + 1)?.clamp(0.2, 1.0);
                    }
                    if let Some(i) = w.iter().position(|w| *w == "trim") {
                        k.trim = TRIMS.iter().find(|t| Some(&t.1) == w.get(i + 1)).map_or(Trim::None, |t| t.0);
                    }
                    k.tack = w.contains(&"down");
                    k.pin = w.last() == Some(&"pin");
                    o.pieces.last_mut()?.knots.push(k);
                }
            }
        }
        // (a line of the fold needs its two ends, any other outline three points; a circle keeps two)
        if !o.pieces.iter().all(|p| p.knots.len() >= 2 && p.count() >= 2) {
            return None;
        }
        o.pieces.iter_mut().for_each(|p| p.name());
        o.clean();
        Some(o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // half the front of a shirt: neck, shoulder, armhole, side, hem
    fn front() -> Piece {
        let mut p = Piece { knots: vec![knot(0.0, 1.38), knot(0.08, 1.46), knot(0.2, 1.42), knot(0.24, 1.2), knot(0.25, 0.8), knot(0.0, 0.8)], fold: Some(0.0), ..Piece::default() };
        p.knots[0].bend = Some([Vec2::new(0.05, 0.0), Vec2::new(0.0, -0.05)]);
        p.knots[2].bend = Some([Vec2::new(-0.04, -0.08), Vec2::new(-0.05, 0.0)]);
        p.name();
        p
    }
    fn close(a: f32, b: f32, by: f32) {
        assert!((a - b).abs() <= by, "{a} is not {b}");
    }

    #[test]
    fn cloth_fills_the_outline_with_even_triangles() {
        for p in [front(), Piece::square(Vec2::ZERO, Vec2::new(0.5, 0.3)), Piece::round(Vec2::ZERO, Vec2::new(0.4, 0.4))] {
            let c = cut(&p, 0.015, &[], &[], &[]).unwrap();
            let size = |t: &[u32; 3]| { let [a, b, c] = t.map(|i| c.flat[i as usize]); (b - a).perp_dot(c - a) * 0.5 };
            close(c.tris.iter().map(size).sum::<f32>(), p.area(), p.area() * 0.004);
            // the thinnest corner anywhere, and how many triangles meet at a point (the solver has room for 8)
            let mut meet = vec![0; c.flat.len()];
            let mut sharp = 0;
            for t in &c.tris {
                t.iter().for_each(|i| meet[*i as usize] += 1);
                let q = t.map(|i| c.flat[i as usize]);
                sharp += (0..3).any(|k| (q[(k + 1) % 3] - q[k]).angle_to(q[(k + 2) % 3] - q[k]).abs() < 0.35) as usize;
            }
            assert!(sharp * 100 <= c.tris.len(), "{sharp} thin triangles of {}", c.tris.len());
            assert!(meet.iter().all(|m| (1..=8).contains(m)), "{:?}", meet.iter().max());
            assert_eq!(c.along.len(), p.count());
            for (e, l) in c.along.iter().enumerate() {
                assert!(c.flat[l[0] as usize].distance(p.at(e)) < 1e-5 && c.flat[l[l.len() - 1] as usize].distance(p.at((e + 1) % p.count())) < 1e-5);
            }
        }
    }
    // cargo test --release how_long_a_cut_takes -- --ignored --nocapture
    #[test]
    #[ignore]
    fn how_long_a_cut_takes() {
        let t = std::time::Instant::now();
        let c = cut(&front(), 0.014, &[], &[], &[]).unwrap();
        println!("{} points, {} triangles: {:?}", c.flat.len(), c.tris.len(), t.elapsed());
    }
    #[test]
    fn both_sides_stay_the_same() {
        let mut p = front();
        assert_eq!(p.count(), 10);
        p.put(7, Vec2::new(-0.3, 1.1)); // on the left: the right one goes along
        close(p.at(3).x, 0.3, 1e-6);
        p.put(0, Vec2::new(0.2, 1.3));
        assert_eq!(p.at(0), Vec2::new(0.0, 1.3));
        for (e, g) in p.edges().enumerate() {
            let t = p.edge(p.twin(e).unwrap());
            assert!(over(g.at(0.3), 0.0).distance(t.at(0.7)) < 1e-5);
        }
        let area = p.area();
        p.fold_off();
        close(p.area(), area, 1e-6);
        p.fold_on(None).unwrap();
        close(p.area(), area, 1e-4);
        assert_eq!(p.count(), 10);
    }
    #[test]
    fn a_half_is_doubled_over_its_straight_edge() {
        let mut p = Piece::square(Vec2::new(0.1, 0.0), Vec2::new(0.3, 0.5));
        p.fold_on(Some(3)).unwrap();
        assert_eq!(p.fold, Some(0.1));
        close(p.area(), 0.2, 1e-5);
        let mut p = Piece::round(Vec2::ZERO, Vec2::splat(0.4));
        let area = p.area();
        p.fold_on(None).unwrap();
        close(p.area(), area, 1e-4);
    }
    #[test]
    fn a_new_point_leaves_the_curve_as_it_was() {
        let mut p = front();
        let g = p.edge(2);
        let twin = p.twin(2).unwrap();
        let i = p.split(twin, 0.4);
        assert!(p.at(i).distance(over(g.at(0.6), 0.0)) < 1e-5);
        close(p.edge(2).long() + p.edge(3).long(), g.long(), 1e-3);
        assert!(p.drop_knot(i) && p.count() == 10);
    }
    #[test]
    fn an_edge_gets_the_length_asked_for() {
        let mut p = front();
        for (e, long) in [(1, 0.15), (2, 0.31), (8, 0.12), (4, 0.33)] {
            assert!(p.stretch(e, long));
            close(p.edge(e).long(), long, 1e-3);
        }
    }
    #[test]
    fn a_curve_goes_through_the_hand() {
        let mut p = Piece::square(Vec2::ZERO, Vec2::splat(0.4));
        for t in [0.2, 0.5, 0.8] {
            p.pull(0, t, Vec2::new(0.4 * t, -0.07));
            assert!(p.edge(0).at(t).distance(Vec2::new(0.4 * t, -0.07)) < 1e-4);
        }
    }
    #[test]
    fn a_crossed_outline_is_refused_not_a_crash() {
        let p = Piece::new(vec![knot(0.0, 0.0), knot(0.4, 0.3), knot(0.4, 0.0), knot(0.0, 0.4)]);
        assert!(cut(&p, 0.015, &[], &[], &[]).is_err());
        assert!(cut(&Piece::square(Vec2::ZERO, Vec2::new(0.3, 0.0)), 0.015, &[], &[], &[]).is_err());
        let p = Piece::new(vec![knot(0.0, 0.0), knot(0.0, 0.0), knot(0.4, 0.0), knot(0.0, 0.4)]);
        assert!(cut(&p, 0.015, &[], &[], &[]).is_err());
    }
    #[test]
    fn a_saved_pattern_comes_back() {
        let mut a = Pattern { pieces: vec![front(), Piece::round(Vec2::new(1.0, 1.0), Vec2::new(1.25, 1.5))], seams: vec![], stuff: 2 };
        a.pieces[0].knots[1].pin = true;
        a.pieces[0].set_pull(4, 0.7);
        let b = Pattern::read(&a.text()).unwrap();
        assert_eq!(a.text(), b.text());
        assert_eq!((b.pieces[0].elastic(4), b.pieces[0].elastic(5), b.pieces[0].elastic(3)), (0.7, 0.7, 1.0));
        assert_eq!((b.stuff, b.pieces[0].fold, b.pieces[0].knots[1].pin), (2, Some(0.0), true));
        assert!(Pattern::read("pattern 1\npiece\n 1 x\n").is_none() && Pattern::read("").is_none());
    }
    // a shirt's front and back, sides and shoulders sewn on one side: the other follows
    fn shirt() -> Pattern {
        let mut p = Pattern { pieces: vec![front(), front().mirrored(BACK * 0.5)], seams: vec![], stuff: 1 };
        for e in [1, 3] {
            // (the wrong side of the back is clicked: the right one is taken)
            let far = p.pieces[1].twin(e).unwrap();
            let (a, b) = (p.run(0, e), p.run(1, far));
            p.sew(a, b).unwrap();
        }
        p
    }
    #[test]
    fn what_is_sewn_lies_together_on_the_person() {
        let p = shirt();
        assert_eq!((p.seams.len(), p.all().len()), (2, 4));
        let (cuts, same) = p.cut();
        let cuts: Vec<Cut> = cuts.into_iter().map(|c| c.unwrap()).collect();
        assert!(same.len() >= 80, "{}", same.len());
        for [a, b] in &same {
            let (x, y) = (cuts[a.0].flat[a.1 as usize], cuts[b.0].flat[b.1 as usize]);
            let on = |i: usize, q: Vec2| if i == 1 { Vec2::new(BACK - q.x, q.y) } else { q };
            assert!(on(a.0, x).distance(on(b.0, y)) < 1e-3, "{x} {y}");
        }
    }
    #[test]
    fn elastic_goes_along_with_its_edge() {
        let mut p = shirt();
        p.pieces[0].set_pull(5, 0.75); // the left half of the hem: the right one too
        p.pieces[0].split(4, 0.5);
        p.fold(0, None).unwrap();
        assert_eq!((0..p.pieces[0].count()).filter(|e| p.pieces[0].elastic(*e) == 0.75).count(), 4);
        p.fold(0, None).unwrap();
        assert_eq!((0..p.pieces[0].count()).filter(|e| p.pieces[0].elastic(*e) == 0.75).count(), 4);
        let c = cut(&p.pieces[0], 0.015, &[], &[], &[]).unwrap();
        let l = p.pieces[0].snug(&c, 0.03);
        let n = l.iter().flatten().inspect(|(way, k)| assert!(way.x.abs() > 0.999 && *k == 0.75)).count();
        assert!(n > 60 && n < 400, "{n}");
    }
    // a band with something twice as long sewn under it
    fn full(pleats: i32) -> Pattern {
        let mut p = Pattern::new();
        p.pieces.push(Piece::square(Vec2::new(-0.2, 1.0), Vec2::new(0.2, 1.05)));
        p.pieces.push(Piece::square(Vec2::new(-0.4, 0.5), Vec2::new(0.4, 0.98)));
        let find = |p: &Piece, y: f32| (0..4).find(|e| { let e = p.edge(*e); (e.a.y - y).abs() < 1e-4 && (e.b.y - y).abs() < 1e-4 }).unwrap();
        let (a, b) = (p.run(0, find(&p.pieces[0], 1.0)), p.run(1, find(&p.pieces[1], 0.98)));
        let k = p.sew(a, b).unwrap();
        p.seams[k].pleats = pleats;
        p
    }
    #[test]
    fn pleats_lie_three_deep_and_all_the_same() {
        for n in [5, -5, 1, 12] {
            let p = full(n);
            assert_eq!(Pattern::read(&p.text()).unwrap().seams[0].pleats, n);
            let (c, same, drawn) = p.cut_all();
            let (band, skirt) = (c[0].as_ref().unwrap(), c[1].as_ref().unwrap());
            // every point of both edges is sewn
            let edge = |c: &Cut, y: f32| c.flat.iter().filter(|q| (q.y - y).abs() < 1e-4).count();
            let l: std::collections::BTreeSet<u32> = same.iter().map(|s| s[1].1).collect();
            let s: std::collections::BTreeSet<u32> = same.iter().map(|s| s[0].1).collect();
            assert_eq!((l.len(), s.len()), (edge(skirt, 0.98), edge(band, 1.0)), "{n}");
            // along the skirt it goes forward, back, forward: twice as often as there are pleats it turns round, and no thread is stretched
            let mut way: Vec<(f32, f32)> = same.iter().map(|s| (skirt.flat[s[1].1 as usize].x, band.flat[s[0].1 as usize].x)).collect();
            way.sort_by(|a, b| a.0.total_cmp(&b.0));
            way.dedup();
            let steps: Vec<(f32, f32)> = way.windows(2).map(|w| (w[1].0 - w[0].0, w[1].1 - w[0].1)).collect();
            steps.iter().for_each(|s| close(s.0, s.1.abs(), 0.0025));
            assert_eq!(steps.windows(2).filter(|w| (w[0].1 > 0.0) != (w[1].1 > 0.0)).count(), 2 * n.unsigned_abs() as usize, "{n}");
            assert_eq!(drawn.len(), 1);
            assert!(drawn[0].line.iter().any(|l| l.2 > 1.9) && drawn[0].line.iter().all(|l| l.1.is_some()));
        }
        // gathered: the same share everywhere
        let (c, same, _) = full(0).cut_all();
        for [(_, i), (_, j)] in same {
            close(c[0].as_ref().unwrap().flat[i as usize].x * 2.0, c[1].as_ref().unwrap().flat[j as usize].x, 0.001);
        }
    }
    #[test]
    fn seams_live_through_changes() {
        let mut p = shirt();
        let n = p.cut().1.len();
        // more points on one side only: still every point of the seam has its partner
        p.pieces[0].split(3, 0.37);
        p.clean();
        assert_eq!((p.seams.len(), p.edges(&p.seams[1].a).len()), (2, 2));
        assert!(p.cut().1.len() >= n);
        assert!(p.drop_knot(0, 4));
        assert_eq!(p.edges(&p.seams[1].a).len(), 1);
        p.fold(0, None).unwrap();
        assert_eq!((p.pieces[0].fold, p.seams.len(), p.all().len()), (None, 4, 4));
        p.fold(0, None).unwrap();
        assert_eq!((p.seams.len(), p.all().len()), (2, 4));
        assert_eq!(Pattern::read(&p.text()).unwrap().text(), p.text());
        // the end of a seam is taken out: it goes on to the next point
        assert!(p.drop_knot(0, 3));
        assert!(!p.seams.is_empty() && p.cut().0.iter().all(|c| c.is_ok()));
        p.remove(0);
        assert!(p.seams.is_empty());
    }
    #[test]
    fn stretches_of_different_length_and_a_dart_are_sewn() {
        let mut p = Pattern::new();
        p.pieces = vec![Piece::square(Vec2::ZERO, Vec2::new(0.3, 0.2)), Piece::square(Vec2::new(0.0, 0.3), Vec2::new(0.42, 0.5))];
        p.pieces[0].split(2, 0.3);
        let a = p.longer(&p.run(0, 2), 0, 3).unwrap();
        assert_eq!(p.edges(&a), [2, 3]);
        let b = p.run(1, 0);
        p.sew(a, b).unwrap();
        let (c, same) = p.cut();
        assert_eq!(same.len(), (0.42f32 / (p.gap() * FINE)).round() as usize + 1);
        // each point once, and in turn
        let (c0, c1) = (c[0].as_ref().unwrap(), c[1].as_ref().unwrap());
        for w in same.windows(2) {
            assert!(c0.flat[w[0][0].1 as usize].x > c0.flat[w[1][0].1 as usize].x && c1.flat[w[0][1].1 as usize].x > c1.flat[w[1][1].1 as usize].x + 0.005 || c1.flat[w[0][1].1 as usize].x < c1.flat[w[1][1].1 as usize].x);
        }
        // two edges that share a point
        let mut p = Pattern::new();
        p.pieces = vec![Piece::new(vec![knot(0.0, 0.0), knot(0.2, 0.0), knot(0.2, 0.3), knot(0.12, 0.3), knot(0.1, 0.1), knot(0.08, 0.3), knot(0.0, 0.3)])];
        let (a, b) = (p.run(0, 3), p.run(0, 4));
        p.sew(a, b).unwrap();
        let (c, same) = p.cut();
        assert!(c[0].is_ok() && same.iter().any(|s| s[0] == s[1]));
    }
    #[test]
    fn a_mirrored_sleeve_is_sewn_to_the_other_side() {
        let mut p = shirt();
        p.pieces.push(Piece::square(Vec2::new(0.3, 1.0), Vec2::new(0.5, 1.4)));
        let (a, b) = (p.run(2, 2), p.run(0, 2));
        p.sew(a, b).unwrap();
        let (a, b) = (p.run(2, 1), p.run(2, 3));
        p.sew(a, b).unwrap();
        assert_eq!(p.all().len(), 6);
        let m = p.pieces[2].mirrored(0.0);
        p.like(2, m, true);
        assert_eq!(p.all().len(), 8);
    }
}
