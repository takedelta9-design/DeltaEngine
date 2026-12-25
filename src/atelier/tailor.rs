//! What a tailor does without being told, on the flat pieces (pattern.rs):
//! - the other half of the body: a piece and its mirror image over the middle of the person are one thing to whoever draws (`partner`)
//! - what meets is sewn (`close`): a side seam front to back, a sleeve to its armhole, a waistband to what hangs from it
//! - an opening (a hem, a wrist, a neck) goes on from piece to piece over the seams (`opening`), and is finished all round: hemmed, or with
//!   a band of its own sewn on
//! - how loose a piece is (`Piece::ease`): cut wider or narrower round the body than it is drawn
use super::pattern::{knot, Edge, Knot, Look, Pattern, Piece, Run, Seam, Trim, BACK};
use glam::Vec2;

pub const EASE: [f32; 2] = [0.70, 1.6];
const RIB: f32 = 0.74;

// how an opening is finished
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Finish {
    Hem,
    Rib,
    Collar,
}
// a stretch of an opening: the edges of one piece, and whether the opening goes along them the way they are counted
type Way = (usize, usize, bool);

impl Piece {
    // the middle of the person on the side this piece is on
    pub fn centre(&self) -> f32 {
        if self.back() { BACK } else { 0.0 }
    }
    // which way on the piece goes round the body: across, or across the arm for what lies on an arm
    fn round_way(&self) -> Vec2 {
        self.arm().map_or(Vec2::X, |d| Vec2::new(-d.y * d.x.signum(), d.x.abs()))
    }
    // down the arm, for what lies on one
    fn arm(&self) -> Option<Vec2> {
        let (lo, hi) = self.span();
        let c = self.centre();
        let side = (self.middle().x - c).signum();
        let near = if side > 0.0 { lo.x - c } else { c - hi.x };
        if near > 0.10 && (self.middle().x - c).abs() > 0.22 && self.middle().y > 0.70 { Some(Vec2::new(0.65 * side, -0.76)) } else { None }
    }
    // where the places of the piece lie as it is cut
    pub fn eased(&self) -> impl Fn(Vec2) -> Vec2 + '_ {
        let (m, way, by) = (self.middle(), self.round_way(), self.ease - 1.0);
        move |q| q + way * ((q - m).dot(way) * by)
    }
    fn outward(&self, e: usize, t: f32) -> Vec2 {
        let g = self.edge(e);
        let d = (g.at((t + 0.02).min(1.0)) - g.at((t - 0.02).max(0.0))).normalize_or(Vec2::X);
        let out = Vec2::new(d.y, -d.x);
        if self.left() { out } else { -out }
    }
}

// the same edge as the person sees it, from the front
struct Seen {
    piece: usize,
    edge: usize,
    back: bool,
    long: f32,
    line: Vec<Vec2>,
    out: Vec2,
    air: bool, // there is no body beside it, nor is it the end of a leg or a sleeve: cloth ends there only because the other side begins
}
fn mean(l: impl ExactSizeIterator<Item = f32>) -> f32 {
    let n = l.len().max(1) as f32;
    l.sum::<f32>() / n
}
fn off_line(l: &[Vec2], q: Vec2) -> f32 {
    l.windows(2).map(|w| Edge { a: w[0], b: w[1], bend: None }.near(q).1).fold(f32::MAX, f32::min)
}

impl Pattern {
    // ---- both sides
    // the piece that is this one's mirror image over the middle of the person
    pub fn partner(&self, i: usize) -> Option<usize> {
        let p = self.pieces.get(i)?;
        let c = p.centre();
        if p.fold.is_some_and(|f| (f - c).abs() < 0.001) {
            return None;
        }
        let m = p.mirrored(c);
        let near = |a: Vec2, b: Vec2| a.distance_squared(b) < 1e-6;
        (0..self.pieces.len()).filter(|j| *j != i).find(|j| {
            let q = &self.pieces[*j];
            q.knots.len() == m.knots.len() && q.fold.is_some() == m.fold.is_some() && q.fold.zip(m.fold).is_none_or(|(a, b)| (a - b).abs() < 0.001) && q.knots.iter().zip(&m.knots).all(|(a, b)| {
                near(a.at, b.at) && a.id == b.id && (a.pull - b.pull).abs() < 0.002 && (a.trim, a.tack, a.pin) == (b.trim, b.tack, b.pin) && match (a.bend, b.bend) {
                    (None, None) => true,
                    (Some(x), Some(y)) => near(x[0], y[0]) && near(x[1], y[1]),
                    _ => false,
                }
            })
        })
    }
    // the same stretch on the other side of the person: on the partner, or on this piece itself if that is the same on both sides
    pub fn opposite(&self, r: &Run) -> Option<Run> {
        if let Some(j) = self.partner(r.piece) {
            return Some(Run { piece: j, ..*r });
        }
        let p = self.pieces.get(r.piece)?;
        let c = p.centre();
        let there = |e| -> Option<_> {
            let q = p.at(p.find(e)?);
            let q = Vec2::new(2.0 * c - q.x, q.y);
            (0..p.count()).find(|k| p.at(*k).distance(q) < 0.003).map(|k| p.end(k))
        };
        let o = Run { piece: r.piece, from: there(r.to)?, to: there(r.from)? };
        ((self.long(&o) - self.long(r)).abs() < 0.004).then_some(o)
    }
    // The free edge that is about where this one is on the other side: somebody drew that side by hand
    fn about_opposite(&self, i: usize, e: usize) -> Option<(usize, usize)> {
        let see = |i: usize, e: usize, by: f32| -> Vec<Vec2> { let p = &self.pieces[i]; p.edge(e).even(8).into_iter().map(|q| Vec2::new((q.x - p.centre()) * by, q.y)).collect() };
        let l = see(i, e, -1.0);
        let mut best = (0.05, None);
        for j in (0..self.pieces.len()).filter(|j| self.pieces[*j].back() == self.pieces[i].back() && self.pieces[*j].layer == self.pieces[i].layer) {
            for f in (0..self.pieces[j].count()).filter(|f| (j, *f) != (i, e) && self.seam_at(j, *f).is_none()) {
                let m = see(j, f, 1.0);
                let far = |turn: bool| mean((0..9).map(|k| l[k].distance(m[if turn { 8 - k } else { k }])));
                let d = far(false).min(far(true));
                if d < best.0 { best = (d, Some((j, f))) }
            }
        }
        best.1
    }
    fn alike(&self, a: &Run, b: &Run) -> bool {
        a.piece == b.piece && self.edges(a) == self.edges(b)
    }
    // the seam that is this one's on the other side
    pub fn seam_across(&self, k: usize) -> Option<usize> {
        let s = self.seams.get(k)?;
        let (a, b) = (self.opposite(&s.a)?, self.opposite(&s.b)?);
        (0..self.seams.len()).filter(|j| *j != k).find(|j| {
            let t = &self.seams[*j];
            self.alike(&t.a, &a) && self.alike(&t.b, &b) || self.alike(&t.a, &b) && self.alike(&t.b, &a)
        })
    }
    // sewn on both sides of the person at once. Which seam it is
    pub fn sew_both(&mut self, a: Run, b: Run) -> Option<usize> {
        let k = self.sew(a, b)?;
        let s = self.seams[k];
        if self.twin(&s).is_none() {
            if let (Some(x), Some(y)) = (self.opposite(&s.a), self.opposite(&s.b)) {
                // (a seam in the middle is its own mirror image)
                let taken = |r: &Run| [&s.a, &s.b].iter().any(|q| q.piece == r.piece && self.edges(q).iter().any(|e| self.edges(r).contains(e)));
                if !taken(&x) && !taken(&y) {
                    self.seams.push(Seam { a: x, b: y, ..s });
                    self.clean();
                }
            }
        }
        self.seams.iter().position(|t| *t == s)
    }

    // ---- what meets
    fn seen(&self, body: &dyn Fn(Vec2) -> bool) -> Vec<Seen> {
        let mut o = vec![];
        for (i, p) in self.pieces.iter().enumerate() {
            let back = p.back();
            let see = |q: Vec2| if back { Vec2::new(BACK - q.x, q.y) } else { q };
            for e in 0..p.count() {
                let g = p.edge(e);
                if g.long() < 0.008 || p.tacked(e) || self.seam_at(i, e).is_some() {
                    continue;
                }
                let turned = |v: Vec2| if back { Vec2::new(-v.x, v.y) } else { v };
                let beside = (0..7).filter(|k| {
                    let t = 0.14 + 0.12 * *k as f32;
                    let (q, n) = (see(g.at(t)), turned(p.outward(e, t)));
                    [0.015, 0.03, 0.045].iter().any(|d| !body(q + n * *d))
                }).count();
                let m = see(g.at(0.5));
                // (between the legs it is sewn although there is body on both sides)
                let crotch = g.long() < 0.09 && m.x.abs() < 0.03 && (0.55..0.95).contains(&m.y) && p.outward(e, 0.5).y < -0.8;
                o.push(Seen { piece: i, edge: e, back, long: g.long(), line: g.even(8).into_iter().map(see).collect(), out: turned(p.outward(e, 0.5)), air: beside >= 3 && p.outward(e, 0.5).dot(p.arm().unwrap_or(Vec2::NEG_Y)) < 0.8 || crotch });
            }
        }
        o
    }
    fn pairs(&self, body: &dyn Fn(Vec2) -> bool) -> Vec<(Run, Run)> {
        let l = self.seen(body);
        let mut o: Vec<(f32, usize, usize)> = vec![];
        for (x, a) in l.iter().enumerate() {
            for (y, b) in l.iter().enumerate().skip(x + 1).filter(|(_, b)| b.piece != a.piece) {
                let ratio = a.long.min(b.long) / a.long.max(b.long);
                if a.back != b.back {
                    // front to back: both end at the same place, with nothing beside them
                    if !a.air || !b.air || a.out.dot(b.out) < 0.3 || ratio < if a.long.max(b.long) < 0.08 { 0.45 } else { 0.7 } {
                        continue;
                    }
                    let far = |turn: bool| mean((0..9).map(|k| a.line[k].distance(b.line[if turn { 8 - k } else { k }])));
                    let d = far(false).min(far(true));
                    if d < 0.035 { o.push((1.0 + d + 0.02 * (1.0 - ratio), x, y)) }
                } else {
                    // Side by side: the cloth of one goes on where that of the other ends. (This first: the top of a sleeve lies on that of its
                    // other half as well, but it belongs to the armhole)
                    if self.pieces[a.piece].layer != self.pieces[b.piece].layer || a.out.dot(b.out) > -0.3 || ratio < if a.out.y.abs() > 0.8 { 0.35 } else { 0.7 } {
                        continue;
                    }
                    let (s, g) = if a.long < b.long { (a, b) } else { (b, a) };
                    let d = mean(s.line.iter().map(|q| off_line(&g.line, *q)));
                    // (a skirt is often drawn a little below what it hangs from)
                    let most = if a.out.y.abs() > 0.9 && b.out.y.abs() > 0.9 { 0.07 } else { 0.035 };
                    if d < most && s.line[4].distance(g.line[4]) < most + 0.015 { o.push((d + 0.02 * (1.0 - ratio), x, y)) }
                }
            }
        }
        o.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut used = vec![false; l.len()];
        let mut runs = vec![];
        for (_, x, y) in o {
            if !used[x] && !used[y] {
                (used[x], used[y]) = (true, true);
                runs.push((self.run(l[x].piece, l[x].edge), self.run(l[y].piece, l[y].edge)));
            }
        }
        runs
    }
    // Everything that meets is sewn; how many seams that made. body: is that place, seen from the front, on the person?
    pub fn close(&mut self, body: &dyn Fn(Vec2) -> bool) -> usize {
        // one long edge that two or more end at (a waistband over two legs): points where they end, if that is of use
        let mut finer = self.clone();
        for _ in 0..8 {
            let l = finer.seen(body);
            let cut = l.iter().find_map(|g| l.iter().filter(|s| s.piece != g.piece && s.back == g.back && s.long < 0.85 * g.long && s.out.dot(g.out) < -0.6).find_map(|s| {
                if mean(s.line.iter().map(|q| off_line(&g.line, *q))) > 0.03 || s.line[4].distance(g.line[4]) < 0.05 {
                    return None;
                }
                let e = Edge { ..finer.pieces[g.piece].edge(g.edge) };
                [s.line[0], s.line[8]].into_iter().find_map(|q| {
                    let q = if g.back { Vec2::new(BACK - q.x, q.y) } else { q };
                    let t = e.near(q).0;
                    (t * g.long > 0.03 && (1.0 - t) * g.long > 0.03).then_some((g.piece, g.edge, t))
                })
            }));
            let Some((i, e, t)) = cut else { break };
            finer.pieces[i].split(e, t);
        }
        let (plain, fine) = (self.pairs(body), finer.pairs(body));
        let l = if fine.len() > plain.len() { *self = finer; fine } else { plain };
        let before = self.all().len();
        for (a, b) in l {
            // (the other side of a piece that is the same on both may have been sewn along with this one)
            let free = |p: &Pattern, r: &Run| p.edges(r).iter().all(|e| p.seam_at(r.piece, *e).is_none());
            if free(self, &a) && free(self, &b) {
                self.sew(a, b);
            }
        }
        self.all().len().saturating_sub(before)
    }

    // ---- openings
    // The free edge that goes on where this one ends (fwd: at the end that is counted later), over the seams there
    fn next_free(&self, (mut i, e, mut fwd): Way) -> Option<Way> {
        let seams = self.all();
        let n = self.pieces[i].count();
        let mut f = if fwd { (e + 1) % n } else { (e + n - 1) % n };
        for step in 0..12 {
            let on = seams.iter().find_map(|s| [(&s.a, &s.b), (&s.b, &s.a)].into_iter().find(|(r, _)| r.piece == i && self.edges(r).contains(&f)).map(|x| (s, x.0, x.1)));
            let Some((s, r, o)) = on else {
                if step == 0 {
                    // (round a corner it is another edge: the front of a jacket is not its hem)
                    let p = &self.pieces[i];
                    let (a, b) = if fwd { (p.outward(e, 1.0), p.outward(f, 0.0)) } else { (p.outward(e, 0.0), p.outward(f, 1.0)) };
                    if a.dot(b) < 0.6 { return None }
                }
                return Some((i, f, fwd));
            };
            let l = self.edges(r);
            let begins = if fwd && l[0] == f { true } else if !fwd && l[l.len() - 1] == f { false } else { return None };
            let p = &self.pieces[o.piece];
            let n = p.count();
            if begins != self.reversed(s) {
                (f, fwd) = ((p.find(o.from)? + n - 1) % n, false);
            } else {
                (f, fwd) = (p.find(o.to)?, true);
            }
            i = o.piece;
        }
        None
    }
    // all of the opening an edge is part of, in turn, and whether it closes
    pub fn opening(&self, piece: usize, edge: usize) -> (Vec<Way>, bool) {
        let mut l = vec![(piece, edge, true)];
        while let Some(n) = self.next_free(l[l.len() - 1]) {
            if n.0 == piece && n.1 == edge {
                return (l, true);
            }
            if l.len() > 60 || l.iter().any(|w| (w.0, w.1) == (n.0, n.1)) {
                break;
            }
            l.push(n);
        }
        let mut first = (piece, edge, false);
        while let Some(n) = self.next_free(first) {
            if l.len() > 60 || l.iter().any(|w| (w.0, w.1) == (n.0, n.1)) {
                break;
            }
            l.insert(0, (n.0, n.1, !n.2));
            first = n;
        }
        (l, false)
    }
    // the edges of an opening piece by piece: each a run, and whether the opening goes along it
    fn stretches(&self, l: &[Way], closed: bool) -> Vec<(Run, bool)> {
        let mut l = l.to_vec();
        // (it may have been begun in the middle of a piece)
        if closed {
            if let Some(k) = (1..l.len()).find(|k| l[*k].0 != l[*k - 1].0) {
                l.rotate_left(k);
            }
        }
        let mut o: Vec<(Run, bool)> = vec![];
        let mut last: Option<Way> = None;
        for w in l {
            let r = self.run(w.0, w.1);
            let n = self.pieces[w.0].count();
            match (last, o.last_mut()) {
                (Some(p), Some((run, _))) if p.0 == w.0 && p.2 == w.2 && (if w.2 { (p.1 + 1) % n == w.1 } else { (w.1 + 1) % n == p.1 }) => if w.2 { run.to = r.to } else { run.from = r.from },
                _ => o.push((r, w.2)),
            }
            last = Some(w);
        }
        o
    }
    // An opening finished all round, on both sides of the person if `both`. The pieces that made, or what is in the way
    pub fn finish(&mut self, piece: usize, edge: usize, how: Finish, both: bool) -> Result<Vec<usize>, &'static str> {
        if self.seam_at(piece, edge).is_some() {
            return Err("that edge is in a seam: click one where the cloth ends");
        }
        if self.pieces[piece].tacked(edge) {
            return Err("that edge is sewn down");
        }
        let (l, closed) = self.opening(piece, edge);
        if how == Finish::Hem {
            let to = if self.pieces[piece].trim(edge) == Trim::Hem { Trim::None } else { Trim::Hem };
            let over = self.about_opposite(piece, edge).filter(|_| both).map(|(i, e)| self.opening(i, e).0);
            for (i, e, _) in l.into_iter().chain(over.into_iter().flatten()) {
                self.pieces[i].edge_knot(e).trim = to;
            }
            return Ok(vec![]);
        }
        let runs = self.stretches(&l, closed);
        let mut sets = vec![(runs.clone(), closed)];
        // (exactly: the other side's bands are the mirror image of these)
        let mut exact = false;
        if both {
            // (the neck is one opening for both sides)
            let apart = |o: &Vec<(Run, bool)>| o.iter().all(|(r, _)| runs.iter().all(|(q, _)| q.piece != r.piece || self.edges(q).iter().all(|e| !self.edges(r).contains(e))));
            let o: Option<Vec<(Run, bool)>> = runs.iter().map(|(r, f)| self.opposite(r).map(|o| (o, if self.partner(r.piece).is_some() { *f } else { !*f }))).collect();
            if let Some(o) = o {
                exact = true;
                sets.extend(Some((o, closed)).filter(|o| apart(&o.0)));
            } else if let Some((i, e)) = self.about_opposite(piece, edge) {
                let (l, closed) = self.opening(i, e);
                sets.extend(Some((self.stretches(&l, closed), closed)).filter(|o| apart(&o.0)));
            }
        }
        let deep = if how == Finish::Rib { 0.045 } else { 0.035 };
        // Round a limb the band takes the place of the last stretch of cloth; round the neck, where the edge is hollow, it goes on from it
        let hollow = runs.iter().any(|(r, _)| {
            let p = &self.pieces[r.piece];
            let l = self.edges(r);
            let (a, b) = (p.at(l[0]), p.at((l[l.len() - 1] + 1) % p.count()));
            let m = p.edge(l[l.len() / 2]).at(if l.len() % 2 == 1 { 0.5 } else { 0.0 });
            let d = (b - a).normalize_or(Vec2::X);
            let out = if p.left() { Vec2::new(d.y, -d.x) } else { Vec2::new(-d.y, d.x) };
            (m - a).dot(out) < -0.07 * a.distance(b)
        });
        if how == Finish::Rib && !hollow {
            let mut moved: Vec<(usize, usize, Vec2)> = vec![];
            for (r, _) in sets.iter().flat_map(|s| &s.0) {
                let p = &self.pieces[r.piece];
                for (k, out) in self.corners(r) {
                    let own = p.own(k).0;
                    if !moved.iter().any(|m| m.0 == r.piece && p.own(m.1).0 == own) {
                        moved.push((r.piece, k, p.at(k) - out * deep));
                    }
                }
            }
            for (i, k, to) in moved {
                self.pieces[i].put(k, to);
            }
        }
        let mut made: Vec<usize> = vec![];
        let first = self.pieces.len();
        for (n, (set, closed)) in sets.iter().enumerate() {
            let from = self.pieces.len();
            let mut ends = vec![];
            for (k, (r, _)) in set.iter().enumerate() {
                let band = if n == 0 || !exact { self.band(r, how, deep) } else { let p = &self.pieces[first + k]; p.mirrored(p.centre()) };
                let m = (band.knots.len() / 2) as u32;
                self.pieces.push(band);
                let i = self.pieces.len() - 1;
                self.seams.push(Seam { a: *r, b: Run { piece: i, from: (1, false), to: (m, false) }, turn: false, pleats: 0, press: false });
                // where its stretch ends, and where it begins
                ends.push([Run { piece: i, from: (m, false), to: (m + 1, false) }, Run { piece: i, from: (2 * m, false), to: (1, false) }]);
                made.push(i);
            }
            let many = set.len();
            for k in 0..if *closed { many } else { many - 1 } {
                let q = (k + 1) % many;
                let (a, b) = (ends[k][!set[k].1 as usize], ends[q][set[q].1 as usize]);
                self.seams.push(Seam { a, b, turn: false, pleats: 0, press: false });
            }
            debug_assert!(from + many == self.pieces.len());
        }
        self.clean();
        Ok(made)
    }
    // the points of a run and which way is out of the cloth there
    fn corners(&self, r: &Run) -> Vec<(usize, Vec2)> {
        let p = &self.pieces[r.piece];
        let l = self.edges(r);
        (0..=l.len()).map(|k| {
            let before = k.checked_sub(1).map(|k| p.outward(l[k], 1.0));
            let after = l.get(k).map(|e| p.outward(*e, 0.0));
            let at = if k < l.len() { l[k] } else { (l[k - 1] + 1) % p.count() };
            (at, (before.unwrap_or_default() + after.unwrap_or_default()).normalize_or(Vec2::Y))
        }).collect()
    }
    // a band along a run, on the far side of it: its first points are those of the run
    fn band(&self, r: &Run, how: Finish, deep: f32) -> Piece {
        let p = &self.pieces[r.piece];
        let edges: Vec<Edge> = self.edges(r).iter().map(|e| p.edge(*e)).collect();
        let c = self.corners(r);
        let at: Vec<Vec2> = c.iter().map(|(k, _)| p.at(*k)).collect();
        let far: Vec<Vec2> = c.iter().zip(&at).map(|((_, out), q)| *q + *out * deep).collect();
        let n = edges.len();
        let mut l: Vec<Knot> = (0..=n).map(|k| Knot { bend: edges.get(k).and_then(|e| e.bend), ..knot(at[k].x, at[k].y) }).collect();
        for k in (0..=n).rev() {
            let bend = k.checked_sub(1).and_then(|j| edges[j].bend.map(|[a, b]| { let s = far[j].distance(far[k]) / at[j].distance(at[k]).max(1e-4); [b * s, a * s] }));
            l.push(Knot { bend, ..knot(far[k].x, far[k].y) });
        }
        let mut o = Piece::new(l);
        let look = self.look(r.piece);
        // (a rib is knitted; its colour is the garment's until somebody picks another)
        o.look = Some(if how == Finish::Rib { Look { stuff: super::fabric("knit").unwrap_or(look.stuff), print: 0, ..look } } else { look });
        o.layer = p.layer;
        // (cut narrower than what it holds together, which is gathered into it)
        if how == Finish::Rib { o.ease = RIB }
        o
    }
    // This piece's other side as it is now: what is drawn there already becomes its mirror image and stays sewn. None: nothing like it is there
    pub fn match_sides(&mut self, i: usize) -> Option<usize> {
        let p = &self.pieces[i];
        let m = p.mirrored(p.centre());
        let ((a, b), all) = (m.span(), m.area());
        let j = (0..self.pieces.len()).filter(|j| *j != i && self.pieces[*j].layer == p.layer).find(|j| {
            let (c, d) = self.pieces[*j].span();
            let both = (b.min(d) - a.max(c)).max(Vec2::ZERO);
            let whole = b.max(d) - a.min(c);
            both.x * both.y > 0.6 * whole.x * whole.y && (self.pieces[*j].area() / all - 1.0).abs() < 0.35
        })?;
        let old = &self.pieces[j];
        let to = |e| -> Option<_> {
            let at = old.at(old.find(e)?);
            let k = (0..m.count()).min_by(|x, y| m.at(*x).distance(at).total_cmp(&m.at(*y).distance(at)))?;
            (m.at(k).distance(at) < 0.06).then(|| m.end(k))
        };
        // (the outline may be counted the other way round there)
        let turned = old.left() != m.left();
        let mut seams = self.seams.clone();
        seams.retain_mut(|s| {
            let ok = [&mut s.a, &mut s.b].into_iter().filter(|r| r.piece == j).all(|r| match (to(r.from), to(r.to)) {
                (Some(x), Some(y)) if x != y => { (r.from, r.to) = if turned { (y, x) } else { (x, y) }; true }
                _ => false,
            });
            ok
        });
        let look = old.look;
        self.pieces[j] = Piece { look, ..m };
        self.seams = seams;
        self.clean();
        Some(j)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // about a person: the trunk with its head, two legs a little apart, two arms held out
    fn body(q: Vec2) -> bool {
        let x = q.x.abs();
        let along = |a: Vec2, b: Vec2, r: f32| Edge { a, b, bend: None }.near(Vec2::new(x, q.y)).1 < r;
        (0.80..1.42).contains(&q.y) && x < 0.155 || x < 0.06 && (1.40..1.75).contains(&q.y) || along(Vec2::new(0.09, 0.80), Vec2::new(0.13, 0.03), 0.065) || along(Vec2::new(0.17, 1.37), Vec2::new(0.50, 0.92), 0.045)
    }
    fn poly(l: &[(f32, f32)]) -> Piece {
        Piece::new(l.iter().map(|q| knot(q.0, q.1)).collect())
    }
    // a shirt with short sleeves: front and back in one piece each, four sleeve halves
    fn shirt() -> Pattern {
        let mut p = Pattern::new();
        let f = poly(&[(-0.18, 0.80), (0.18, 0.80), (0.18, 1.22), (0.19, 1.40), (0.07, 1.45), (0.0, 1.38), (-0.07, 1.45), (-0.19, 1.40), (-0.18, 1.22)]);
        let s = poly(&[(0.20, 1.40), (0.19, 1.22), (0.30, 1.10), (0.38, 1.17)]);
        let over = |q: &Piece| q.mirrored(BACK * 0.5);
        p.pieces = vec![f.clone(), over(&f), s.clone(), s.mirrored(0.0), over(&s), over(&s.mirrored(0.0))];
        p
    }
    #[test]
    fn what_meets_is_sewn_and_the_openings_stay_open() {
        let mut p = shirt();
        // two sides, two shoulders, four halves of armholes, two seams on each sleeve
        assert_eq!(p.close(&body), 2 + 2 + 4 + 4, "{:?}", p.seams);
        assert_eq!(p.close(&body), 0);
        for (i, e) in [(0, 0), (0, 4), (0, 5)] {
            assert!(p.seam_at(i, e).is_none(), "{i} {e}");
        }
        // the hem goes round front and back, the neck over both shoulders, a wrist round both halves
        let hem = p.opening(0, 0);
        assert!(hem.1 && hem.0.len() == 2, "{hem:?}");
        let neck = p.opening(0, 4);
        assert!(neck.0.iter().all(|w| w.0 < 2), "{neck:?}");
        let wrist = p.opening(2, 2);
        assert!(wrist.1 && wrist.0.len() == 2, "{wrist:?}");
    }
    #[test]
    fn cuffs_are_sewn_on_on_both_sides() {
        let mut p = shirt();
        p.close(&body);
        let n = p.seams.len();
        let made = p.finish(2, 2, Finish::Rib, true).unwrap();
        assert_eq!((made.len(), p.pieces.len(), p.seams.len()), (4, 10, n + 8));
        assert_eq!(p.partner(made[0]), Some(made[2]));
        assert!(p.cut().0.iter().all(|c| c.is_ok()));
        // closed: every one of them is sewn on three sides, and what is left is the wrist again
        let (l, closed) = p.opening(made[0], 2);
        assert!(closed && l.len() == 2, "{l:?}");
        // hems go on and come off again
        assert!(p.finish(0, 0, Finish::Hem, true).unwrap().is_empty());
        assert!(p.pieces[0].trim(0) == Trim::Hem && (0..p.pieces[1].count()).filter(|e| p.pieces[1].trim(*e) == Trim::Hem).count() == 1);
        p.finish(0, 0, Finish::Hem, true).unwrap();
        assert!(p.pieces.iter().all(|q| q.knots.iter().all(|k| k.trim == Trim::None)));
        assert!(p.finish(0, 1, Finish::Hem, true).is_err());
    }
    #[test]
    fn two_legs_get_one_waistband() {
        let mut p = Pattern::new();
        let leg = poly(&[(0.0, 0.98), (0.0, 0.78), (0.07, 0.06), (0.22, 0.06), (0.17, 0.98)]);
        let band = Piece::square(Vec2::new(-0.17, 0.985), Vec2::new(0.17, 1.03));
        p.pieces = vec![leg.clone(), leg.mirrored(0.0), leg.mirrored(BACK * 0.5), leg.mirrored(0.0).mirrored(BACK * 0.5), band.clone(), band.mirrored(BACK * 0.5)];
        // four sides, the middle in front and behind, the four halves of the waist, the band's own two sides
        assert_eq!(p.close(&body), 4 + 2 + 4 + 2, "{:?}", p.seams);
        assert!(p.seam_at(0, 2).is_none() && (0..p.pieces[4].count()).filter(|e| p.seam_at(4, *e).is_none()).count() == 1);
    }
    #[test]
    fn both_sides_are_sewn_at_once() {
        let mut p = shirt();
        assert_eq!((p.partner(2), p.partner(3), p.partner(0)), (Some(3), Some(2), None));
        let (a, b) = (p.run(2, 0), p.run(0, 2));
        let k = p.sew_both(a, b).unwrap();
        assert_eq!(p.seams.len(), 2);
        assert_eq!(p.seam_across(k), Some(1 - k));
        // (the sleeve is seen in the mirror, the shirt is not)
        assert!(p.reversed(&p.seams[0]) != p.reversed(&p.seams[1]));
        // a sleeve that was drawn by hand on the other side becomes the same, and stays sewn
        p.pieces[3].knots[2].at += Vec2::new(0.012, 0.01);
        assert_eq!(p.partner(2), None);
        assert_eq!(p.match_sides(2), Some(3));
        assert_eq!((p.partner(2), p.seams.len()), (Some(3), 2));
    }
    #[test]
    fn a_loose_piece_is_wider_not_longer() {
        let mut p = poly(&[(-0.2, 0.8), (0.2, 0.8), (0.2, 1.3), (-0.2, 1.3)]);
        p.ease = 1.25;
        let q = p.eased()(Vec2::new(0.2, 1.3));
        assert!((q - Vec2::new(0.25, 1.3)).length() < 1e-5);
        // along an arm it stays as long as it is
        let mut s = poly(&[(0.20, 1.40), (0.16, 1.30), (0.45, 0.95), (0.52, 1.03)]);
        s.ease = 1.5;
        let to = s.eased();
        let d = to(Vec2::new(0.485, 0.99)) - to(Vec2::new(0.18, 1.35));
        assert!((d.length() / Vec2::new(0.305, -0.36).length() - 1.0).abs() < 0.03);
    }
}
