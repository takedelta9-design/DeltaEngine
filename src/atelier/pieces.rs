//! The two test pieces of the creator: a square sheet let fall over the person (J) and a skirt cut as a ring sector, held at the waist (K).
//! L changes the stuff. `--cloth sheet|skirt|both --fabric silk|cotton|denim` for stills and videos.
//! And the design from the board (board.rs): all its pieces are one cloth, each beginning flat in the air in front of the place it was drawn over,
//! or behind it.
use super::*;
use crate::creator::Scene;

// a grid of nx by ny points; round: the last column is sewn to the first. flat: where each lies on the pattern
pub fn grid(nx: usize, ny: usize, round: bool, flat: impl Fn(usize, usize) -> Vec2, place: impl Fn(usize, usize) -> Vec3) -> (Vec<Vec3>, Vec<[u32; 3]>, Vec<[Vec2; 3]>) {
    let pos = (0..ny).flat_map(|j| (0..nx).map(move |i| (i, j))).map(|(i, j)| place(i, j)).collect();
    let (mut tris, mut uv) = (vec![], vec![]);
    let cols = if round { nx } else { nx - 1 };
    for j in 0..ny - 1 {
        for i in 0..cols {
            let q = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            // (the diagonals the other way every other time, so it folds no easier one way than the other)
            let halves = if (i + j) % 2 == 0 { [[0, 1, 2], [0, 2, 3]] } else { [[0, 1, 3], [1, 2, 3]] };
            for h in halves {
                tris.push(h.map(|k| (q[k].1 * nx + q[k].0 % nx) as u32));
                uv.push(h.map(|k| flat(q[k].0, q[k].1)));
            }
        }
    }
    (pos, tris, uv)
}

const SKIN: f32 = 0.006; // how far cloth lies off the skin (cloth.wgsl)

// what happens to the pieces of a design
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Hold {
    Flat, // in the air, as drawn
    #[default]
    Hang, // from its pinned points
    Loose, // it falls
}
// a point that stays where it is seen from a bone
pub struct Hook {
    bone: usize,
    off: Vec3,
}
// a point that stays on the skin
#[derive(Clone, Copy)]
struct Grip {
    tri: u32,
    share: Vec3,
    off: f32,
}
struct Piece {
    sim: gpu::Sim,
    grips: Vec<Grip>, // as the pins of the cloth
    hooks: Vec<Hook>, // or these, of a design
    held: Vec<Vec3>,  // where they are
    stuff: usize,
    made: Fabric, // what it is made of, all of it together
    age: f32, // seconds it has been on
    sewn: bool,
    home: Vec<Home>, // once it is on: what carries every point
    were: Vec<Vec3>, // where that was a picture ago
    joins: Vec<Vec<u32>>, // the points next to each
    cut: Option<Tailor>, // of a design
    mesh: dress::Mesh,
    under: Vec<bool>, // these points lie deep under something else
    pins: Vec<(usize, usize, Vec3)>, // pinned to the body by hand: the point, the point of the skin, how far off it
    covers: [Option<usize>; 2], // the hips, the chest: a point of it there
    from: Vec<Vec3>, // where those were before they went there
    cloth: Cloth,
}
// Once it is on, clothing goes where the body goes, like the skin does; only what hangs loose is left to swing, as far as it is loose
#[derive(Clone)]
pub struct Home {
    pub v: usize,   // the nearest point of the body
    pub off: Vec3,  // from there, on the body as modelled
    pub on: [(u8, f32); 4], // the bones that carry it
    pub far: f32,   // how far from there it may get
    pub firm: f32,  // how much of the body's movement it takes at once
    pub near: f32,  // 1: it lies on the skin and goes along with what the flesh does as well
}
// how the pieces of a design became one cloth
pub struct Tailor {
    cuts: Vec<Result<pattern::Cut, &'static str>>,
    first: Vec<u32>,
    names: Vec<u32>, // of all their points: which point of the cloth
    whose: Vec<u16>, // of every triangle: which piece
}
impl Tailor {
    fn name(&self, i: usize, k: u32) -> u32 {
        self.names[(self.first[i] + k) as usize]
    }
    // the pins of a pattern on this cloth
    fn pins(&self, p: &pattern::Pattern) -> Vec<(usize, usize, Vec3)> {
        p.pieces.iter().enumerate().flat_map(|(i, q)| q.held.iter().map(move |h| (i, h))).filter_map(|(i, h)| {
            let c = self.cuts[i].as_ref().ok()?;
            let k = (0..c.flat.len()).min_by(|a, b| c.flat[*a].distance_squared(h.at).total_cmp(&c.flat[*b].distance_squared(h.at)))?;
            Some((self.name(i, k as u32) as usize, h.v as usize, h.off))
        }).collect()
    }
}
// a place on the cloth that somebody points at
#[derive(Clone, Copy)]
pub struct Hit {
    pub at: Vec3,
    pub far: f32,
    point: usize, // the nearest point of it
    piece: usize,
    flat: Vec2,
}
// somebody pulls at what is worn
struct Pull {
    hit: Hit,
    was: Vec<Vec3>, // where every point was when they took it
    by: Vec3,
    with: Vec<f32>, // how much of each goes with the hand
    free: Vec<bool>, // these the body does not carry meanwhile: they follow, and come to rest anew
    done: Option<f32>, // let go, so long ago
}
const ELASTIC: f32 = 0.028; // how wide it is
const CLOSING: f32 = 1.9; // how long the seams take to come together

#[derive(Default)]
pub struct Rack {
    pub sheet: bool, // wanted: it is made at the next step
    pub skirt: bool,
    pub stuff: usize,
    design: Option<(pattern::Pattern, Hold)>,
    pull: Option<Pull>,
    pub worn: Option<std::sync::Arc<super::worn::Worn>>, // finished clothes: they are on from the start (worn.rs)
    pub fitted: std::cell::OnceCell<Vec<Vec3>>, // and where they are on somebody of the town, as modelled
    pub base: super::worn::Base, // the underwear
    pub at_board: bool, // somebody is drawing: they hold their arms out
    dressing: bool,     // or something is just being put on
    on: [Option<Box<Piece>>; 3],
    tris: Vec<[u32; 3]>, // of the body
    was: Vec<Vec3>,
    hips: Vec3,
    pub card: Option<(wgpu::Device, wgpu::Queue)>, // the creator's: the cloth is worked out there
}

impl Rack {
    pub fn new() -> Rack {
        Rack { stuff: 1, ..Default::default() }
    }
    pub fn any(&self) -> bool {
        self.sheet || self.skirt || self.design.is_some() || self.worn.is_some()
    }
    // other pieces, or held another way: they begin afresh
    pub fn wear(&mut self, p: &pattern::Pattern, hold: Hold) {
        // (only its colours, prints, stitches: it stays on)
        let same = self.design.as_ref().is_some_and(|d| d.1 == hold && d.0.bare() == p.bare() && d.0.pieces.iter().zip(&p.pieces).all(|(a, b)| a.held.len() <= b.held.len()));
        self.design = (!p.pieces.is_empty()).then(|| (p.clone(), hold));
        if let (true, Some(on), Some((dv, q))) = (same, &mut self.on[2], &self.card) {
            let t = on.cut.as_ref().unwrap();
            on.mesh = dress::Mesh::new(p, &t.cuts, &|i, k| t.name(i, k), hold != Hold::Flat);
            on.sim.redress(dv, q, &on.mesh);
            if on.under.contains(&true) {
                on.sim.hide(dv, &on.mesh, &on.under);
            }
            return;
        }
        (self.on[2], self.pull) = (None, None);
    }
    // what is worn as a finished garment, once it has come to rest
    pub fn finished(&self, s: &Scene) -> Option<Vec<u8>> {
        let p = self.on[2].as_ref().filter(|p| !p.home.is_empty() && self.pull.is_none())?;
        let (d, _) = self.design.as_ref().filter(|d| d.1 == Hold::Hang)?;
        let skin = &s.rest.p[..s.d.nb];
        Some(super::worn::write(d, &p.home, &p.under, skin, &normals(skin, &sides(s))))
    }
    // where a look along a line meets what is worn (waits for the card)
    pub fn hit(&self, eye: Vec3, dir: Vec3) -> Option<Hit> {
        let p = self.on[2].as_ref().filter(|p| !p.home.is_empty())?;
        let (dv, q) = self.card.as_ref()?;
        let t = p.cut.as_ref()?;
        let at = p.sim.read(dv, q).0;
        let mut best: Option<Hit> = None;
        for (k, v) in p.cloth.tris.iter().enumerate() {
            let [a, b, c] = v.map(|i| at[i as usize]);
            let (e1, e2) = (b - a, c - a);
            let n = dir.cross(e2);
            let det = e1.dot(n);
            if det.abs() < 1e-12 {
                continue;
            }
            let s = eye - a;
            let u = s.dot(n) / det;
            let m = s.cross(e1);
            let (w, far) = (dir.dot(m) / det, e2.dot(m) / det);
            if u < 0.0 || w < 0.0 || u + w > 1.0 || far < 0.0 || best.is_some_and(|h| h.far < far) {
                continue;
            }
            let on = [1.0 - u - w, u, w];
            let most = (0..3).max_by(|a, b| on[*a].total_cmp(&on[*b])).unwrap();
            let uv = p.cloth.uv[k];
            best = Some(Hit { at: eye + dir * far, far, point: v[most] as usize, piece: t.whose[k] as usize, flat: uv[0] * on[0] + uv[1] * on[1] + uv[2] * on[2] });
        }
        best
    }
    pub fn take(&mut self, h: Hit) {
        let (Some(p), Some((dv, q))) = (&self.on[2], &self.card) else { return };
        let was = p.sim.read(dv, q).0;
        // how far along the cloth every point is: only what hangs together goes along
        let mut far = vec![f32::MAX; was.len()];
        far[h.point] = 0.0;
        let mut next = std::collections::BinaryHeap::from([(std::cmp::Reverse(0u32), h.point)]);
        while let Some((_, i)) = next.pop() {
            for j in &p.joins[i] {
                let d = far[i] + was[i].distance(was[*j as usize]);
                if d < far[*j as usize] && d < 0.40 {
                    far[*j as usize] = d;
                    next.push((std::cmp::Reverse((d * 1e6) as u32), *j as usize));
                }
            }
        }
        let with = far.iter().map(|d| (1.0 - d / 0.035).clamp(0.0, 1.0)).collect();
        // (a waistband that is pulled at stays where it is further round)
        let free = far.iter().enumerate().map(|(i, d)| *d < if p.cloth.grip[i] { 0.12 } else { 0.40 }).collect();
        self.pull = Some(Pull { hit: h, was, by: Vec3::ZERO, with, free, done: None });
    }
    pub fn pull(&mut self, by: Vec3) {
        if let Some(p) = self.pull.as_mut().filter(|p| p.done.is_none()) {
            p.by = by.clamp_length_max(0.6);
        }
    }
    pub fn pulling(&self) -> bool {
        self.pull.as_ref().is_some_and(|p| p.done.is_none())
    }
    // how the underwear is painted on the skin (human.wgsl)
    pub fn underwear(&self) -> [[f32; 4]; 2] {
        let mesh = match (&self.on[2], &self.worn) { (Some(p), Some(w)) if p.mesh.spots.is_empty() => &w.mesh, (Some(p), _) => &p.mesh, _ => return self.base.told([None; 2]) };
        self.base.told(self.on[2].as_ref().unwrap().covers.map(|k| k.and_then(|k| mesh.spots.iter().find(|s| s.v[0] as usize == k)).map(|s| s.colour)))
    }
    // for stills and videos
    pub fn ask(&mut self, what: &str, stuff: Option<&str>) {
        self.sheet = matches!(what, "sheet" | "both");
        self.skirt = matches!(what, "skirt" | "both");
        if let Some(i) = stuff.and_then(fabric) {
            self.stuff = i;
        }
    }
    pub fn said(&self) -> String {
        let on = [(self.sheet, "sheet"), (self.skirt, "skirt")].iter().filter(|p| p.0).map(|p| p.1).collect::<Vec<_>>().join(" + ");
        format!("cloth: {} in {}   J sheet  K skirt  L stuff", if on.is_empty() { "nothing" } else { &on }, FABRICS[self.stuff].name)
    }
    // the pieces as the card drew them: points, triangles, places a picture ago, what does not change, how many indices
    pub fn drawn(&self) -> [Option<(&wgpu::Buffer, &wgpu::Buffer, &wgpu::Buffer, &wgpu::Buffer, u32)>; 3] {
        self.on.each_ref().map(|p| p.as_ref().map(|p| (&p.sim.verts, &p.sim.index, &p.sim.old, &p.sim.paint, p.sim.indices)))
    }
}

// a finished garment on somebody, just as it hung when it was made
fn ready(s: &Scene, w: &super::worn::Worn, dv: &wgpu::Device, q: &wgpu::Queue) -> Piece {
    let mut cloth = w.cloth.clone();
    // (it is as big as they are)
    let rest = w.at_rest(s);
    cloth.fit(&rest);
    // (what is held is held by the bone that carries it most)
    let hooks = cloth.pins.iter().map(|p| {
        let bone = w.home[p.0 as usize].on.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0 as usize;
        Hook { bone, off: rest[p.0 as usize] - s.rest.j[bone] }
    }).collect();
    let home: Vec<Home> = w.home.iter().zip(&rest).map(|(h, p)| Home { off: *p - s.rest.p[h.v], ..h.clone() }).collect();
    cloth.pos = carried(s, &home);
    let f = &FABRICS[w.stuff];
    let mut sim = gpu::Sim::new(dv, q, &cloth, f, &w.mesh, s.body.len());
    if w.under.contains(&true) {
        sim.hide(dv, &w.mesh, &w.under);
    }
    let mut joins = vec![vec![]; cloth.pos.len()];
    for t in &cloth.tris {
        (0..3).for_each(|k| joins[t[k] as usize].extend([t[(k + 1) % 3], t[(k + 2) % 3]]));
    }
    let covers = covers(s, &home);
    Piece { covers, sim, grips: vec![], hooks, held: cloth.pins.iter().map(|p| p.1).collect(), stuff: w.stuff, made: cloth.mean(f), age: 100.0, sewn: true, home, were: cloth.pos.clone(), joins, cut: None, mesh: dress::Mesh::default(), under: w.under.clone(), pins: vec![], from: vec![], cloth }
}
fn covers(s: &Scene, home: &[Home]) -> [Option<usize>; 2] {
    super::worn::covers(home.iter().map(|h| s.d.pos[h.v]))
}
// the triangles of the body
pub fn sides(s: &Scene) -> Vec<[u32; 3]> {
    s.d.face.iter().flat_map(|f| [[f[0], f[1], f[2]], [f[0], f[2], f[3]]]).filter(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]).collect()
}

pub fn step(s: &mut Scene, dt: f32) {
    let mut r = std::mem::take(&mut s.atelier);
    if !r.any() || r.card.is_none() {
        r.on = Default::default();
        r.was.clear();
        r.dressing = false;
    } else if dt > 0.0 {
        r.dressing = false;
        let (dv, q) = r.card.clone().unwrap();
        if r.tris.is_empty() {
            r.tris = sides(s);
        }
        // put somewhere else at once, or another body: everything is put on afresh
        let hips = s.pose.t[s.d.bone("root")];
        if r.was.len() != s.body.len() || (hips - r.hips).length() > 0.4 {
            let same = r.was.len() == s.body.len();
            r.was = s.body.clone();
            let kept = r.on[2].take().filter(|p| same && !p.home.is_empty());
            r.on = Default::default();
            // (what the body carries just goes along)
            if let Some(mut p) = kept {
                p.were = carried(s, &p.home);
                p.sim.jump(&dv, &q, &p.were);
                r.on[2] = Some(p);
            }
        }
        r.hips = hips;
        let out = normals(&s.body, &r.tris);
        // (s.floor is not a height: it says whether the floor with the lines is drawn)
        let floor = s.stage.ground(s.place, s.act.ground(), 0.3);
        let around = Around {
            floor,
            block: s.touches().block.map(|b| Block { at: b.at + Vec3::Y * (floor - s.floor), way: b.way, span: b.span, half: b.half }),
        };
        for k in 0..3 {
            let wanted = [r.sheet, r.skirt, r.design.is_some() || r.worn.is_some()][k];
            let stuff = if k == 2 { r.design.as_ref().map_or_else(|| r.worn.as_ref().map_or(0, |w| w.stuff), |d| d.0.stuff) } else { r.stuff };
            if !wanted || r.on[k].as_ref().is_some_and(|p| p.stuff != stuff) {
                r.on[k] = None;
            }
            if !wanted {
                continue;
            }
            if let (2, None, None, Some(w)) = (k, &r.on[k], &r.design, &r.worn) {
                r.on[k] = Some(Box::new(ready(s, w, &dv, &q)));
            }
            if r.on[k].is_none() {
                // (clothes are put on somebody who holds still for it, with their arms out)
                if k == 2 && s.fit < 1.0 {
                    r.dressing = true;
                    continue;
                }
                let f = &FABRICS[stuff];
                let (cloth, grips, hooks, mesh, cut) = match k {
                    0 => { let c = sheet(s); let m = dress::Mesh::plain(&c, f); (c, vec![], vec![], m, None) }
                    1 => { let (c, g) = skirt(s, &r.tris, &out); let m = dress::Mesh::plain(&c, f); (c, g, vec![], m, None) }
                    _ => {
                        let (p, hold) = r.design.as_ref().unwrap();
                        let Some((c, h, m, t)) = lay(s, p, *hold) else { continue };
                        (c, vec![], h, m, Some(t))
                    }
                };
                let pins = match (&cut, &r.design) { (Some(t), Some((p, Hold::Hang))) => t.pins(p), _ => vec![] };
                let made = cloth.mean(f);
                let sewn = k == 2 && r.design.as_ref().is_some_and(|d| !d.0.seams.is_empty() && d.1 != Hold::Flat);
                let sim = gpu::Sim::new(&dv, &q, &cloth, f, &mesh, s.body.len());
                let mut joins = vec![vec![]; cloth.pos.len()];
                for t in &cloth.tris {
                    (0..3).for_each(|k| joins[t[k] as usize].extend([t[(k + 1) % 3], t[(k + 2) % 3]]));
                }
                let held = cloth.pins.iter().map(|p| p.1).collect();
                r.on[k] = Some(Box::new(Piece { covers: [None; 2], sim, grips, hooks, held, stuff, made, age: 0.0, sewn, home: vec![], were: vec![], joins, cloth, cut, mesh, under: vec![], pins, from: vec![] }));
            }
            let p = r.on[k].as_mut().unwrap();
            for (held, g) in p.held.iter_mut().zip(&p.grips) {
                let v = r.tris[g.tri as usize].map(|v| v as usize);
                let at = s.body[v[0]] * g.share.x + s.body[v[1]] * g.share.y + s.body[v[2]] * g.share.z;
                let n = out[v[0]] * g.share.x + out[v[1]] * g.share.y + out[v[2]] * g.share.z;
                *held = at + n.normalize_or(Vec3::Y) * g.off;
            }
            for (held, h) in p.held.iter_mut().zip(&p.hooks) {
                *held = s.pose.t[h.bone] + s.pose.r[h.bone] * h.off;
            }
            let body = Body { was: &r.was, now: &s.body, tris: &r.tris };
            p.sim.ease = 0.0;
            p.sim.putting = p.sewn && p.home.is_empty() && r.design.as_ref().is_some_and(|d| d.1 == Hold::Hang);
            if p.sewn && p.age < CLOSING {
                // slow as long as the seams are open, then faster and faster until it is simply on
                p.sim.ease = 0.7 + 3.0 * (p.age / CLOSING - 0.75).max(0.0);
                r.dressing = true;
            }
            p.age += dt.min(1.0 / 45.0);
            let hang = k == 2 && r.design.as_ref().is_some_and(|d| d.1 == Hold::Hang);
            if hang && p.home.is_empty() {
                r.dressing = true;
                // what is pinned to the body goes to its place once the seams are closed
                let pinned = if p.pins.is_empty() { 0.0 } else { 0.9 };
                if pinned > 0.0 && p.age > CLOSING {
                    if p.from.is_empty() {
                        let at = p.sim.read(&dv, &q).0;
                        p.from = p.pins.iter().map(|x| at[x.0]).collect();
                    }
                    let (here, turn) = stand(s);
                    let mut all: Vec<[[f32; 4]; 2]> = p.cloth.out.iter().map(|o| [[0.0; 4], o.extend(0.0).into()]).collect();
                    let part = |age: f32| { let t = ((age - CLOSING) / 0.6).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
                    for (x, from) in p.pins.iter().zip(&p.from) {
                        let to = here + turn * (s.rest.p[x.1] + x.2);
                        all[x.0] = [from.lerp(to, part(p.age - dt.min(1.0 / 45.0))).extend(0.002).into(), from.lerp(to, part(p.age)).extend(1.0).into()];
                    }
                    p.sim.carry(&q, &all);
                }
                if p.age > CLOSING + 0.5 + pinned {
                    let mut at = p.sim.read(&dv, &q).0;
                    if p.sewn {
                        let mut moved = p.cloth.iron(&mut at, &p.cloth.keep);
                        p.cloth.even(&mut at);
                        moved.extend((0..at.len()).filter(|i| p.cloth.grip[*i]));
                        let (l, under) = tuck(s, &p.cloth, &p.joins, &mut at);
                        moved.extend(l);
                        if under.contains(&true) {
                            p.sim.hide(&dv, &p.mesh, &under);
                        }
                        p.under = under;
                        p.cloth.fit(&at);
                        p.sim.refit(&q, &p.cloth);
                        p.sim.put(&q, &moved.iter().map(|i| (*i, at[*i])).collect::<Vec<_>>());
                    }
                    p.home = homes(s, &at, &p.joins, &p.cloth.grip, &p.pins);
                    p.covers = covers(s, &p.home);
                    p.were = carried(s, &p.home);
                }
            }
            if !p.home.is_empty() {
                // let go again: it has come to rest, and from now on that is how it is worn
                if k == 2 && r.pull.as_mut().is_some_and(|p| p.done.as_mut().is_some_and(|t| { *t += dt; *t > 0.7 })) {
                    r.pull = None;
                    let mut at = p.sim.read(&dv, &q).0;
                    p.cloth.iron(&mut at, &p.cloth.keep);
                    p.cloth.even(&mut at);
                    tuck(s, &p.cloth, &p.joins, &mut at);
                    p.home = homes(s, &at, &p.joins, &p.cloth.grip, &p.pins);
                    p.covers = covers(s, &p.home);
                    p.were = carried(s, &p.home);
                }
                let mut now = carried(s, &p.home);
                let mut all: Vec<[[f32; 4]; 2]> = p.home.iter().zip(p.were.iter().zip(&now)).map(|(h, (a, b))| [a.extend(h.far).into(), b.extend(h.firm).into()]).collect();
                if let Some(pull) = r.pull.as_ref().filter(|_| k == 2) {
                    let pinned: std::collections::HashSet<usize> = p.pins.iter().map(|x| x.0).collect();
                    for i in (0..all.len()).filter(|i| pull.free[*i] && !pinned.contains(i)) {
                        let w = pull.with[i];
                        if w > 0.0 && pull.done.is_none() {
                            // (what the hand holds is there; what is beside it gives)
                            now[i] = pull.was[i] + pull.by;
                            all[i] = [p.were[i].extend(0.001 + 0.05 * (1.0 - w)).into(), now[i].extend(w).into()];
                        } else {
                            all[i][0][3] = 0.0;
                        }
                    }
                }
                p.sim.loose = false;
                p.sim.carry(&q, &all);
                p.were = now;
            }
            p.sim.step(&dv, &q, dt, &p.made, &body, &around, &p.held);
        }
        r.was.clone_from(&s.body);
    }
    s.atelier = r;
}

// They hold still with their arms out, as the body is modelled, while somebody draws and while something is put on them
pub fn stand_still(s: &mut Scene, dt: f32) {
    let on = s.atelier.at_board || s.atelier.dressing;
    s.fit = if on { (s.fit + dt / 0.4).min(1.0) } else { (s.fit - dt / 0.9).max(0.0) };
    if s.fit <= 0.0 {
        return;
    }
    let k = s.fit * s.fit * (3.0 - 2.0 * s.fit);
    let (at, turn) = stand(s);
    for i in 0..s.pose.r.len().min(s.rest.j.len()) {
        s.pose.r[i] = if s.fit >= 1.0 { turn } else { s.pose.r[i].slerp(turn, k) };
        s.pose.t[i] = s.pose.t[i].lerp(at + turn * s.rest.j[i], k);
    }
}
// The person as the board shows them: in the middle, facing x = 0, their soles at the height 0, arms out
pub fn standing(s: &Scene) -> Vec<Vec3> {
    s.rest.p[..s.d.nb].iter().map(|p| *p - Vec3::Y * s.rest.floor).collect()
}
// What clothes are fitted to, on the person as the board shows them: lines round the trunk with how long they are, the fullest places of the
// chest, where the legs begin and the line round each of them
pub fn marks(s: &Scene) -> Vec<(String, Vec<Vec3>)> {
    let (at, tris) = (standing(s), sides(s));
    let base = &s.d.pos;
    let woman = s.c.base.m[0] < 0.5;
    // the skin nearest to a place of the measuring body, in front
    let near = |q: Vec3| at[(0..at.len()).filter(|i| base[*i].z > 0.0).min_by(|a, b| base[*a].truncate().distance_squared(q.truncate()).total_cmp(&base[*b].truncate().distance_squared(q.truncate()))).unwrap_or(0)];
    // The trunk cut through level at a height: how long a tape round it is, and how far it goes to either side. (The arms do not count, and
    // the tape goes straight over what is hollow)
    let cut = |y: f32| -> (f32, f32, f32) {
        let mut l: Vec<Vec2> = vec![];
        for t in tris.iter().filter(|t| t.iter().all(|i| { let b = base[*i as usize]; b.x.abs() < if b.y > 0.25 { 0.165 } else { 0.215 } })) {
            let p = t.map(|i| at[i as usize]);
            l.extend((0..3).filter_map(|k| { let (a, b) = (p[k], p[(k + 1) % 3]); ((a.y < y) != (b.y < y)).then(|| { let q = a.lerp(b, (y - a.y) / (b.y - a.y)); Vec2::new(q.x, q.z) }) }));
        }
        l.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
        let half = |l: &mut dyn Iterator<Item = Vec2>| -> f32 {
            let mut o: Vec<Vec2> = vec![];
            for q in l {
                while o.len() > 1 && (o[o.len() - 1] - o[o.len() - 2]).perp_dot(q - o[o.len() - 2]) <= 0.0 { o.pop(); }
                o.push(q);
            }
            o.windows(2).map(|w| w[0].distance(w[1])).sum()
        };
        let long = half(&mut l.iter().copied()) + half(&mut l.iter().rev().copied());
        (long, l.first().map_or(f32::MAX, |q| q.x), l.last().map_or(f32::MIN, |q| q.x))
    };
    let heights = |a: f32, b: f32| (0..=16).map(move |k| near(Vec3::new(0.0, a + (b - a) * k as f32 / 16.0, 0.0)).y).collect::<Vec<f32>>();
    let mut o = vec![];
    let mut round = |name: &str, y: f32| {
        let (long, lo, hi) = cut(y);
        if lo < hi { o.push((format!("{name} {:.0} cm", long * 100.0), vec![Vec3::new(lo, y, 0.0), Vec3::new(hi, y, 0.0)])) }
    };
    let full = |side: f32| at.iter().zip(base).filter(|(_, b)| b.x * side > 0.03 && b.x * side < 0.14 && (0.29..0.43).contains(&b.y)).map(|x| *x.0).max_by(|a, b| a.z.total_cmp(&b.z)).unwrap_or(Vec3::ZERO);
    let chest = [full(-1.0), full(1.0)];
    round(if woman { "bust" } else { "chest" }, (chest[0].y + chest[1].y) * 0.5);
    if woman { round("under the bust", near(Vec3::new(0.08, 0.295, 0.0)).y) }
    let least = |l: Vec<f32>, by: f32| l.into_iter().min_by(|a, b| (cut(*a).0 * by).total_cmp(&(cut(*b).0 * by))).unwrap_or(0.0);
    round("waist", least(heights(0.12, 0.28), 1.0));
    round("hips", least(heights(0.0, 0.10), -1.0));
    if woman { chest.iter().for_each(|q| o.push((String::new(), vec![*q]))) }
    for side in [-1.0f32, 1.0] {
        o.push((String::new(), (0..=10).map(|k| { let t = k as f32 / 10.0; near(Vec3::new(side * (0.035 + 0.125 * t), -0.065 + 0.125 * t.powf(0.8), 0.0)) }).collect()));
    }
    o.push(("crotch".into(), vec![near(Vec3::new(0.0, -0.07, 0.0))]));
    o
}
// where the modelled body goes in the room: its middle, and which way it faces
fn stand(s: &Scene) -> (Vec3, glam::Quat) {
    let root = s.d.bone("root");
    let face = s.pose.r[root] * Vec3::Z;
    let turn = glam::Quat::from_rotation_y(face.x.atan2(face.z));
    let hips = s.pose.t[root] - turn * s.rest.j[root].with_y(0.0);
    (Vec3::new(hips.x, s.stage.ground(s.place, s.act.ground(), 0.3) - s.rest.floor, hips.z), turn)
}
// What carries every point of something that has just been put on: the skin nearest to it, evened out over the cloth, the more the looser it is.
// (Now, while they stand with their arms out: nothing is near an arm that does not belong to it)
fn homes(s: &Scene, at: &[Vec3], joins: &[Vec<u32>], grip: &[bool], pins: &[(usize, usize, Vec3)]) -> Vec<Home> {
    let (here, turn) = stand(s);
    let on: Vec<Vec3> = at.iter().map(|q| turn.inverse() * (*q - here)).collect();
    let (skin, ways) = (&s.rest.p[..s.d.nb], normals(&s.rest.p[..s.d.nb], &sides(s)));
    let mut near = vec![(0usize, 0.0f32); on.len()];
    let part = on.len().div_ceil(std::thread::available_parallelism().map_or(8, |n| n.get())).max(1);
    std::thread::scope(|t| {
        for (l, o) in on.chunks(part).zip(near.chunks_mut(part)) {
            let ways = &ways;
            t.spawn(move || for (q, o) in l.iter().zip(o) {
                let v = (0..skin.len()).min_by(|a, b| skin[*a].distance_squared(*q).total_cmp(&skin[*b].distance_squared(*q))).unwrap();
                // (over a flat place the nearest point is beside it: straight up counts)
                let far = skin[v].distance(*q);
                *o = (v, if far < 0.02 { (*q - skin[v]).dot(ways[v]).max(0.0) } else { far });
            });
        }
    });
    let bones = s.d.bones.len();
    let mut w = vec![0.0f32; on.len() * bones];
    for (i, (v, _)) in near.iter().enumerate() {
        let (b, k) = s.d.hung(*v);
        (0..4).for_each(|x| w[i * bones + b[x] as usize] += k[x]);
    }
    for _ in 0..16 {
        let was = w.clone();
        std::thread::scope(|t| {
            for (first, rows) in w.chunks_mut(part * bones).enumerate() {
                let (was, near) = (&was, &near);
                t.spawn(move || for (i, row) in rows.chunks_mut(bones).enumerate().map(|(i, r)| (first * part + i, r)).filter(|(i, _)| !joins[*i].is_empty()) {
                    let soft = (0.25 + near[i].1 * 12.0).min(0.9);
                    let n = joins[i].len() as f32;
                    row.iter_mut().for_each(|x| *x *= 1.0 - soft);
                    for j in &joins[i] {
                        row.iter_mut().zip(&was[*j as usize * bones..]).for_each(|(x, y)| *x += y * soft / n);
                    }
                });
            }
        });
    }
    let mut o: Vec<Home> = (0..on.len()).map(|i| {
        let row = &w[i * bones..(i + 1) * bones];
        let mut l: Vec<usize> = (0..bones).filter(|b| row[*b] > 1e-4).collect();
        l.sort_by(|a, b| row[*b].total_cmp(&row[*a]));
        l.truncate(4);
        let all: f32 = l.iter().map(|b| row[*b]).sum();
        let (v, d) = near[i];
        let loose = ((d - 0.03) / 0.12).clamp(0.0, 1.0);
        Home {
            v,
            off: on[i] - skin[v],
            on: std::array::from_fn(|k| l.get(k).map_or((0, 0.0), |b| (*b as u8, row[*b] / all))),
            far: if grip[i] { 0.001 } else { (0.012 + (d - SKIN).max(0.0)).min(0.20) },
            firm: 1.0 - 0.3 * loose,
            near: (1.0 - d / 0.05).max(0.0),
        }
    }).collect();
    // (a band goes with the very skin it lies on, or that comes through where the belly folds)
    for i in (0..o.len()).filter(|i| grip[*i] && near[*i].1 < 0.03) {
        let (b, k) = s.d.hung(o[i].v);
        (o[i].on, o[i].near) = (std::array::from_fn(|x| (b[x], k[x])), 1.0);
    }
    for (i, v, off) in pins {
        let (b, k) = s.d.hung(*v);
        o[*i] = Home { v: *v, off: *off, on: std::array::from_fn(|x| (b[x], k[x])), far: 0.003, firm: 1.0, near: 1.0 };
    }
    o
}
// The hand lets go of what it pulled at. pin: and leaves a pin there. Which piece, and what the pattern should know of it
pub fn let_go(s: &mut Scene, pin: bool) -> Option<(usize, pattern::Held)> {
    let mut r = std::mem::take(&mut s.atelier);
    let mut o = None;
    if let (Some(pull), Some(p)) = (r.pull.as_mut().filter(|p| p.done.is_none()), r.on[2].as_mut()) {
        pull.done = Some(0.0);
        if pin {
            let (here, turn) = stand(s);
            let at = turn.inverse() * (pull.was[pull.hit.point] + pull.by - here);
            let v = (0..s.d.nb).min_by(|a, b| s.rest.p[*a].distance_squared(at).total_cmp(&s.rest.p[*b].distance_squared(at))).unwrap();
            let off = at - s.rest.p[v];
            p.pins.retain(|x| x.0 != pull.hit.point);
            p.pins.push((pull.hit.point, v, off));
            let (b, k) = s.d.hung(v);
            p.home[pull.hit.point] = Home { v, off, on: std::array::from_fn(|x| (b[x], k[x])), far: 0.003, firm: 1.0, near: 1.0 };
            o = Some((pull.hit.piece, pattern::Held { at: pull.hit.flat, v: v as u32, off }));
        }
    }
    s.atelier = r;
    o
}
// What is worn under something else is pressed flat by it, and what lies over it is lifted where there is no room left. The points that moved, and which lie so
// deep under it that nobody sees them
fn tuck(s: &Scene, c: &Cloth, joins: &[Vec<u32>], at: &mut [Vec3]) -> (Vec<usize>, Vec<bool>) {
    const APART: f32 = 0.005;
    let layer = |i: usize| c.order[i] / 64;
    let (low, high) = (0..at.len()).fold((u32::MAX, 0), |(a, b), i| (a.min(layer(i)), b.max(layer(i))));
    if low >= high {
        return (vec![], vec![]);
    }
    let (here, turn) = stand(s);
    let (skin, ways) = (&s.rest.p[..s.d.nb], normals(&s.rest.p[..s.d.nb], &sides(s)));
    // for every point: the way out from the skin, and how far out it is
    let out: Vec<(Vec3, f32)> = {
        let part = at.len().div_ceil(std::thread::available_parallelism().map_or(8, |n| n.get())).max(1);
        let mut o = vec![(Vec3::Y, 0.0f32); at.len()];
        std::thread::scope(|t| for (l, o) in at.chunks(part).zip(o.chunks_mut(part)) {
            let ways = &ways;
            t.spawn(move || for (q, o) in l.iter().zip(o) {
                let q = turn.inverse() * (*q - here);
                let v = (0..ways.len()).min_by(|a, b| skin[*a].distance_squared(q).total_cmp(&skin[*b].distance_squared(q))).unwrap();
                *o = (turn * ways[v], (q - skin[v]).dot(ways[v]));
            });
        });
        o
    };
    let start = at.to_vec();
    let mut under = vec![false; at.len()];
    let cell = |p: Vec3| (p / 0.03).floor().as_ivec3();
    let mut moved = std::collections::BTreeSet::new();
    // first those under something, then those over something (a band is tight: it does not give), and what is still in the way after that
    for over in [false, true, false] {
        let mut cells: std::collections::HashMap<glam::IVec3, Vec<usize>> = Default::default();
        for (k, t) in c.tris.iter().enumerate() {
            let [a, b, d] = t.map(|i| at[i as usize]);
            let (lo, hi) = (cell(a.min(b).min(d)), cell(a.max(b).max(d)));
            for x in lo.x..=hi.x { for y in lo.y..=hi.y { for z in lo.z..=hi.z { cells.entry(glam::IVec3::new(x, y, z)).or_default().push(k) } } }
        }
        let was = at.to_vec();
        for i in 0..at.len() {
            let (n, d) = out[i];
            // how far out the nearest to the skin of what is over it lies (or the furthest out of what is under it)
            let mut to: Option<f32> = None;
            let mut seen = glam::IVec3::MAX;
            for k in -12..=12 {
                let at_ = cell(was[i] + n * (k as f32 * 0.005));
                if at_ == seen { continue }
                seen = at_;
                for t in cells.get(&at_).into_iter().flatten() {
                    let v = c.tris[*t].map(|v| v as usize);
                    if if over { layer(v[0]) >= layer(i) } else { layer(v[0]) <= layer(i) } { continue }
                    let (e1, e2) = (was[v[1]] - was[v[0]], was[v[2]] - was[v[0]]);
                    let h = n.cross(e2);
                    let det = e1.dot(h);
                    if det.abs() < 1e-10 { continue }
                    let r = was[i] - was[v[0]];
                    let u = r.dot(h) / det;
                    let q = r.cross(e1);
                    let (w, far) = (n.dot(q) / det, e2.dot(q) / det);
                    if u < 0.0 || w < 0.0 || u + w > 1.0 || far.abs() > 0.06 { continue }
                    to = Some(to.map_or(far, |t| if over { t.max(far) } else { t.min(far) }));
                }
            }
            let Some(far) = to else { continue };
            under[i] |= !over && far < 0.04;
            let by = if over { (far + APART).clamp(0.0, if c.grip[i] { 0.0 } else { 0.008 }) } else { (far - APART).min(0.0).max((0.003 - (d + (at[i] - start[i]).dot(n))).min(0.0)) };
            if by.abs() > 1e-5 {
                at[i] += n * by;
                moved.insert(i);
            }
        }
    }
    // (not at its edges: there it may swing aside)
    for _ in 0..4 {
        let was = under.clone();
        (0..at.len()).for_each(|i| under[i] &= joins[i].iter().all(|j| was[*j as usize]));
    }
    (moved.into_iter().collect(), under)
}
// where the body carries them now
fn carried(s: &Scene, home: &[Home]) -> Vec<Vec3> {
    let m: Vec<(glam::Mat3, Vec3)> = (0..s.pose.r.len()).map(|b| { let q = glam::Mat3::from_quat(s.pose.r[b]); (q, s.pose.t[b] - q * s.rest.j[b]) }).collect();
    let go = |p: Vec3, on: &mut dyn Iterator<Item = (u8, f32)>| on.filter(|x| x.1 > 0.0).map(|(b, k)| { let (q, t) = m[b as usize]; (q * p + t) * k }).sum::<Vec3>();
    home.iter().map(|h| {
        let skin = s.rest.p[h.v];
        let to = go(skin + h.off, &mut h.on.iter().copied());
        // the flesh gives and shakes: what lies on it goes along
        let (b, k) = s.d.hung(h.v);
        let shake = (s.body[h.v] - go(skin, &mut (0..4).map(|x| (b[x], k[x])))) * h.near;
        to + shake.clamp_length_max(0.05)
    }).collect()
}
// for measuring: how many points of the design are under the skin by more than 2 mm, of how many, and how deep the worst is
pub fn under(s: &Scene) -> Option<(usize, usize, f32)> {
    let r = &s.atelier;
    let (dv, q) = r.card.as_ref()?;
    let at = r.on[2].as_ref()?.sim.read(dv, q).0;
    let ways = normals(&s.body, &r.tris);
    let mut cells: std::collections::HashMap<[i32; 3], Vec<usize>> = Default::default();
    let cell = |p: Vec3| (p / 0.08).floor().as_ivec3().to_array();
    (0..r.tris.len()).for_each(|t| cells.entry(cell(s.body[r.tris[t][0] as usize])).or_default().push(t));
    let deep = |p: Vec3| -> f32 {
        let c = cell(p);
        let mut best = (f32::MAX, 0.0);
        for k in 0..27 {
            for t in cells.get(&[c[0] + k % 3 - 1, c[1] + k / 3 % 3 - 1, c[2] + k / 9 - 1]).into_iter().flatten() {
                let v = r.tris[*t].map(|v| v as usize);
                let (on, w) = closest(p, s.body[v[0]], s.body[v[1]], s.body[v[2]]);
                let d = on.distance(p);
                if d < best.0 {
                    best = (d, if (p - on).dot(ways[v[0]] * w.x + ways[v[1]] * w.y + ways[v[2]] * w.z) < 0.0 { d } else { 0.0 });
                }
            }
        }
        best.1
    };
    let l: Vec<f32> = at.iter().map(|p| deep(*p)).collect();
    Some((l.iter().filter(|d| **d > 0.002).count(), l.len(), l.iter().copied().fold(0.0, f32::max)))
}
// A piece sewn to itself is a tube: it begins bent round what it was drawn over, the seam on the far side. If it is sewn to something else too
// it is turned so that those seams are nearest (a sleeve: its own seam goes under the arm). beside: points of it, and where they are sewn to.
// For each of its points the place, seen from the piece's side: x to the right, y up, z towards who looks. None: it is no tube
fn tube(s: &Scene, p: &pattern::Pattern, i: usize, c: &pattern::Cut, seen: &[Vec3], beside: &[(usize, Vec3)], pressed: Option<&pattern::Drawn>) -> Option<Vec<Vec3>> {
    let piece = &p.pieces[i];
    let line = |r: &pattern::Run| -> Vec<Vec2> { p.edges(r).iter().flat_map(|e| piece.edge(*e).line(12)).collect() };
    let sew = p.all().into_iter().find(|t| {
        // (two edges at one corner are a dart, not a tube)
        let ends = |r: &pattern::Run| [r.from, r.to].map(|e| piece.find(e));
        t.a.piece == i && t.b.piece == i && ends(&t.a).iter().all(|e| !ends(&t.b).contains(e))
    })?;
    let (mut a, mut b) = (line(&sew.a), line(&sew.b));
    b.reverse();
    // along the tube, upwards; and across it, to the right
    let (from, to) = ((a[0] + b[0]) * 0.5, (a[a.len() - 1] + b[b.len() - 1]) * 0.5);
    let mut up = (to - from).normalize_or(Vec2::Y);
    if up.y < 0.0 {
        up = -up;
        a.reverse();
        b.reverse();
    }
    let side = Vec2::new(up.y, -up.x);
    let mean = |l: &[Vec2]| l.iter().map(|q| q.dot(side)).sum::<f32>() / l.len() as f32;
    if mean(&a) > mean(&b) {
        std::mem::swap(&mut a, &mut b);
    }
    // where the left and the right edge are at a height along it
    let edge = |l: &[Vec2], u: f32| -> f32 {
        let q = l.windows(2).find(|w| w[1].dot(up) >= u).unwrap_or(&l[l.len() - 2..]);
        let (u0, u1) = (q[0].dot(up), q[1].dot(up));
        let t = if (u1 - u0).abs() < 1e-6 { 0.0 } else { ((u - u0) / (u1 - u0)).clamp(0.0, 1.0) };
        q[0].dot(side) + (q[1].dot(side) - q[0].dot(side)) * t
    };
    let (lo, hi) = c.flat.iter().fold((f32::MAX, f32::MIN), |(x, y), q| (x.min(q.dot(up)), y.max(q.dot(up))));
    // what it goes round: the part of the body most of the skin along its middle belongs to
    let part = |v: usize| -> usize {
        let n = &s.d.bones[s.d.bone_of(v)].name;
        let right = n.ends_with(".R") as usize;
        if ["upperarm", "lowerarm", "wrist", "finger", "metacarpal"].iter().any(|b| n.starts_with(b)) { 1 + right } else if ["upperleg", "lowerleg", "foot", "toe"].iter().any(|b| n.starts_with(b)) { 3 + right } else { 0 }
    };
    let parts: Vec<usize> = (0..seen.len()).map(part).collect();
    let mut count = [0usize; 5];
    for (v, q) in seen.iter().enumerate() {
        let (u, x) = (q.truncate().dot(up), q.truncate().dot(side));
        if u > lo && u < hi {
            let (l, r) = (edge(&a, u), edge(&b, u));
            count[parts[v]] += (x > l + (r - l) * 0.2 && x < r - (r - l) * 0.2) as usize;
        }
    }
    let most = (0..5).max_by_key(|k| count[*k]).unwrap();
    // (a skirt goes round both legs, a trouser leg round one)
    let both = most == 0 || most > 2 && count[7 - most] * 4 > count[most] || most > 2 && count[0] * 2 > count[most];
    let goes = |k: usize| if both { k == 0 || k > 2 } else { k == most };
    // how the body lies in twelve slices: the middle of it across and in depth, and how far it reaches from there
    const N: usize = 12;
    let mut box_ = [[f32::MAX, f32::MIN, f32::MAX, f32::MIN]; N];
    for (_, q) in seen.iter().enumerate().filter(|(v, _)| goes(parts[*v])) {
        let (u, x) = (q.truncate().dot(up), q.truncate().dot(side));
        let k = ((u - lo) / (hi - lo).max(1e-4) * N as f32).floor();
        // (nothing far beside the piece: the hand of an arm that hangs before the hips)
        if k >= 0.0 && k < N as f32 && x > edge(&a, u) - 0.15 && x < edge(&b, u) + 0.15 {
            let m = &mut box_[k as usize];
            *m = [m[0].min(x), m[1].max(x), m[2].min(q.z), m[3].max(q.z)];
        }
    }
    let full: Vec<usize> = (0..N).filter(|k| box_[*k][1] - box_[*k][0] > 0.02).collect();
    if full.is_empty() {
        return None;
    }
    let slices: Vec<[f32; 4]> = (0..N).map(|k| {
        let m = box_[*full.iter().min_by_key(|f| f.abs_diff(k)).unwrap()];
        [(m[0] + m[1]) * 0.5, (m[1] - m[0]) * 0.5, (m[2] + m[3]) * 0.5, (m[3] - m[2]) * 0.5]
    }).collect();
    // pleats that are ironed in lie folded from the start: how far round a place is then, and how high it lies on the others
    let folded = |t: f32| -> (f32, f32) {
        let Some(d) = pressed else { return (t, 0.0) };
        let q = |k: usize| { let p = d.line[k].0; let u = p.dot(up); let (l, r) = (edge(&a, u), edge(&b, u)); (p.dot(side) - l) / (r - l).max(0.02) };
        let mut best = (f32::MAX, t, 0.0);
        for k in 1..d.line.len() {
            let (x, y) = (q(k - 1), q(k));
            let w = ((t - x) / if (y - x).abs() < 1e-6 { 1e-6 } else { y - x }).clamp(0.0, 1.0);
            let off = (x + (y - x) * w - t).abs();
            if off < best.0 {
                let (m, n) = (d.lie[k - 1], d.lie[k]);
                best = (off, m[1] + (n[1] - m[1]) * w, m[2] + (n[2] - m[2]) * w);
            }
        }
        // (the pleats may count from the other side)
        if (d.lie[d.lie.len() - 1][0] - d.lie[0][0]) * (q(d.line.len() - 1) - q(0)) < 0.0 { (1.0 - best.1, best.2) } else { (best.1, best.2) }
    };
    let place = |q: Vec2, by: f32| {
        let (u, x) = (q.dot(up), q.dot(side));
        let k = ((u - lo) / (hi - lo).max(1e-4) * N as f32 - 0.5).clamp(0.0, (N - 1) as f32);
        let (k0, t) = ((k as usize).min(N - 2), k - (k as usize).min(N - 2) as f32);
        let m: [f32; 4] = std::array::from_fn(|i| slices[k0][i] + (slices[k0 + 1][i] - slices[k0][i]) * t);
        let (l, r) = (edge(&a, u), edge(&b, u));
        // an oval round the body with some room, wider if there is more cloth than that
        let (mut rx, mut rz) = (m[1] + 0.02, m[3] + 0.02);
        let round = std::f32::consts::PI * (2.0 * (rx * rx + rz * rz)).sqrt();
        let more = ((r - l) * pressed.map_or(1.0, |d| d.share) / round).max(1.0);
        let (t, high) = folded(((x - l) / (r - l).max(0.02)).clamp(0.0, 1.0));
        (rx, rz) = (rx * more + high * 0.006, rz * more + high * 0.006);
        let angle = std::f32::consts::TAU * (t - 0.5) + by;
        let flat = side * (m[0] + angle.sin() * rx) + up * u;
        flat.extend(m[2] + angle.cos() * rz)
    };
    let turn = (-17..=18).map(|k| k as f32 * std::f32::consts::TAU / 36.0).map(|by| (by, beside.iter().map(|(k, to)| place(c.flat[*k], by).distance(*to)).sum::<f32>())).min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.abs().total_cmp(&b.0.abs())))?.0;
    Some(c.flat.iter().map(|q| place(*q, turn)).collect())
}
// What is longer than it may be begins in even waves, or in its pleats: left to itself it would crumple anywhere. `there`: where the points of
// the piece are; the same comes back, drawn towards what they are sewn to
fn bunched(there: Vec<Vec3>, piece: &pattern::Piece, c: &pattern::Cut, drawn: &[&pattern::Drawn], round: bool) -> Vec<Vec3> {
    const WAVE: f32 = 0.05; // of cloth in one
    const LAYER: f32 = 0.006;
    // the elastic gathers by itself, where it is: a line that goes nowhere
    let elastic: Vec<pattern::Drawn> = piece.edges().enumerate().filter(|(e, _)| piece.elastic(*e) < 0.93).map(|(e, g)| pattern::Drawn { piece: 0, line: g.line(48).into_iter().map(|q| (q, None, 0.0)).collect(), share: piece.elastic(e), pleats: false, press: false, lie: vec![] }).collect();
    let all: Vec<&pattern::Drawn> = drawn.iter().copied().chain(&elastic).collect();
    if all.is_empty() {
        return there;
    }
    let ways = normals(&there, &c.tris);
    c.flat.iter().zip(&there).zip(&ways).map(|((q, at), way)| {
        let (mut by, mut up, mut sum) = (Vec2::ZERO, 0.0, 0.0);
        for d in &all {
            // the nearest place of the line, and how far along that is
            let (mut best, mut gone) = ((f32::MAX, 0.0, Vec2::ZERO, 0.0), 0.0);
            for w in d.line.windows(2) {
                let side = w[1].0 - w[0].0;
                let t = ((*q - w[0].0).dot(side) / side.length_squared().max(1e-12)).clamp(0.0, 1.0);
                let far = q.distance(w[0].0 + side * t);
                if far < best.0 {
                    let to = |k: usize| w[k].1.map_or(Vec2::ZERO, |to| to - w[k].0);
                    best = (far, gone + side.length() * t, to(0).lerp(to(1), t), w[0].2 + (w[1].2 - w[0].2) * t);
                }
                gone += side.length();
            }
            let (far, along, to, layer) = best;
            let k = 1.0 / (far + 0.005).powi(2);
            sum += k;
            // pleats keep their folds a long way down, gathers open soon
            let left = if d.press { 1.0 } else { (-far / if d.pleats { 0.5 } else { 0.25 }).exp() };
            by += to * left * k;
            // as high as a wave has to be to hold the cloth there is
            let wave = gone / (gone / WAVE).round().max(1.0);
            let high = (wave * d.share / std::f32::consts::PI * (1.0 / d.share - 1.0).sqrt()).min(0.012) * (-far / 0.12).exp();
            up += k * if d.pleats { layer * LAYER * left } else { high * (1.0 - (along / wave * std::f32::consts::TAU).cos()) };
        }
        if round && all.iter().any(|d| d.press) { return *at }
        *at + if round { Vec3::ZERO } else { (by / sum).extend(0.0) } + *way * (up / sum)
    }).collect()
}
// how high every point of a piece lies in the pleats it is sewn into: 0 to 6
fn heights(c: &pattern::Cut, drawn: &[pattern::Drawn], i: usize) -> Vec<u32> {
    let l: Vec<&pattern::Drawn> = drawn.iter().filter(|d| d.piece == i && d.pleats).collect();
    c.flat.iter().map(|q| l.iter().map(|d| {
        let mut best = (f32::MAX, 0.0);
        for w in d.line.windows(2) {
            let side = w[1].0 - w[0].0;
            let t = ((*q - w[0].0).dot(side) / side.length_squared().max(1e-12)).clamp(0.0, 1.0);
            let far = q.distance(w[0].0 + side * t);
            if far < best.0 { best = (far, w[0].2 + (w[1].2 - w[0].2) * t) }
        }
        if d.press || best.0 < 0.08 { (best.1 * 3.0).round() as u32 } else { 0 }
    }).max().unwrap_or(0)).collect()
}
// The pieces of a design put up round the person, each a little off the skin of what it was drawn over; points that are sewn together are one
// from the start, halfway between where the two sides are. None: there is not one that can be cut
pub(super) fn lay(s: &Scene, p: &pattern::Pattern, hold: Hold) -> Option<(Cloth, Vec<Hook>, dress::Mesh, Tailor)> {
    let folk = standing(s);
    let (at, turn) = stand(s);
    let at = at + Vec3::Y * s.rest.floor;
    let (cuts, same, drawn) = p.cut_all();
    let (mut pos, mut tris, mut uv, mut pins, mut snug) = (vec![], vec![], vec![], vec![], vec![]);
    let mut keep: Vec<u32> = vec![];
    let creases = p.creases();
    let (mut stuff, mut layer): (Vec<u8>, Vec<u32>) = (vec![], vec![]);
    let mut whose: Vec<u16> = vec![];
    let mut out: Vec<Vec3> = vec![];
    let mut put: Vec<(bool, Vec2, Vec2)> = vec![];
    let mut first = vec![0u32; cuts.len()];
    let mut n = 0;
    for (i, c) in cuts.iter().enumerate() {
        first[i] = n;
        n += c.as_ref().map_or(0, |c| c.flat.len() as u32);
    }
    let mut laid: Vec<Option<Vec<Vec3>>> = vec![None; cuts.len()];
    // what lies on top of other pieces of its layer (a pocket, the upper half of a button placket)
    let mut rank = vec![0u8; cuts.len()];
    for (i, c) in cuts.iter().enumerate() {
        let Ok(c) = c else { continue };
        let on: std::collections::BTreeSet<usize> = c.flat.iter().step_by(3).filter_map(|q| p.beneath(i, *q)).filter(|j| p.pieces[*j].layer == p.pieces[i].layer).collect();
        rank[i] = on.iter().map(|j| rank[*j] + 1).max().unwrap_or(0).min(7);
    }
    let mut ways: Vec<Option<Vec<Vec3>>> = vec![None; cuts.len()];
    let q0 = Vec3::ZERO;
    let sleeve = |i: usize| p.seams.iter().any(|s| s.a.piece == i && s.b.piece == i);
    // (tubes last: they turn towards what they are sewn to)
    let order: Vec<usize> = (0..cuts.len()).filter(|i| !sleeve(*i)).chain((0..cuts.len()).filter(|i| sleeve(*i))).collect();
    for i in order {
        let (piece, c) = (&p.pieces[i], &cuts[i]);
        let Ok(c) = c else { continue };
        let back = piece.back();
        // the person as seen from the side the piece is on, and back again
        let see = |q: Vec3| if back { Vec3::new(pattern::BACK - q.x, q.y, -q.z) } else { q };
        let seen: Vec<Vec3> = folk.iter().map(|q| see(*q)).collect();
        let (lo, hi) = piece.span();
        let deep = seen.iter().filter(|q| q.x > lo.x - 0.02 && q.x < hi.x + 0.02 && q.y > lo.y - 0.02 && q.y < hi.y + 0.02).map(|q| q.z).fold(f32::MIN, f32::max);
        // one over the other in the order they were drawn
        let under = put.iter().filter(|q| q.0 == back && q.1.cmplt(hi).all() && lo.cmplt(q.2).all()).count();
        put.push((back, lo, hi));
        let z = if deep == f32::MIN { 0.12 } else { deep } + 0.022 + 0.009 * under as f32 + 0.012 * piece.layer as f32;
        let own: Vec<&pattern::Drawn> = drawn.iter().filter(|d| d.piece == i).collect();
        let round = if hold == Hold::Flat { None } else {
            let beside: Vec<(usize, Vec3)> = same.iter().flat_map(|[a, b]| [(a, b), (b, a)]).filter(|(a, b)| a.0 == i && b.0 != i).filter_map(|(a, b)| Some((a.1 as usize, see(laid[b.0].as_ref()?[b.1 as usize])))).collect();
            tube(s, p, i, c, &seen, &beside, own.iter().find(|d| d.press).copied())
        };
        let there = c.flat.iter().enumerate().map(|(k, q)| {
            // (perfectly flat it would not know which way to fold first)
            let wave = 0.0015 * ((q.x * 61.0).sin() + (q.x * 23.0 + q.y * 17.0).sin());
            round.as_ref().map_or(q.extend(z + wave), |r| r[k])
        }).collect::<Vec<Vec3>>();
        ways[i] = Some(normals(&there, &c.tris).into_iter().map(|w| see(w + q0) - see(q0)).collect());
        let there = if hold == Hold::Flat { there } else { bunched(there, piece, c, &own, round.is_some()) };
        let there = there.into_iter().map(see).collect();
        laid[i] = Some(there);
    }
    for (i, (piece, c)) in p.pieces.iter().zip(&cuts).enumerate() {
        let (Ok(c), Some(l)) = (c, laid[i].take()) else { continue };
        pos.extend(l);
        // (in the air it lies as it is drawn; worn, it is as wide as it is cut)
        let eased = piece.eased();
        uv.extend(c.tris.iter().map(|t| t.map(|i| { let q = c.flat[i as usize]; if hold == Hold::Flat { q } else { eased(q) } })));
        tris.extend(c.tris.iter().map(|t| t.map(|k| k + first[i])));
        snug.extend(piece.snug(c, ELASTIC));
        whose.extend(vec![i as u16; c.tris.len()]);
        stuff.extend(vec![p.look(i).stuff as u8; c.tris.len()]);
        layer.extend(heights(c, &drawn, i).into_iter().map(|h| piece.layer as u32 * 64 + rank[i] as u32 * 8 + h));
        out.extend(ways[i].take().unwrap());
        if drawn.iter().any(|d| d.piece == i && d.pleats) || creases[i].iter().any(|l| l.press != 0.0) {
            keep.extend(first[i]..pos.len() as u32);
        }
        // sewn pieces hold each other: only what was pinned on purpose is held in the air
        match hold {
            Hold::Flat => pins.extend((first[i]..pos.len() as u32).map(|k| (k, true))),
            Hold::Hang if !p.sewn(i) || piece.knots.iter().any(|k| k.pin) => pins.extend(piece.hung().into_iter().map(|k| (first[i] + c.along[k][0], false))),
            _ => {}
        }
    }
    if pos.is_empty() {
        return None;
    }
    let mut names: Vec<u32> = (0..pos.len() as u32).collect();
    if hold != Hold::Flat && !same.is_empty() {
        // which points are one: each group is known by its first
        let mut one: Vec<u32> = (0..pos.len() as u32).collect();
        fn top(one: &mut [u32], mut i: u32) -> u32 {
            while one[i as usize] != i {
                one[i as usize] = one[one[i as usize] as usize];
                i = one[i as usize];
            }
            i
        }
        for [(a, i), (b, j)] in same {
            let (x, y) = (top(&mut one, first[a] + i), top(&mut one, first[b] + j));
            one[x.max(y) as usize] = x.min(y);
        }
        let mut sum = vec![(Vec3::ZERO, 0.0f32); pos.len()];
        for i in 0..pos.len() {
            let t = top(&mut one, i as u32) as usize;
            sum[t] = (sum[t].0 + pos[i], sum[t].1 + 1.0);
        }
        let mut new = vec![u32::MAX; pos.len()];
        let mut left = vec![];
        let ways = normals(&folk, &sides(s));
        for i in 0..pos.len() {
            if one[i] == i as u32 {
                new[i] = left.len() as u32;
                let mut q = sum[i].0 / sum[i].1;
                // (halfway between front and back is inside, on the shoulders: there it begins on the skin)
                if sum[i].1 > 1.0 {
                    let v = (0..folk.len()).min_by(|a, b| folk[*a].distance_squared(q).total_cmp(&folk[*b].distance_squared(q))).unwrap();
                    if (q - folk[v]).dot(ways[v]) < 0.01 {
                        q = folk[v] + ways[v] * 0.012;
                    }
                }
                left.push(q);
            }
        }
        let name: Vec<u32> = (0..pos.len()).map(|i| new[top(&mut one, i as u32) as usize]).collect();
        pos = left;
        // (at the tip of a dart a triangle can close on itself: it is no cloth any more)
        tris.iter_mut().for_each(|t: &mut [u32; 3]| *t = t.map(|i| name[i as usize]));
        let whole: Vec<bool> = tris.iter().map(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]).collect();
        let kept = |i: &mut usize| { *i += 1; whole[*i - 1] };
        let (mut i, mut j, mut k) = (0, 0, 0);
        tris.retain(|_| kept(&mut i));
        uv.retain(|_| kept(&mut j));
        snug.retain(|_| kept(&mut k));
        let mut m = 0;
        stuff.retain(|_| kept(&mut m));
        let mut m = 0;
        whose.retain(|_| kept(&mut m));
        // (sewn to each other, both belong to the lower)
        let was = std::mem::replace(&mut layer, vec![u32::MAX; pos.len()]);
        let ways = std::mem::replace(&mut out, vec![Vec3::ZERO; pos.len()]);
        ways.iter().zip(&name).for_each(|(w, i)| out[*i as usize] += *w);
        was.iter().zip(&name).for_each(|(l, i)| layer[*i as usize] = layer[*i as usize].min(*l));
        keep.iter_mut().for_each(|i| *i = name[*i as usize]);
        for q in &mut pins {
            q.0 = name[q.0 as usize];
        }
        pins.sort_unstable();
        pins.dedup_by_key(|q| q.0);
        names = name;
    }
    pos.iter_mut().for_each(|q| *q = at + turn * *q);
    let root = s.d.bone("root");
    let mut cloth = Cloth::new(pos, tris, uv);
    if hold != Hold::Flat {
        snug.iter().enumerate().filter_map(|(t, e)| Some((t, (*e)?))).for_each(|(t, (way, share))| cloth.snug(t, way, share));
    }
    keep.into_iter().for_each(|i| cloth.keep[i as usize] = true);
    (cloth.stuff, cloth.order) = (stuff, layer);
    cloth.out = out.iter().map(|w| turn * w.normalize_or_zero()).collect();
    let name = |i: usize, k: u32| names[(first[i] + k) as usize];
    if hold != Hold::Flat {
        for (i, c) in cuts.iter().enumerate() {
            let Ok(c) = c else { continue };
            for (l, on) in creases[i].iter().zip(&c.lines).filter(|l| l.0.press != 0.0) {
                cloth.press(&on.iter().map(|k| name(i, *k)).collect::<Vec<_>>(), l.press);
            }
        }
    }
    let mesh = dress::Mesh::new(p, &cuts, &name, hold != Hold::Flat);
    let mut hooks = vec![];
    for (i, whole) in pins {
        let q = cloth.pos[i as usize];
        // what is flat goes with the hips; what hangs, with the part of the body it hangs at
        let bone = if whole { root } else { s.d.bone_of((0..s.d.nb).min_by(|a, b| s.body[*a].distance_squared(q).total_cmp(&s.body[*b].distance_squared(q))).unwrap_or(0)) };
        hooks.push(Hook { bone, off: s.pose.r[bone].inverse() * (q - s.pose.t[bone]) });
        cloth.pin(i, q);
    }
    Some((cloth, hooks, mesh, Tailor { cuts, first, names, whose }))
}

fn sheet(s: &Scene) -> Cloth {
    let (size, n) = (1.3f32, 61usize);
    let head = s.pose.t[s.d.bone("head")];
    let top = s.body.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let turn = glam::Quat::from_rotation_y(0.5);
    let (pos, tris, uv) = grid(n, n, false, |i, j| Vec2::new(i as f32, j as f32) * (size / (n - 1) as f32), |i, j| {
        let q = Vec3::new(i as f32 / (n - 1) as f32 - 0.5, 0.0, j as f32 / (n - 1) as f32 - 0.5) * size;
        Vec3::new(head.x, top + 0.07, head.z) + turn * q
    });
    Cloth::new(pos, tris, uv)
}

// A skirt from one piece: part of a ring, its inner edge as long as the waist is round, sewn down one side
fn skirt(s: &Scene, tris: &[[u32; 3]], out: &[Vec3]) -> (Cloth, Vec<Grip>) {
    const ROUND: usize = 84;
    const DOWN: usize = 33;
    let (long, flare) = (0.60f32, 1.5f32); // how long, and how much wider the hem is than the waist
    // the waist on the body as modelled: how far out the skin is at that height, all round
    let root = s.d.bone("root");
    let high = s.rest.j[s.d.bone("spine04")].y + 0.025;
    let mid = Vec2::new(0.0, s.rest.j[s.d.bone("spine04")].z);
    // (not the arms, which hang beside it)
    let trunk: Vec<bool> = (0..s.d.nb).map(|v| { let n = &s.d.bones[s.d.bone_of(v)].name; !["shoulder", "upperarm", "lowerarm", "wrist", "finger", "metacarpal"].iter().any(|p| n.starts_with(p)) }).collect();
    let rest = &s.rest.p;
    // where the trunk's triangles cross that height
    let mut cut: Vec<Vec3> = vec![];
    for t in tris.iter().filter(|t| t.iter().all(|v| trunk[*v as usize])) {
        for k in 0..3 {
            let (a, b) = (rest[t[k] as usize], rest[t[(k + 1) % 3] as usize]);
            if (a.y - high) * (b.y - high) < 0.0 {
                cut.push(a.lerp(b, (high - a.y) / (b.y - a.y)));
            }
        }
    }
    let angle = |i: usize| std::f32::consts::TAU * i as f32 / ROUND as f32;
    let dir = |i: usize| Vec2::new(angle(i).sin(), angle(i).cos());
    let mut radius: Vec<f32> = (0..ROUND).map(|i| cut.iter().filter_map(|p| { let q = Vec2::new(p.x, p.z) - mid; (q.normalize_or_zero().dot(dir(i)) > 0.995).then(|| q.length()) }).fold(0.0, f32::max)).collect();
    for _ in 0..3 {
        let was = radius.clone();
        for i in 0..ROUND {
            let (a, b) = (was[(i + ROUND - 1) % ROUND], was[(i + 1) % ROUND]);
            radius[i] = if was[i] > 0.0 { (was[i] + 0.25 * (a + b - 2.0 * was[i]).max(0.0)).max(was[i]) } else { (a + b) * 0.5 };
        }
    }
    let ring: Vec<Vec3> = (0..ROUND).map(|i| { let q = mid + dir(i) * (radius[i] + 0.007); Vec3::new(q.x, high, q.y) }).collect();
    let mut along = vec![0.0f32];
    for i in 0..ROUND {
        along.push(along[i] + ring[i].distance(ring[(i + 1) % ROUND]));
    }
    let waist = along[ROUND];
    let spread = waist * flare / long; // the angle of the sector
    let inner = waist / spread;
    let drop = |j: usize| long * j as f32 / (DOWN - 1) as f32;
    let flat = |i: usize, j: usize| {
        let a = spread * along[i] / waist;
        Vec2::new(a.sin(), a.cos()) * (inner + drop(j))
    };
    // every point of the waist is held where the skin nearest it goes
    let grips: Vec<Grip> = ring
        .iter()
        .map(|p| {
            let (mut best, mut grip) = (f32::MAX, Grip { tri: 0, share: Vec3::X, off: 0.0 });
            for (k, t) in tris.iter().enumerate().filter(|(_, t)| t.iter().all(|v| trunk[*v as usize])) {
                let [a, b, c] = t.map(|v| rest[v as usize]);
                let (q, share) = closest(*p, a, b, c);
                let d = q.distance(*p);
                if d < best {
                    best = d;
                    grip = Grip { tri: k as u32, share, off: d.max(SKIN + 0.001) };
                }
            }
            grip
        })
        .collect();
    let held: Vec<Vec3> = grips
        .iter()
        .map(|g| {
            let v = tris[g.tri as usize].map(|v| v as usize);
            let at = s.body[v[0]] * g.share.x + s.body[v[1]] * g.share.y + s.body[v[2]] * g.share.z;
            at + (out[v[0]] * g.share.x + out[v[1]] * g.share.y + out[v[2]] * g.share.z).normalize_or(Vec3::Y) * g.off
        })
        .collect();
    // begun as a cone round the legs, turned as the hips are
    let slope = (spread / std::f32::consts::TAU).min(0.9);
    let turn = s.pose.r[root];
    let (pos, t, uv) = grid(ROUND, DOWN, true, flat, |i, j| {
        let i_ = i % ROUND;
        let d = drop(j);
        // (with the start of folds in it: a perfectly even cone has no way to know where to fold first)
        let out = d * slope * (1.0 + 0.14 * (angle(i_) * 9.0 + 2.0 * (angle(i_) * 2.0).sin()).sin());
        let q = Vec3::new(dir(i_).x * out, -d * (1.0 - slope * slope).sqrt(), dir(i_).y * out);
        held[i_] + turn * q
    });
    let mut cloth = Cloth::new(pos, t, uv);
    for (i, p) in held.iter().enumerate() {
        cloth.pin(i as u32, *p);
    }
    for j in 1..DOWN {
        for i in 0..ROUND {
            cloth.leash.push(((j * ROUND + i) as u32, i as u32, drop(j) * 1.02));
        }
    }
    (cloth, grips)
}
