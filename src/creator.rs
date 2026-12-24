// The character creator: a scene of its own (`treeworld creator`, creator.bat). Left drag turns the person, the wheel comes closer, right drag
// moves up and down, middle drag moves the lamp. The panel has a page for every part of the body (creator_pages.rs); under "Change one part only" its sliders change that part alone.
// H opens the hair creator: haircuts, sliders and brushes that work on the hair itself. Esc goes back from there, then quits.
// G walks them around: recorded movement, steered (motion.rs).
// Grab the skin and only that place moves (the wheel sets how much skin comes along); with Shift the whole shape follows instead.
#[path = "groom.rs"]
pub mod groom;
#[path = "sway.rs"]
mod sway;
#[path = "rind.rs"]
pub mod rind;
#[path = "marks.rs"]
pub mod marks;
#[path = "cloth.rs"]
pub mod cloth;
#[path = "cloth_dress.rs"]
pub mod cloth_dress;
use cloth_dress::Shoes;
#[path = "workbench.rs"]
mod workbench;
#[path = "creator_pages.rs"]
mod pages;
#[path = "stage.rs"]
pub mod stage;
#[path = "goods.rs"]
pub mod goods;
#[path = "stores.rs"]
pub mod stores;
#[path = "act.rs"]
pub mod act;
#[path = "moves.rs"]
pub mod moves;
#[path = "bags.rs"]
pub mod bags;
#[path = "settle.rs"]
pub mod settle;
use crate::human::motion::{Bank, Mover, Want, GAITS};
use crate::human::{self, Data, Person, Recipe, Rest, Rig, Soft, MACROS, MOVES, PARTS, SOFT};
use crate::studio::{write_png, Hairs, Studio, Tex, View, DIR};
use crate::{ui, wait, window};
use glam::{Vec2, Vec3};
use std::collections::HashSet;
use std::time::Instant;

// ---------------------------------------------------------------- the person being made
#[derive(Clone)]
struct Lists {
    skins: Vec<String>,
    eyes: Vec<String>,
    brows: Vec<usize>,
    lashes: Vec<usize>,
}
pub struct Scene {
    pub d: std::sync::Arc<Data>,
    rig: std::sync::Arc<Rig>,
    pub c: Person,
    pub rest: Rest,
    hang: Vec<usize>, // the bone each point hangs on most
    soft: Option<Soft>,
    pub pose: human::Pose,
    pub body: Vec<Vec3>,
    kind: usize,
    from: usize, // the movement before this one, fading out
    blend: f32,
    clock: f32,
    wide: f32,
    lists: Lists,
    pub worn: Vec<(usize, usize)>, // fitted part, picture
    pub pics: Vec<(String, Tex)>,
    pub hairs: Vec<Hairs>,
    pub skin: usize,
    pub ball: Vec<std::ops::Range<u32>>,
    pub cornea: Vec<std::ops::Range<u32>>,
    pub shift: f32,
    seed: u32,
    soft_on: bool,
    pub pick: glam::Vec4,             // the point under the hand, how bright its ring is
    pub reach: f32,                   // how much skin a pull here would take along, metres
    pub marks: Vec<marks::Mark>,      // what is drawn over the picture
    pub show: [bool; 6],              // marks::SHOW
    handles: Vec<marks::Handle>,
    tapes: Vec<marks::Tape>,
    edges: Vec<[u32; 2]>,
    made: u32,                        // counts the shapes
    said: (u32, u32, Vec<String>),    // what is up to date: tapes for which shape, the paint's key, labels
    said_wide: Vec<f32>,
    planted: usize,
    cut: Option<groom::Style>,        // what the colour of the scalp was made for
    pub still: bool,                  // the hair does not move: it is being brushed
    extra: Vec<marks::Mark>,          // what else is drawn over the picture
    scalp: Vec<f32>,                  // how much the roots of the hair hide the skin
    pub tick: std::cell::Cell<f32>,   // seconds lived since the last picture: the hair moves on the GPU, once a picture
    round: Vec<(usize, Vec3, Vec3, f32)>, // the arms, for hair: bone, two ends and radius, on the body as modelled
    pub rind: Option<rind::Rind>,         // neck, shoulders and trunk with the clothes, for hair (only who has hair that reaches them)
    pub borne: std::cell::Cell<Option<(Vec3, glam::Quat)>>, // where that stood in the last picture, from the head
    was: Option<(Box<[Recipe; 7]>, f32)>, // the shape before this one, and how far the change has come
    pub cloth: cloth::Wardrobe,       // what is worn (cloth.rs)
    bank: Option<std::sync::Arc<Bank>>,   // recorded movement, and the person in it
    mover: Option<Mover>,
    steer: Option<Want>,  // somebody walks them around
    pub stage: stage::Stage, // what stands in the room while they are walked around
    pub act: act::Act,       // what they do with it
    pub bags: bags::Bags,    // what they carry in their hands and on their back (bags.rs)
    pub place: Vec2,      // where on the floor they are, x and z
    pub floor: f32,       // 1: a wide floor with lines
    pub going: Vec3,      // metres a second over the floor
    pub gone: f32,        // metres so far
    pub led: std::cell::Cell<Vec3>, // the head in the last picture
    pub skull: (Vec3, Vec<f32>), // the shape of the head that hair slides over: see comb.wgsl
    pub imp_hair: Vec<Vec<Vec3>>, // lightweight head-local guide strands for crowd impostor baking
    imp_hair_ready: bool,         // lazily populated on first impostor bake
    pub imp_cloth: Vec<([f32; 3], f32, usize)>, // cached per-vertex impostor clothing (rgb, outward_offset_m, of cloth::CLOTHS)
    shoes: Option<cloth_dress::Shoes>,   // townspeople only
    pub shod: Vec<usize>,                // points of the body that are leather
    pub grown: Option<Grown>, // hair that is ready to be given to the card
    pub handed: f32,               // drawn in full: the share of pixels already left to the mesh (npc.rs, human.wgsl)
    pub hero_ready: bool,         // true when GPU hairs, skull, and soft tissue are allocated for Hero rendering
    pub settle: Option<settle::Settle>, // sitting or lying on something
    sits: bool, // the player does, and stays; else they are on their way up
    pub hunger: crate::hunger::Hunger,  // only the player's changes
}
// the colour of the skin under the hair: that of a strand, as human.wgsl has it, in the shade of the others
fn scalp_tint(c: &Person) -> [f32; 3] {
    let (k, red, grey) = (c.hair_dark, c.hair_red, c.hair_grey);
    let tint = [(0.44, 0.10, 0.62), (0.67, 0.55, 0.63), (1.08, 1.15, 0.65)].map(|(m, r, g): (f32, f32, f32)| {
        let c = (-((k * k * 13.0 + k * 2.6 + 0.22) * m + red * 1.25 * 0.40 * r) * 0.95).exp();
        (c + (g - c) * grey) * 0.40
    });
    // between the hairs it is skin in the shade, not paint: less colour than the hair, or the edge looks like a rash
    let dull = tint[0] * 0.35 + tint[1] * 0.45 + tint[2] * 0.20;
    tint.map(|c| c + (dull - c) * 0.45)
}
// a save is written beside the old one and then takes its place: a full disk or a crash half way does not leave a cut-off file
fn save_text(path: &str, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(dir)?;
    }
    let new = format!("{}.new", path);
    let mut f = std::fs::File::create(&new)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&new, path)
}
// Before the first save of a run over a file, the file as it was is set aside: last.txt as last.before.txt. The creator does not
// open the saved person by itself, so F5 can put a new one over it. Says where it went, if there was anything to keep.
fn keep_before(path: &str, kept: &mut HashSet<String>) -> std::io::Result<Option<String>> {
    if kept.contains(path) {
        return Ok(None);
    }
    let old = std::path::Path::new(path).with_extension("before.txt");
    let did = match std::fs::copy(path, &old) {
        Ok(_) => Some(old.to_string_lossy().replace('\\', "/")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    kept.insert(path.to_string());
    Ok(did)
}
fn save_keeping(path: &str, text: &str, kept: &mut HashSet<String>) -> std::io::Result<String> {
    let old = keep_before(path, kept)?;
    save_text(path, text)?;
    Ok(match old {
        Some(o) => format!("saved; the one before: {}", o),
        None => format!("saved {}", path),
    })
}
// somebody's hair, grown and waiting for the card (Scene::growth)
pub struct Grown {
    groom: Option<groom::Groom>,
    scalp: Option<Vec<f32>>,
    fine: Option<Vec<[f32; 4]>>, // the colour that makes on the skin
    fits: Vec<(usize, crate::strands::Strands)>,
}
// What everybody is made from. It can go to another thread: making somebody takes a dozen milliseconds
#[derive(Clone)]
pub struct Stock {
    d: std::sync::Arc<Data>,
    rig: std::sync::Arc<Rig>,
    bank: Option<std::sync::Arc<Bank>>,
    tailor: std::sync::Arc<cloth::Tailor>,
    hang: Vec<usize>,
    lists: Lists,
    ball: Vec<std::ops::Range<u32>>,
    cornea: Vec<std::ops::Range<u32>>,
}
// what is known about somebody who is to be made
#[derive(Clone, Copy, Debug)]
pub struct Looks {
    pub woman: bool,
    pub age: f32,
    pub kin: u32, // the same number: the same origin
}
pub struct Trace {
    pub doing: &'static str,
    pub state: &'static str,
    pub clip: String,
    pub crouch: bool,
    pub body: &'static str,
    pub facing: f32,
    pub going: Vec2,
    pub chest: f32,
    pub head: f32,
    pub down: [bool; 2], // the recording has this foot on the floor
}
impl Scene {
    fn new(d: std::sync::Arc<Data>, st: &Studio) -> Scene {
        let files = |pre: &str| {
            let mut v: Vec<String> = std::fs::read_dir(DIR).unwrap().filter_map(|f| f.ok()?.file_name().into_string().ok()).filter(|f| f.starts_with(pre) && (f.ends_with(".png") || f.ends_with(".bc7"))).collect();
            v.sort();
            v
        };
        // the skins of tools/humanoit/pictures.mjs; plain pictures only where those are missing
        let mut skins = files("skin4k_");
        if skins.is_empty() {
            skins = files("skin_");
        }
        let kind = |k: &str| (0..d.fits.len()).filter(|&i| d.fits[i].kind == k).collect::<Vec<_>>();
        let lists = Lists { skins, eyes: files("eye_"), brows: kind("eyebrows"), lashes: kind("eyelashes") };
        // the eye's mesh holds the ball and, apart from it, the clear cornea: told by where its picture is
        let (mut ball, mut cornea) = (Vec::new(), Vec::new());
        let f = &d.fits[kind("eyes")[0]];
        for t in (f.i0..f.i0 + f.ni).step_by(3) {
            let clear = (0..3).all(|k| {
                let q = d.fuv[f.v0 + d.ftri[t + k] as usize];
                q[0] > 0.87 && q[1] > 0.87
            });
            let l: &mut Vec<std::ops::Range<u32>> = if clear { &mut cornea } else { &mut ball };
            match l.last_mut() {
                Some(r) if r.end == t as u32 => r.end += 3,
                _ => l.push(t as u32..t as u32 + 3),
            }
        }
        let c = Person { base: d.recipe(), own: Default::default(), skin: 0, tone: 0.0, detail: DETAIL_DEFAULT, fiber: FIBER_DEFAULT, hair_gravity: 0.5, eyes: 2, brows: 0, lashes: 0, hair: 14, hair_dark: 0.45, hair_red: 0.25, hair_grey: 0.0, soft: [1.0; 6], smile: 0.25, hold: 0.5, breeze: 0.15, style: groom::STYLES[13], dabs: vec![], dye: [0.0; 3], traits: Default::default() };
        let rest = d.rest(&c);
        let rig = std::sync::Arc::new(Rig::new(&d));
        let pose = rig.pose(&d, &rest, 0, 0.0, 0.0);
        let soft = Some(Soft::new(&d, &rest, &c));
        let hang = (0..d.nb).map(|v| d.bone_of(v)).collect();
        let handles = marks::handles(&d, &rest);
        let mut edges: Vec<[u32; 2]> = d.face.iter().map(human::around).flat_map(|f| (0..f.len()).map(move |k| [f[k].min(f[(k + 1) % f.len()]), f[k].max(f[(k + 1) % f.len()])])).collect();
        edges.sort();
        edges.dedup();
        let mut s = Scene { d, rig, c, rest, hang, soft, pose, body: vec![], kind: 0, from: 0, blend: 1.0, clock: 0.0, wide: 0.0, lists, worn: vec![], pics: vec![], hairs: vec![], skin: 0, ball, cornea, shift: 0.0, seed: 7, soft_on: true, pick: glam::Vec4::ZERO, reach: 0.0, marks: vec![], show: [true, false, false, false, false, false], handles, tapes: vec![], edges, made: 1, said: (0, 0, vec![]), said_wide: vec![], still: false, extra: vec![], scalp: vec![], cut: None, planted: 0, tick: Default::default(), round: vec![], rind: None, borne: Default::default(), was: None, cloth: Default::default(), bank: Bank::load(&format!("{}motion.bin", DIR)).map(std::sync::Arc::new), mover: None, steer: None, stage: Default::default(), act: Default::default(), bags: Default::default(), place: Vec2::ZERO, floor: 0.0, going: Vec3::ZERO, gone: 0.0, led: Default::default(), skull: (Vec3::ZERO, vec![0.0; 576]), imp_hair: vec![], imp_hair_ready: false, imp_cloth: vec![], shoes: None, shod: vec![], grown: None, handed: 0.0, hero_ready: true, settle: None, sits: false, hunger: Default::default() };
        s.mover = s.bank.as_deref().map(Mover::new);
        s.skin_for();
        s.reshape();
        s.looks(st);
        s.step(0.0);
        s
    }
    // The skins nearest to this person's sex, origin and age
    fn skin_best(&self) -> Vec<usize> {
        const AGES: [&str; 3] = ["young", "middleage", "old"];
        let m = &self.c.base.m;
        let age = if m[1] < 40.0 { 0 } else if m[1] < 62.0 { 1 } else { 2i32 };
        let race = if m[6] >= m[7] && m[6] >= m[8] { "african" } else if m[7] >= m[8] { "asian" } else { "caucasian" };
        let sex = if m[0] < 0.5 { "female" } else { "male" };
        let score = |s: &String| {
            let w: Vec<&str> = s.split(['_', '.']).collect(); // skin4k, age, origin, sex, person, bc7
            let a = AGES.iter().position(|a| w.get(1) == Some(a)).unwrap_or(0) as i32;
            (w.get(3) == Some(&sex)) as i32 * 100 + (w.get(2) == Some(&race)) as i32 * 20 - (a - age).abs() * 5
        };
        let top = self.lists.skins.iter().map(score).max().unwrap_or(0);
        (0..self.lists.skins.len()).filter(|&i| score(&self.lists.skins[i]) == top).collect()
    }
    fn skin_for(&mut self) {
        let b = self.skin_best();
        if !b.contains(&self.c.skin) {
            self.c.skin = b.first().copied().unwrap_or(0);
        }
    }
    fn recipes(c: &Person) -> Box<[Recipe; 7]> {
        Box::new(std::array::from_fn(|i| if i == 6 { c.base.clone() } else { c.own[i].as_ref().unwrap_or(&c.base).clone() }))
    }
    // the person as they are right now: on the way from the last shape to the new one
    fn shown(&self) -> Person {
        let mut c = self.c.clone();
        if let Some((was, k)) = &self.was {
            let k = k * k * (3.0 - 2.0 * k);
            let same = was[..6].iter().all(|r| *r == was[6]) && c.own.iter().all(|o| o.is_none());
            if !same {
                let to = Self::recipes(&c);
                for i in 0..6 {
                    c.own[i] = Some(was[i].mix(&to[i], k));
                }
            }
            c.base = was[6].mix(&c.base, k);
        }
        c
    }
    // call before changing the person: the body then flows into its new shape
    fn flow(&mut self) {
        self.was = Some((Self::recipes(&self.shown()), 0.0));
    }
    pub(crate) fn reshape(&mut self) {
        let c = self.shown();
        self.rest = self.d.rest(&c);
        self.put_shoes_on();
        if let Some(i) = self.cloth.rack.shoes {
            self.rest.floor -= cloth::cuts::sole(i, &self.d);
        }
        let b = &c.base.m;
        self.wide = ((b[3] - 0.5) * 2.0).clamp(0.0, 2.4) * 0.6 + b[2].max(0.5) * 0.3 - 0.15;
        let mut next_soft = Soft::new(&self.d, &self.rest, &c);
        if let Some(old) = self.soft.take() {
            next_soft.carry_on(old);
        }
        self.soft = Some(next_soft);
        self.round = self.bodies();
        self.rind = None;
        self.skull = self.skull_map();
        self.made += 1;
        if let Some(m) = &mut self.mover {
            m.loose();
        }
    }
    // new strands if the style needs other ones; combing them is done when they are drawn
    fn hairdo(&mut self, st: &Studio) {
        self.hairdo_target(st, None);
    }
    fn hairdo_target(&mut self, st: &Studio, cg: Option<&crate::studio::CharGpu>) {
        let want = (self.c.hair > 0).then_some(self.c.style);
        let roots = self.c.dabs.iter().filter(|d| d.tool > 7).count();
        if self.cut == want && self.cut.is_some() && self.planted == roots {
            return;
        }
        let size = want.map(|s| s.size());
        self.hairs.retain(|h| h.groom.as_ref().is_none_or(|g| Some(g.0.borrow().size) == size));
        if let Some(s) = &want {
            if !self.hairs.iter().any(|h| h.fit == usize::MAX) {
                let h = match (cg, self.grown.as_mut().and_then(|g| g.groom.take())) {
                    (Some(c), Some(g)) => st.style_from(g, &c.air),
                    (Some(c), None) => st.style_for(&self.d, s, c),
                    _ => st.style(&self.d, s),
                };
                self.hairs.push(h);
            }
        }
        self.scalp = match self.grown.as_mut().and_then(|g| g.scalp.take()) {
            Some(s) => s,
            None => want.map_or(vec![], |s| groom::scalp(&self.d, &s, &self.rest, &self.c.dabs)),
        };
        self.planted = roots;
        self.cut = want;
        self.said.1 = u32::MAX;
        self.paint_target(st, None, cg);
    }
    // colour on the skin: what a view shows, or else the roots of the hair
    fn paint(&mut self, st: &Studio, part: Option<usize>) {
        self.paint_target(st, part, None);
    }
    fn paint_target(&mut self, st: &Studio, part: Option<usize>, cg: Option<&crate::studio::CharGpu>) {
        let [_, parts, soft, ..] = self.show;
        let hair = [self.c.hair_dark, self.c.hair_red, self.c.hair_grey].map(|x| (x * 50.0) as u32);
        let key = if parts { 1 + part.map_or(0, |p| p as u32 + 1) } else if soft { 100 + self.made } else { 1 << 30 | hair[0] << 16 | hair[1] << 8 | hair[2] };
        if key != self.said.1 {
            self.said.1 = key;
            let tint = scalp_tint(&self.c);
            let col = [[0.75, 0.24, 0.16], [0.14, 0.34, 0.75], [0.78, 0.52, 0.10], [0.50, 0.20, 0.62], [0.12, 0.52, 0.30], [0.10, 0.50, 0.58]];
            let give = if soft && !parts { self.soft.as_ref().map_or_else(|| vec![0.0; self.d.nb], |s| s.give(self.d.nb)) } else { vec![] };
            let mut c: Vec<[f32; 4]> = (0..self.d.nb).map(|v| {
                if parts {
                    let k = self.d.bones[self.hang[v]].part;
                    let [r, g, b] = col[k];
                    [r, g, b, if part == Some(k) { 0.80 } else { 0.42 }]
                } else if soft {
                    let g = give[v];
                    [0.05 + 0.85 * g, 0.10 + 0.30 * (g * 2.0).min(1.0) - 0.18 * g * g, 0.40 * (1.0 - g), 0.80]
                } else {
                    [tint[0], tint[1], tint[2], self.scalp.get(v).copied().unwrap_or(0.0)]
                }
            }).collect();
            if !parts && !soft {
                self.leather()(&mut c);
            }
            let painted = self.cloth.over(c);
            let fine = self.grown.as_mut().and_then(|g| g.fine.take());
            match cg {
                Some(t) if fine.is_some() && !parts && !soft => st.paint_ready(t, &fine.unwrap()),
                Some(t) => st.paint_extra(t, &painted),
                None => st.paint(&painted),
            }
        }
    }
    // everything that lies over the picture. seen: how clearly each grab point shows; hot: the one under the hand; part: the one it is over
    fn overlay(&mut self, st: &Studio, font: &mut ui::Panel, seen: &[f32], hot: Option<usize>, part: Option<usize>, held: Option<String>) {
        use marks::{dot, line, ring, Mark};
        self.paint(st, part);
        let [_, _, _, wire, bones, sizes] = self.show;
        if sizes && self.said.0 != self.made {
            self.tapes = marks::tapes(&self.d, &self.rest, &self.hang);
            self.said.0 = self.made;
        }
        let mut m = std::mem::take(&mut self.marks);
        m.clear();
        let mut words: Vec<(String, Vec3, [f32; 2], f32)> = Vec::new();
        let body = &self.body;
        if wire {
            m.extend(self.edges.iter().map(|e| line(body[e[0] as usize], body[e[1] as usize], 1.0, [0.55, 0.80, 1.0, 0.38], 0.0)));
        }
        if bones {
            for (i, b) in self.d.bones.iter().enumerate().filter(|b| b.1.parent != usize::MAX && !b.1.name.starts_with("special") && !self.d.bones[b.1.parent].name.starts_with("special") && !b.1.name.starts_with("breast")) {
                m.push(line(self.pose.t[b.parent], self.pose.t[i], 2.0, [1.0, 0.86, 0.55, 0.9], 0.75));
                m.push(dot(self.pose.t[i], 2.6, [1.0, 1.0, 1.0, 0.95], 0.85));
            }
        }
        if sizes {
            for t in &self.tapes {
                let at = |o: &marks::On| body[o.0 as usize].lerp(body[o.1 as usize], o.2);
                let mut best_p: Option<Vec3> = None;
                for s in &t.line {
                    let (a, b) = (at(&s[0]), at(&s[1]));
                    m.push(line(a, b, 2.0, [1.0, 0.70, 0.30, 0.95], 0.12));
                    if best_p.is_none_or(|p| a.x > p.x) {
                        best_p = Some(a);
                    }
                }
                if let Some(p) = best_p {
                    words.push((format!("{}  {:.0} cm", t.name, t.cm), p, [10.0, 0.0], 1.0));
                }
            }
            let (x, h) = (0.62, self.rest.height);
            m.push(line(Vec3::new(x, 0.0, 0.0), Vec3::new(x, h, 0.0), 1.5, [0.8, 0.85, 0.9, 0.7], 0.3));
            for k in 0..=(h * 10.0) as usize {
                m.push(line(Vec3::new(x, k as f32 * 0.1, 0.0), Vec3::new(x + if k % 5 == 0 { 0.05 } else { 0.025 }, k as f32 * 0.1, 0.0), 1.5, [0.8, 0.85, 0.9, 0.7], 0.3));
            }
            words.push((format!("{:.0} cm", h * 100.0), Vec3::new(x, h, 0.0), [10.0, 0.0], 1.0));
        }
        for (i, (a, h)) in seen.iter().zip(&self.handles).enumerate().filter(|q| *q.1 .0 > 0.01) {
            if hot == Some(i) {
                m.push(ring(body[h.v], 10.0, [1.0, 0.72, 0.38, 1.0]));
                m.push(dot(body[h.v], 5.5, [1.0, 0.62, 0.28, 1.0], 0.0));
                words.push((h.name.clone(), body[h.v], [18.0, 0.0], 1.0));
            } else {
                m.push(dot(body[h.v], 3.6, [1.0, 1.0, 1.0, a * 0.9], 0.0));
            }
        }
        if let (Some(w), None) = (held, hot) {
            words.push((w, self.pick.truncate(), [18.0, 0.0], 1.0));
        }
        m.append(&mut self.extra);
        words.truncate(marks::ROWS);
        let (w, h) = marks::SHEET;
        let same_words = words.len() == self.said.2.len() && words.iter().zip(&self.said.2).all(|(a, b)| a.0 == *b);
        if !same_words {
            let new: Vec<String> = words.iter().map(|w| w.0.clone()).collect();
            let mut b = vec![0u32; w * h];
            let x: Vec<f32> = new.iter().enumerate().map(|(i, t)| font.text(&mut b, w, h, 8.0, i as f32 * 24.0 + 17.0, 15, t, [255; 3]) + 8.0).collect();
            let alpha: Vec<u8> = b.into_iter().map(|p| p as u8).collect();
            st.labels(&alpha);
            self.said.2 = new;
            self.said_wide = x;
        }
        let wide = &self.said_wide;
        for (i, (_, p, off, a)) in words.iter().enumerate() {
            m.push(Mark { a: p.extend(0.0).into(), b: [0.0, 0.0, 0.0, 3.0], c: [0.95, 0.96, 1.0, *a], d: [off[0], off[1], i as f32, wide[i].min(w as f32)] });
        }
        self.marks = m;
    }
    // head, neck, shoulders, back and upper arms as round bodies, as thick as this person is
    fn bodies(&self) -> Vec<(usize, Vec3, Vec3, f32)> {
        let (d, r) = (&self.d, &self.rest);
        let j = |n: &str| r.j[d.bone(n)];
        let l = [
            ("upperarm01.L", j("upperarm01.L"), j("lowerarm01.L")),
            ("upperarm01.R", j("upperarm01.R"), j("lowerarm01.R")),
            ("lowerarm01.L", j("lowerarm01.L"), j("wrist.L")),
            ("lowerarm01.R", j("lowerarm01.R"), j("wrist.R")),
        ];
        let mut q: Vec<f32> = Vec::with_capacity(512);
        l.into_iter().map(|(n, a, b)| {
            let ab = b - a;
            let inv_ab2 = 1.0 / ab.length_squared().max(1e-12);
            q.clear();
            for p in &r.p[..d.nb] {
                let t = (*p - a).dot(ab) * inv_ab2;
                if (-0.1..1.1).contains(&t) {
                    let o2 = p.distance_squared(a + ab * t);
                    if o2 < 0.04 {
                        q.push(o2.sqrt());
                    }
                }
            }
            let k = q.len() / 4; // most of the skin is farther out than this
            let w = if q.is_empty() { 0.04 } else { *q.select_nth_unstable_by(k, |a, b| a.total_cmp(b)).1 };
            (d.bone(n), a, b, w)
        }).collect()
    }
    // how far the skin of the head is from its middle, in 24 x 24 directions; 0 where there is none (the neck)
    fn skull_map(&self) -> (Vec3, Vec<f32>) {
        let (r, hd) = (&self.rest, self.d.bone("head"));
        let j = r.j[hd];
        let mut pts: Vec<Vec3> = Vec::new();
        let (mut c_sum, mut c_cnt) = (Vec3::ZERO, 0u32);
        for (p, &h) in r.p[..self.d.nb].iter().zip(&self.hang) {
            if h == hd && p.y > j.y - 0.03 {
                pts.push(*p);
                if p.y > j.y {
                    c_sum += *p;
                    c_cnt += 1;
                }
            }
        }
        let c = c_sum / c_cnt.max(1) as f32;
        let (mut sum, mut all) = ([0.0f32; 576], [0.0f32; 576]);
        for p in pts {
            let l = p.distance(c);
            let d = (p - c) / l;
            let mut o = Vec2::new(d.x, d.z) / (d.x.abs() + d.y.abs() + d.z.abs());
            if d.y < 0.0 {
                let s = |v: f32| if v >= 0.0 { 1.0 } else { -1.0 };
                o = Vec2::new((1.0 - o.y.abs()) * s(o.x), (1.0 - o.x.abs()) * s(o.y));
            }
            let g = (o * 0.5 + 0.5) * 24.0 - 0.5;
            for y in (g.y - 1.6).ceil().max(0.0) as usize..=(g.y + 1.6).floor().clamp(0.0, 23.0) as usize {
                for x in (g.x - 1.6).ceil().max(0.0) as usize..=(g.x + 1.6).floor().clamp(0.0, 23.0) as usize {
                    // the outermost skin counts, not the inside of the mouth
                    let w = (l * 120.0 - 1.6 * g.distance_squared(Vec2::new(x as f32, y as f32))).exp();
                    sum[y * 24 + x] += w * l;
                    all[y * 24 + x] += w;
                }
            }
        }
        (c - j, sum.iter().zip(&all).map(|(s, a)| if *a > 0.0 { s / a } else { 0.0 }).collect())
    }
    pub fn caps(&self) -> impl Iterator<Item = (Vec3, Vec3, f32)> + '_ {
        self.round.iter().map(|(b, p, q, r)| {
            let at = |v: Vec3| self.pose.t[*b] + self.pose.r[*b] * (v - self.rest.j[*b]);
            (at(*p), at(*q), *r)
        })
    }
    pub fn breeze(&self) -> Vec3 {
        let t = self.clock;
        let gust = 0.55 + 0.45 * (t * 0.53).sin() * (t * 0.31 + 1.7).sin() + 0.25 * (t * 1.9).sin();
        Vec3::new((t * 0.23).sin(), 0.1, 0.5 + 0.5 * (t * 0.17).cos()) * gust * self.c.breeze * 14.0
    }
    fn looks(&mut self, st: &Studio) {
        self.looks_target(st, None);
    }
    fn looks_target(&mut self, st: &Studio, cg: Option<&crate::studio::CharGpu>) {
        let l = &self.lists;
        let want = |f: usize| (f, self.d.fits[f].tex.clone());
        let fixed = |k: &str| self.d.fits.iter().position(|f| f.kind == k).unwrap();
        let w = vec![
            (fixed("eyes"), l.eyes[self.c.eyes % l.eyes.len()].clone()),
            want(fixed("teeth")),
            want(l.brows[self.c.brows % l.brows.len()]),
            want(l.lashes[self.c.lashes % l.lashes.len()]),
        ];
        let skin = l.skins[self.c.skin % l.skins.len()].clone();
        let mut keep: Vec<String> = w.iter().map(|x| x.1.clone()).collect();
        keep.push(skin.clone());
        self.pics.retain(|p| keep.contains(&p.0));
        for k in &keep {
            if !self.pics.iter().any(|p| p.0 == *k) {
                self.pics.push((k.clone(), st.picture(k)));
            }
        }
        let find = |n: &str| self.pics.iter().position(|p| p.0 == n).unwrap();
        self.worn = w.iter().map(|x| (x.0, find(&x.1))).collect();
        self.skin = find(&skin);
        self.hairs.retain(|h| h.fit == usize::MAX || w.iter().any(|x| x.0 == h.fit));
        self.cut = None;
        self.hairdo_target(st, cg);
        for &(f, _) in &self.worn {
            if matches!(self.d.fits[f].kind.as_str(), "eyebrows" | "eyelashes") && !self.hairs.iter().any(|h| h.fit == f) {
                let done = self.grown.as_mut().and_then(|g| { let i = g.fits.iter().position(|x| x.0 == f)?; Some(g.fits.swap_remove(i).1) });
                let h = match (cg, done) {
                    (Some(c), Some(s)) => st.hairs_from(&self.d, f, s, &c.fit_vb),
                    (Some(c), None) => st.hairs_for(&self.d, f, &self.rest.fit, c),
                    _ => st.hairs(&self.d, f, &self.rest.fit),
                };
                self.hairs.push(h);
            }
        }
    }
    fn go(&mut self, kind: usize) {
        if kind != self.kind {
            self.from = self.kind;
            self.kind = kind;
            self.blend = 0.0;
        }
    }
    pub fn step_pre_phys(&mut self, dt: f32) {
        if let Some((_, k)) = &mut self.was {
            *k += dt / 0.8;
            if *k >= 1.0 {
                self.was = None;
            }
            self.reshape();
        }
        self.clock += dt;
        if let Some(w) = self.steer {
            self.steer = Some(act::wish(self, w));
        }
        self.gone = (self.gone + self.going.length() * dt) % 4000.0;
        self.tick.set((self.tick.get() + dt).min(0.1));
        self.blend = (self.blend + dt / 0.45).min(1.0);
        // recorded movement lives on from step to step, the rest comes from the clock
        let mut live = None;
        let from = if self.blend < 1.0 { self.from } else { self.kind };
        if let (Some(b), Some(m), true) = (&self.bank, &mut self.mover, self.steer.is_some() || human::recorded(self.kind) || human::recorded(from)) {
            let k = if human::recorded(self.kind) { self.kind } else { from };
            // on the spot: the floor runs instead of the person
            let w = self.steer.unwrap_or(Want { go: if k == 0 { Vec2::ZERO } else { Vec2::Y }, face: Some(0.0), gait: [1, 0, 1, 1, 1, 1, 2][k], exact: true });
            m.pin = if self.steer.is_some() { None } else { Some(self.place) };
            live = Some(self.rig.steer(&self.d, &self.rest, b, m, &w, self.clock, self.wide, dt));
            let at = m.place();
            // A pinned preview still runs through the air at the recorded speed.
            let go = if m.pin.is_some() { m.velocity() } else { (at - self.place) / dt.max(1e-4) };
            self.going = Vec3::new(go.x, 0.0, go.y).clamp_length_max(9.0);
            self.place = at;
        } else {
            self.going *= (-dt * 12.0).exp();
        }
        let here = Vec3::new(self.place.x, 0.0, self.place.y);
        let use_live = |k: usize| live.is_some() && (self.steer.is_some() || human::recorded(k));
        if self.blend < 1.0 {
            let do_blend = live.as_ref().is_none_or(|_| self.steer.is_none() && !(human::recorded(self.kind) && human::recorded(self.from)));
            let pose = |k: usize, live: &Option<human::Pose>| match live {
                Some(p) if self.steer.is_some() || human::recorded(k) => human::Pose { r: p.r.clone(), t: p.t.clone(), blink: p.blink },
                _ => {
                    let mut p = self.rig.pose(&self.d, &self.rest, k, self.clock, self.wide);
                    p.t.iter_mut().for_each(|t| *t += here);
                    p
                }
            };
            self.pose = if use_live(self.kind) {
                // When do_blend is true, use_live(self.from) is guaranteed false so live can be moved without cloning.
                live.take().unwrap()
            } else {
                pose(self.kind, &live)
            };
            if do_blend {
                let a = pose(self.from, &live);
                let k = self.blend * self.blend * (3.0 - 2.0 * self.blend);
                self.pose.blink = a.blink + (self.pose.blink - a.blink) * k;
                for i in 0..a.r.len() {
                    self.pose.r[i] = a.r[i].slerp(self.pose.r[i], k);
                    self.pose.t[i] = a.t[i].lerp(self.pose.t[i], k);
                }
            }
        } else if use_live(self.kind) {
            self.pose = live.unwrap();
        } else {
            let mut p = self.rig.pose(&self.d, &self.rest, self.kind, self.clock, self.wide);
            p.t.iter_mut().for_each(|t| *t += here);
            self.pose = p;
        }
        act::step(self, dt);
        bags::step(self, dt);
    }
    pub fn step_post_phys(&mut self, dt: f32) {
        self.close_hand();
        self.d.skin(&self.rest, &self.pose, &mut self.body);
        let round = self.touches();
        if self.soft_on {
            if let Some(soft) = &mut self.soft {
                soft.step(&self.d, &self.rest, &self.pose, &round, &mut self.body, dt);
            }
        }
        cloth::step(self, dt);
        bags::hang(self, dt);
        if self.c.hair > 0 && self.c.style.falls() {
            let mut rind = self.rind.take().unwrap_or_else(|| rind::Rind::new(&self.d, &self.rest));
            rind.make(&self.rest, &self.pose, &self.body, &self.cloth);
            self.rind = Some(rind);
        }
    }
    // what their flesh can meet besides themselves: the chair or the bed they are on, or the ground
    pub(super) fn touches(&self) -> human::touch::Around {
        let block = self.settle.filter(|q| q.k > 0.3).map(|q| {
            let at = crate::world::to_local2(q.at);
            let half = if q.lie { (q.edge.0 - q.at).length() as f32 + 0.17 } else { 0.22 };
            human::touch::Block { at: Vec3::new(at.x, self.floor + q.high, at.y), way: Vec3::new(q.way.sin(), 0.0, q.way.cos()), span: if q.lie { (-0.95, 0.95) } else { (-0.20, 0.25) }, half }
        });
        // (the ground only counts for who kneels or lies: it slopes as it does under their hips)
        let hips = self.pose.t[self.d.bone("root")];
        let ground = (block.is_none() && hips.y - self.floor < 0.55 * self.rest.j[self.d.bone("root")].y).then(|| {
            let at = |x: f32, z: f32| {
                let p = Vec2::new(hips.x + x, hips.z + z);
                Vec3::new(p.x, self.stage.ground(p, hips.y, 0.3), p.y)
            };
            let up = (at(0.0, 0.35) - at(0.0, -0.35)).cross(at(0.35, 0.0) - at(-0.35, 0.0)).normalize_or(Vec3::Y);
            (at(0.0, 0.0), if up.y > 0.7 { up } else { Vec3::Y })
        });
        human::touch::Around { block, ground, gap: if self.cloth.pieces.is_empty() { 0.0 } else { 0.005 } }
    }
    // The same for one of many: no soft tissue, and of the clothes only what hangs moves by itself.
    pub fn step_post_phys_crowd(&mut self, dt: f32) {
        self.close_hand();
        self.d.skin(&self.rest, &self.pose, &mut self.body);
        cloth::step_fast(self, dt);
    }
    fn step(&mut self, dt: f32) {
        self.step_pre_phys(dt);
        stage::live(self, dt);
        self.step_post_phys(dt);
    }
    fn rnd(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.0
    }
    fn random(&mut self) {
        self.random_as(None);
    }
    fn random_as(&mut self, who: Option<Looks>) {
        let mut r = self.d.recipe();
        r.m[0] = (self.rnd() > 0.5) as i32 as f32;
        r.m[1] = 25.0 + 50.0 * self.rnd() * self.rnd();
        if let Some(w) = who {
            (r.m[0], r.m[1]) = (!w.woman as i32 as f32, w.age.clamp(20.0, 80.0));
        }
        for k in [2, 3, 4, 9] {
            let bell = (self.rnd() + self.rnd() + self.rnd()) / 3.0;
            // heights of real adults: +-7 cm around the middle of their sex
            r.m[k] = if k == 4 { 0.5 + (bell - 0.5) * 0.68 } else { (bell * 1.5 - 0.25).clamp(0.0, 1.0) };
            if k == 3 && self.rnd() < 0.25 {
                r.m[k] += self.rnd() * 0.6;
            }
        }
        r.m[5] = 0.4 + 0.5 * self.rnd();
        r.m[10] = 0.3 + 0.5 * self.rnd();
        let race = (self.rnd() * 3.0) as usize;
        let race = who.map_or(race, |w| w.kin as usize % 3);
        for k in 0..3 {
            r.m[6 + k] = if k == race { 1.0 } else { 0.3 * self.rnd() * self.rnd() };
        }
        for i in 0..self.d.sliders.len() {
            let s = &self.d.sliders[i];
            let (group, both) = (s.group.as_str(), !s.neg.is_empty());
            // measured on real people: everything that belongs together changes together. These make the person, with age, weight and
            // origin they give the spread of real adults (creator people)
            if let "scan_face" | "scan_body" = group {
                let sum: f32 = (0..6).map(|_| self.rnd()).sum();
                r.s[i] = ((sum - 3.0) * 2f32.sqrt()).clamp(-2.2, 2.2) / human::SPREAD * 0.85; // a bell of spread 0.85
                continue;
            }
            // the drawn sliders know nothing of each other: they only add a little
            let k = match group.split(" · ").next().unwrap() {
                "Teeth" => 0.4,
                "Face" | "Proportions" | "Chest shape" | "Glutes" => 0.2,
                "Sculpt" | "Back & shoulders" => 0.15,
                "Torso" | "Leg" | "Arm" => 0.07,
                _ => 0.0, // body measurements move all the others with them; hands and feet are left alone
            };
            if k > 0.0 && self.rnd() < 0.45 {
                let v = (self.rnd() + self.rnd() - 1.0) * k;
                r.s[i] = if both { v } else { v.max(0.0) };
            }
        }
        self.c.base = r;
        self.c.own = Default::default();
        let b = self.skin_best();
        self.c.skin = b[(self.rnd() * b.len() as f32) as usize % b.len()];
        // brown is the commonest nearly everywhere; the light colours come with fair skin
        let light = race == 2 && self.rnd() < 0.55;
        let (dark, fair): (Vec<usize>, Vec<usize>) = (0..self.lists.eyes.len()).partition(|&i| self.lists.eyes[i].contains("brown") || self.lists.eyes[i].contains("hazel") && race == 2);
        let from = if light && !fair.is_empty() || dark.is_empty() { &fair } else { &dark };
        let k = (self.rnd() * from.len() as f32) as usize;
        self.c.eyes = from.get(k).copied().unwrap_or(0);
        self.c.brows = (self.rnd() * self.lists.brows.len() as f32) as usize;
        let cut = 1 + (self.rnd() * groom::STYLES.len() as f32) as usize;
        self.c.wear(cut);
        self.c.dye = [0.0; 3];
        self.c.hair_dark = if race == 2 { self.rnd() } else { 0.75 + 0.25 * self.rnd() };
        self.c.hair_red = self.rnd() * 0.5;
        self.c.hair_grey = ((self.c.base.m[1] - 42.0) / 30.0 + self.rnd() * 0.4 - 0.2).clamp(0.0, 1.0);
        self.c.tone = (self.rnd() - 0.5) * 0.4;
    }
    // every part from somebody else
    fn mix_parts(&mut self) {
        let mut me = self.c.clone();
        for k in 0..6 {
            self.random();
            let mut r = self.c.base.clone();
            r.m[0] = me.base.m[0];
            me.own[k] = Some(r);
        }
        self.c = me;
    }
    // a person as text: one value per line; a part of its own is written as "legs.weight 0.8"
    pub fn text(&self) -> String {
        let mut o = format!("# a treeworld person\nbody_points {}\n", self.d.nb);
        let mut put = |pre: &str, r: &Recipe| {
            for (k, m) in MACROS.iter().enumerate() {
                o += &format!("{}{} {}\n", pre, m.0.replace(' ', "_"), r.m[k]);
            }
            // a part starts as a copy of the whole body when it is read back: only what differs from that is written
            for ((s, v), was) in self.d.sliders.iter().zip(&r.s).zip(&self.c.base.s) {
                if if pre.is_empty() { *v != 0.0 } else { v != was } {
                    o += &format!("{}{} {}\n", pre, s.key(), v);
                }
            }
        };
        let dents = |pre: &str, r: &Recipe| r.dents.iter().map(|d| format!("{}dent {};{};{};{};{};{}\n", pre, d.v, d.by.x, d.by.y, d.by.z, d.reach, d.even as u8)).collect::<String>();
        put("", &self.c.base);
        for (k, r) in self.c.own.iter().enumerate() {
            if let Some(r) = r {
                put(&format!("{}.", PARTS[k]), r);
            }
        }
        o += &dents("", &self.c.base);
        for (k, r) in self.c.own.iter().enumerate() {
            o += &r.as_ref().map_or(String::new(), |r| dents(&format!("{}.", PARTS[k]), r));
        }
        let c = &self.c;
        o += &format!("look_skin_name {}\n", self.lists.skins[c.skin % self.lists.skins.len()]);
        let look = [("tone", c.tone), ("eyes", c.eyes as f32), ("brows", c.brows as f32), ("lashes", c.lashes as f32), ("hair_dark", c.hair_dark), ("hair_red", c.hair_red), ("hair_grey", c.hair_grey), ("smile", c.smile)];
        for (n, v) in look {
            o += &format!("look_{} {}\n", n, v);
        }
        for (name, v) in DETAIL.iter().zip(c.detail) {
            o += &format!("detail.{} {}\n", name.replace(' ', "_"), v);
        }
        o += &format!("stat_strength {}\nstat_left_handed {}\n", c.traits.strength, c.traits.left as u8);
        o += &self.hair_text();
        o += &self.cloth.text();
        for (k, n) in SOFT.iter().enumerate() {
            o += &format!("soft_{} {}\n", n.replace(' ', "_"), c.soft[k]);
        }
        o
    }
    fn hair_text(&self) -> String {
        let c = &self.c;
        let mut s = c.style;
        let mut o = format!("look_hair {}\nhair.flow {}\n", c.hair, groom::WAYS.iter().position(|w| w.1 == s.way).unwrap());
        for (i, n) in KNOB_NAMES().enumerate() {
            o += &format!("hair.{} {}\n", n, s.knob(i));
        }
        for (n, v) in DYES.iter().zip(c.dye) {
            o += &format!("hair.{} {}\n", n.replace(' ', "_"), v);
        }
        o += &format!("hair.gravity {}\nlook_hair_hold {}\nlook_breeze {}\n",c.hair_gravity,c.hold,c.breeze);
        for (name, v) in FIBER.iter().zip(c.fiber) {
            o += &format!("hair.{} {}\n", name.replace(' ', "_"), v);
        }
        for d in &c.dabs {
            o += &format!("hair.dab {};{};{};{};{};{};{};{};{};{}\n", d.tool, d.even as u8, d.at.x, d.at.y, d.at.z, d.by.x, d.by.y, d.by.z, d.r, d.force);
        }
        o
    }
    fn hair_read(&mut self, n: &str, v: &str) {
        let c = &mut self.c;
        if n == "dab" {
            let q: Vec<f32> = v.split(';').filter_map(|x| x.trim().parse().ok()).filter(|x: &f32| x.is_finite()).collect();
            if q.len() == 10 && q[8] > 0.002 {
                c.dabs.push(groom::Dab { tool: q[0] as u8, even: q[1] > 0.5, at: Vec3::new(q[2], q[3], q[4]), by: Vec3::new(q[5], q[6], q[7]).clamp_length_max(0.2), r: q[8].min(0.3), force: q[9].clamp(0.0, 1.0) });
            }
            return;
        }
        let Ok(v) = v.trim().parse::<f32>() else { return };
        if !v.is_finite() { return; }
        if n=="gravity" {
            c.hair_gravity=v.clamp(0.0,1.0);
        } else if let Some(i) = FIBER.iter().position(|s| s.replace(' ', "_") == n) {
            c.fiber[i] = v.clamp(0.0, 1.0);
        } else if n == "flow" {
            c.style.way = groom::WAYS[(v as usize).min(groom::WAYS.len() - 1)].1;
        } else if let Some(i) = KNOB_NAMES().position(|k| k == n) {
            let (lo, hi) = groom::KNOBS.get(i).map_or(groom::LOOSE, |k| (k.lo, k.hi));
            *c.style.knob(i) = v.clamp(lo, hi);
        } else if let Some(i) = DYES.iter().position(|d| d.replace(' ', "_") == n) {
            c.dye[i] = v.clamp(-1.0, 1.0);
        }
    }
    fn read(&mut self, t: &str) {
        let mut skin = false;
        // dents are kept by the number of a point: those of people made on another body would sit anywhere
        let same = t.lines().any(|l| l.trim().strip_prefix("body_points ").is_some_and(|n| n.trim().parse() == Ok(self.d.nb)));
        for l in t.split(['\n', ',']) {
            let Some((n, v)) = l.trim().split_once([' ', '=']) else { continue };
            if let Some(n) = n.strip_prefix("cloth.") {
                self.cloth.read(n, v);
                continue;
            }
            if let Some(n) = n.strip_prefix("hair.") {
                self.hair_read(n, v);
                continue;
            }
            if let Some(pre) = n.strip_suffix("dent") {
                let q: Vec<f32> = v.split(';').filter_map(|x| x.trim().parse().ok()).collect();
                if same && q.len() == 6 && (q[0] as usize) < self.d.nb {
                    let b = self.c.base.clone();
                    let r = match PARTS.iter().position(|p| pre.strip_suffix('.') == Some(*p)) { Some(k) => self.c.own[k].get_or_insert(b), None => &mut self.c.base };
                    let d = human::Dent { v: q[0] as usize, by: Vec3::new(q[1], q[2], q[3]), reach: q[4].clamp(0.005, 0.4), even: q[5] > 0.5 };
                    // a part begins as a copy of the body, and the body's own dents are written first
                    if !r.dents.contains(&d) {
                        r.dents.push(d);
                    }
                }
                continue;
            }
            if n == "look_skin_name" {
                if let Some(i) = self.lists.skins.iter().position(|s| *s == v.trim()) {
                    self.c.skin = i;
                    skin = true;
                }
                continue;
            }
            let Ok(v) = v.trim().parse::<f32>() else { continue };
            if !v.is_finite() { continue; }
            let c = &mut self.c;
            if let Some(name) = n.strip_prefix("detail.") {
                if let Some(i) = DETAIL.iter().position(|s| s.replace(' ', "_") == name) {
                    c.detail[i] = v.clamp(0.0, 1.0);
                }
                continue;
            }
            match n {
                "stat_strength" => c.traits.strength = v.clamp(1.0, 10.0),
                "stat_left_handed" => c.traits.left = v > 0.5,
                // a number counted the old skins: with the new ones the nearest is taken
                "look_skin" => {
                    if self.lists.skins.first().is_some_and(|s| s.starts_with("skin_")) {
                        c.skin = v as usize;
                        skin = true;
                    }
                }
                "look_tone" => c.tone = v,
                "look_eyes" => c.eyes = v as usize,
                "look_brows" => c.brows = v as usize,
                "look_lashes" => c.lashes = v as usize,
                "look_hair" => c.wear(v as usize),
                "look_hair_dark" => c.hair_dark = v,
                "look_hair_red" => c.hair_red = v,
                "look_hair_grey" => c.hair_grey = v,
                "look_smile" => c.smile = v,
                "look_hair_hold" => c.hold = v.clamp(0.0, 1.0),
                "look_breeze" => c.breeze = v.clamp(0.0, 1.0),
                _ => {
                    if let Some(k) = n.strip_prefix("soft_").and_then(|n| SOFT.iter().position(|s| s.replace(' ', "_") == n)) {
                        c.soft[k] = v;
                        continue;
                    }
                    let (part, n) = match n.split_once('.') {
                        Some((p, n)) => (PARTS.iter().position(|q| *q == p), n),
                        None => (None, n),
                    };
                    let r = match part {
                        Some(p) => {
                            let b = c.base.clone();
                            c.own[p].get_or_insert(b)
                        }
                        None => &mut c.base,
                    };
                    if let Some(k) = MACROS.iter().position(|m| m.0.replace(' ', "_") == n) {
                        r.m[k] = v.clamp(MACROS[k].1, MACROS[k].2);
                    } else if n.contains('/') {
                        if let Some(k) = self.d.sliders.iter().position(|q| q.key() == n) {
                            r.s[k] = v.clamp(-1.0, 1.0);
                        }
                    }
                }
            }
        }
        if !skin {
            self.skin_for();
        }
    }

    // ---------------------------------------------------------------- playable character inside the endless forest world
    pub fn new_world(gpu: crate::Gpu, rw: u32, rh: u32, person: Option<String>) -> Option<(Scene, Studio)> {
        if !std::path::Path::new(&format!("{}body.bin", DIR)).exists() {
            return None;
        }
        let t0 = Instant::now();
        let d = std::sync::Arc::new(Data::load(&format!("{}body.bin", DIR)));
        let st = Studio::new_with_gpu(gpu, &d, rw, rh, true);
        let mut s = Scene::new(d, &st);
        if let Some(t) = person.or_else(|| std::fs::read_to_string("characters/last.txt").ok()) {
            s.read(&t);
        }
        if s.cloth.worn.iter().all(Option::is_none) {
            s.cloth.read("top", "shirt");
            s.cloth.read("bottom", "trousers");
        }
        s.reshape();
        s.looks(&st);
        s.stage.enter_world();
        s.soft_on = true;
        println!("player ready in {:.2} s: {} cage verts -> {} refined, {} cloth pieces", t0.elapsed().as_secs_f32(), s.d.nb, st.refined.0, s.cloth.worn.iter().filter(|w| w.is_some()).count());
        Some((s, st))
    }

    // Spawn a lightweight randomized crowd NPC sharing immutable Data, Rig, Bank, and Tailor with the player.
    // Allocates ZERO per-NPC GPU buffers (no CharGpu, no GPU Hairs, no Soft, no skull_map, no Piece::new) until promoted to a Hero Slot!
    pub fn new_random_npc_crowd(template: &mut Scene, st: &Studio, seed: u32) -> Scene {
        let mut s = Scene::from_stock(&template.stock(), seed, None);
        s.finish(st);
        s
    }
    pub fn stock(&mut self) -> Stock {
        let tailor = self.cloth.tailor_shared(&self.d, &self.c);
        Stock { d: self.d.clone(), rig: self.rig.clone(), bank: self.bank.clone(), tailor, hang: self.hang.clone(), lists: self.lists.clone(), ball: self.ball.clone(), cornea: self.cornea.clone() }
    }
    // the picture their skin needs
    pub fn skin_file(&self) -> &str {
        &self.lists.skins[self.c.skin % self.lists.skins.len()]
    }
    // what only the thread that draws can do: ONLY the skin texture (instant HashMap hit in Studio::picture)
    pub fn finish(&mut self, st: &Studio) {
        let name = self.skin_file().to_string();
        let pic = st.picture(&name);
        self.pics.push((name, pic));
        self.skin = 0;
    }
    pub fn from_stock(template: &Stock, seed: u32, who: Option<Looks>) -> Scene {
        let d = std::sync::Arc::clone(&template.d);
        let rig = std::sync::Arc::clone(&template.rig);
        let bank = template.bank.as_ref().map(std::sync::Arc::clone);
        let shared_tailor = template.tailor.clone();
        let c = Person {
            base: d.recipe(),
            own: Default::default(),
            skin: 0,
            tone: 0.0,
            detail: DETAIL_DEFAULT,
            fiber: FIBER_DEFAULT,
            hair_gravity: 0.5,
            eyes: 2,
            brows: 0,
            lashes: 0,
            hair: 14,
            hair_dark: 0.45,
            hair_red: 0.25,
            hair_grey: 0.0,
            soft: [1.0; 6],
            smile: 0.18,
            hold: 0.5,
            breeze: 0.15,
            style: groom::STYLES[13],
            dabs: vec![],
            dye: [0.0; 3],
            traits: Default::default(),
        };
        let mover = bank.as_deref().map(Mover::new);
        let mut s = Scene {
            d,
            rig,
            c,
            rest: human::Rest::empty(),
            hang: template.hang.clone(),
            soft: None,
            pose: human::Pose { r: vec![glam::Quat::IDENTITY; template.d.bones.len()], t: vec![Vec3::ZERO; template.d.bones.len()], blink: 0.0 },
            body: vec![],
            kind: 0,
            from: 0,
            blend: 1.0,
            clock: 0.0,
            wide: 0.0,
            lists: template.lists.clone(),
            worn: vec![],
            pics: vec![],
            hairs: vec![],
            skin: 0,
            ball: template.ball.clone(),
            cornea: template.cornea.clone(),
            shift: 0.0,
            seed: seed.max(1),
            soft_on: true,
            pick: glam::Vec4::ZERO,
            reach: 0.0,
            marks: vec![],
            show: [true, false, false, false, false, false],
            handles: vec![],
            tapes: vec![],
            edges: vec![],
            made: 1,
            said: (0, 0, vec![]),
            said_wide: vec![],
            still: false,
            hunger: Default::default(),
            bags: Default::default(),
            extra: vec![],
            scalp: vec![],
            cut: None,
            planted: 0,
            tick: Default::default(),
            round: vec![],
            rind: None,
            borne: Default::default(),
            was: None,
            cloth: Default::default(),
            bank,
            mover,
            steer: None,
            stage: Default::default(),
            act: Default::default(),
            place: Vec2::ZERO,
            floor: 0.0,
            going: Vec3::ZERO,
            gone: 0.0,
            led: Default::default(),
            skull: (Vec3::ZERO, vec![0.0; 576]),
            imp_hair: vec![],
            imp_hair_ready: false,
            imp_cloth: vec![],
            shoes: None,
            shod: vec![],
            grown: None,
            handed: 0.0,
            hero_ready: false,
            settle: None,
            sits: false,
        };
        s.cloth.set_tailor(shared_tailor);
        // Mix seed a few times so sequential spawns diverge completely
        for _ in 0..5 {
            let _ = s.rnd();
        }
        s.random_as(who);
        // Randomize eyelashes and jitter hair style knobs (as in Creator's "Surprise Me"), capping strand amount (knob 20) for smooth crowd FPS
        if !s.lists.lashes.is_empty() {
            s.c.lashes = (s.rnd() * s.lists.lashes.len() as f32) as usize % s.lists.lashes.len();
        }
        for k in [0, 1, 2, 3, 8, 9, 10, 13, 15, 17, 18] {
            let f = 0.78 + 0.44 * s.rnd();
            let v = s.c.style.knob(k);
            *v = (*v * f).clamp(groom::KNOBS[k].lo, groom::KNOBS[k].hi);
        }
        let thick_scale = 0.24 + 0.14 * s.rnd();
        let thick = s.c.style.knob(20);
        *thick = (*thick * thick_scale).clamp(0.18, 0.30);
        s.c.smile = 0.05 + 0.28 * s.rnd();
        s.dress_random();
        s.shoes = Some(s.shoes_for(&cloth_dress::Wearer::plain(s.c.base.m[0] < 0.5, s.c.base.m[1])));

        // Build exact randomized rest mesh ONCE + instant (~0.08 ms) impostor clothing vertex map
        s.rest = s.d.rest(&s.c);
        s.put_shoes_on();
        s.put_hat_on(&cloth_dress::Wearer::plain(s.c.base.m[0] < 0.5, s.c.base.m[1]));
        s.put_extras_on(&cloth_dress::Wearer::plain(s.c.base.m[0] < 0.5, s.c.base.m[1]));
        let b = &s.c.base.m;
        s.wide = ((b[3] - 0.5) * 2.0).clamp(0.0, 2.4) * 0.6 + b[2].max(0.5) * 0.3 - 0.15;
        s.made += 1;
        s.clothes_for_pictures();

        // (impostor hair guides build lazily on first bake!)
        if s.c.hair > 0 {
            s.scalp = groom::scalp(&s.d, &s.c.style, &s.rest, &s.c.dabs);
        }
        s.stage.enter_world();
        s.soft_on = true;
        s
    }

    // Lazily generate lightweight head-local hair guides on the NPC's first impostor bake (~0.4 ms, time-sliced).
    pub fn ensure_imp_hair(&mut self) {
        if self.imp_hair_ready {
            return;
        }
        self.imp_hair_ready = true;
        if self.c.hair > 0 {
            let head_rest = self.rest.j[self.d.bone("head")];
            self.imp_hair = groom::impostor_guides(&self.d, &self.rest, head_rest, &self.c.style);
        }
    }

    // Fast world placement for crowd NPCs: initializes Mover + Rig pose + scale without running full cloth/soft simulation.
    pub fn place_world_crowd(&mut self, at: Vec2, yaw: f32) {
        self.place_crowd_on(at, yaw, crate::world::terrain_h(at.x, at.y));
    }
    // the same on the floor of a house
    pub fn place_crowd_on(&mut self, at: Vec2, yaw: f32, y: f32) {
        self.place = at;
        self.floor = y;
        self.going = Vec3::ZERO;
        self.act.reset_at(y, at);
        if let Some(m) = &mut self.mover {
            m.put(at, yaw, Vec2::ZERO);
            if let Some(b) = &self.bank {
                m.stand(b);
            }
        }
        self.stage.clear_body();
        self.stage.trunks_dirty = true;
        self.stage.debris_dirty = true;
        self.steer = Some(Want { go: Vec2::ZERO, face: Some(yaw), gait: 1, exact: false });
        if let (Some(b), Some(m)) = (&self.bank, &mut self.mover) {
            let pose = self.rig.dress_current(&self.d, &self.rest, b, m, self.clock, self.wide);
            self.pose = self.settled(pose);
            for t in &mut self.pose.t {
                t.y += y;
            }
        }
    }
    // so many metres are free before them, should they stop at this moment
    pub fn world_room(&mut self, metres: f32) {
        if let Some(m) = self.mover.as_mut() {
            m.room(metres);
        }
    }
    // turn on the spot until they face that way
    pub fn world_turn(&mut self, way: f32) {
        self.steer = Some(Want { go: Vec2::ZERO, face: Some(way), gait: 0, exact: true });
    }

    // Promote a crowd NPC into a pooled Hero Slot: lazily allocates Soft, hair collision capsules/skull, dynamic cloth, and GPU strand Hairs.
    // The slow part of what somebody needs to be drawn in full, their hair: what it takes to grow it on any thread. The rest is promote_hero
    pub fn growth(&self) -> impl FnOnce() -> Grown + Send + 'static {
        let (d, c, rest) = (std::sync::Arc::clone(&self.d), self.c.clone(), self.rest.clone());
        let l = &self.lists;
        let fits = [l.brows[c.brows % l.brows.len()], l.lashes[c.lashes % l.lashes.len()]];
        let mut pics = vec![l.eyes[c.eyes % l.eyes.len()].clone()];
        pics.extend(d.fits.iter().find(|f| f.kind == "teeth").map(|f| f.tex.clone()));
        pics.extend(fits.iter().map(|f| d.fits[*f].tex.clone()));
        let hide = self.cloth.hides().to_vec();
        let leather = self.leather();
        move || {
            pics.iter().for_each(|p| crate::studio::read_ahead(p));
            let style = (c.hair > 0).then_some(c.style);
            let groom = style.map(|s| groom::Groom::new(&d, s));
            let scalp = style.map_or(vec![], |s| groom::scalp(&d, &s, &rest, &c.dabs));
            let fits: Vec<_> = fits.iter().map(|f| (*f, crate::strands::grow(&d, *f, &rest.fit, &crate::studio::png(&format!("{}{}", DIR, d.fits[*f].tex))))).collect();
            let t = scalp_tint(&c);
            let mut skin: Vec<[f32; 4]> = (0..d.nb).map(|v| [t[0], t[1], t[2], if hide.get(v).copied().unwrap_or(false) { -1.0 } else { scalp.get(v).copied().unwrap_or(0.0) }]).collect();
            leather(&mut skin);
            Grown { groom, scalp: Some(scalp), fine: crate::studio::finer(&skin), fits }
        }
    }
    // The second player: made from what the first one has read already. On any thread; `seated` does what the graphics card has to do with
    pub fn second(stock: &Stock, seed: u32, person: Option<&str>) -> Scene {
        let mut s = Scene::from_stock(stock, seed, None);
        if let Some(t) = person {
            s.read(t);
            s.reshape();
        }
        crate::studio::read_ahead(s.skin_file());
        s.ready_for_hero();
        s.grown = Some(s.growth()());
        s.act.hands.mine = true;
        s
    }
    pub fn seated(&mut self, st: &Studio, cg: &crate::studio::CharGpu) {
        self.finish(st);
        self.promote_hero(st, cg);
    }
    // what they need to be worked out in full, as far as it needs no graphics card: on any thread
    pub fn ready_for_hero(&mut self) {
        if self.soft.is_none() {
            self.soft = Some(Soft::new(&self.d, &self.rest, &self.c));
        }
        if self.round.is_empty() {
            self.round = self.bodies();
            self.skull = self.skull_map();
        }
        if !self.cloth.dressed() {
            self.pose_for_impostor(0.0);
            cloth::step(self, 0.0);
        }
    }
    pub fn promote_hero(&mut self, st: &Studio, cg: &crate::studio::CharGpu) {
        if self.hero_ready {
            return;
        }
        let t0 = std::time::Instant::now();
        let ms = || t0.elapsed().as_secs_f32() * 1000.0;
        self.ready_for_hero();
        let a = ms();
        self.said.1 = u32::MAX;
        self.looks_target(st, Some(cg));
        let b = ms();
        self.pose_for_impostor(0.0);
        cloth::step_fast(self, 0.0);
        self.hero_ready = true;
        self.grown = None;
        if cfg!(test) {
            println!("PROMOTE body {a:.0} ms, looks {:.0}, cloth {:.0}", b - a, ms() - b);
        }
    }

    // Demote a Hero NPC back to an Impostor: immediately frees per-NPC GPU Hairs VRAM while keeping lightweight impostor state.
    pub fn demote_impostor(&mut self) {
        if !self.hero_ready {
            return;
        }
        self.hairs.clear();
        self.cut = None;
        self.hero_ready = false;
    }

    // Ultra-fast (~0.005 ms) per-frame locomotion step for Impostor NPCs: advances Mobility Pro state machine & root position
    // smoothly at 60+ fps without running 160-bone IK, skinning, or cloth physics on unbaked frames.
    pub fn step_crowd_light(&mut self, dt: f32) {
        self.clock += dt;
        self.gone = (self.gone + self.going.length() * dt) % 4000.0;
        let Some(b) = &self.bank else { return };
        let Some(m) = &mut self.mover else { return };
        let w = self.steer.unwrap_or(Want { go: Vec2::ZERO, face: None, gait: 0, exact: false });
        m.pin = None;
        m.step_crowd(b, &w, dt);
        let at = m.place();
        let go = (at - self.place) / dt.max(1e-4);
        self.going = Vec3::new(go.x, 0.0, go.y).clamp_length_max(9.0);
        self.place = at;
        // the ground, or the floor of a house: a step up at most
        let y = if self.settle.is_some() { self.floor } else { crate::towns::top(at, self.floor + 0.32).unwrap_or(f32::MIN).max(crate::world::terrain_h(at.x, at.y)) };
        self.floor = y;
        self.act.reset_at(y, at);
        // Keep root & head transforms synced to live 60 fps position so world_hips()/world_head()/billboard glide smoothly!
        let root_i = self.d.bone("root");
        let head_i = self.d.bone("head");
        let hip_h = (self.rest.j[root_i].y - self.rest.floor).max(0.75);
        let head_h = (self.rest.j[head_i].y - self.rest.floor).max(1.35);
        self.pose.t[root_i] = Vec3::new(at.x, y + hip_h, at.y);
        self.pose.t[head_i] = Vec3::new(at.x, y + head_h, at.y);
        if let Some((hip, head)) = self.settled_at() {
            (self.pose.t[root_i], self.pose.t[head_i]) = (hip + Vec3::Y * y, head + Vec3::Y * y);
        }
    }

    // the bones of somebody who is drawn as a mesh or a picture (npc_lod.rs), seen from the ground they stand on. solid: physics holds them
    pub fn bend_bones(&mut self, solid: bool, out: &mut Vec<[f32; 4]>) {
        let at = Vec3::new(self.place.x, 0.0, self.place.y);
        if solid {
            crate::npc_lod::bones(self, &self.pose, at + Vec3::Y * self.floor, out);
        } else if let (Some(b), Some(m)) = (&self.bank, &mut self.mover) {
            let pose = self.rig.dress_current(&self.d, &self.rest, b, m, self.clock, self.wide);
            let mut pose = self.settled(pose);
            if self.cloth.held.is_some() {
                crate::held::curl(&self.d, &self.rest, &mut pose);
            }
            crate::npc_lod::bones(self, &pose, at, out);
        }
    }

    // Build exact posed body cage on demand right before baking an impostor tile (~0.35 ms, zero Piece::new cost!).
    // dt: they sit or lie near by, and are drawn in full with the time going on; 0 for a picture of them
    pub fn pose_for_impostor(&mut self, dt: f32) {
        if let (Some(b), Some(m)) = (&self.bank, &mut self.mover) {
            let pose = self.rig.dress_current(&self.d, &self.rest, b, m, self.clock, self.wide);
            self.pose = self.settled(pose);
            let gy = self.floor;
            for t in &mut self.pose.t {
                t.y += gy;
            }
        }
        self.close_hand();
        self.d.skin(&self.rest, &self.pose, &mut self.body);
        if !self.cloth.pieces.is_empty() {
            cloth::step_fast(self, dt);
        }
    }

    // the fingers round what is held (held.rs)
    fn close_hand(&mut self) {
        if self.cloth.held.is_some() {
            crate::held::curl(&self.d, &self.rest, &mut self.pose);
        }
    }

    // Hair linear RGB matching human.wgsl for impostor guide-hair ribbons and scalp tint.
    pub fn hair_rgb(&self) -> [f32; 3] {
        let (k, red, grey) = (self.c.hair_dark, self.c.hair_red, self.c.hair_grey);
        [(0.44, 0.10, 0.62, 0.030), (0.67, 0.55, 0.63, 0.008), (1.08, 1.15, 0.65, 0.0)].map(|(m, r, g, warm): (f32, f32, f32, f32)| {
            let c = (-((k * k * 13.0 + k * 2.6 + 0.22) * m + red * 1.25 * 0.40 * r) * 0.95).exp();
            // (the darkest hair is not grey: what comes through it is warm, as the strands of human.wgsl show)
            (c + (g - c) * grey).clamp(0.015 + warm, 0.85)
        })
    }

    pub fn scalp_weights(&self) -> &[f32] {
        &self.scalp
    }

    // Live 60 fps bounding center & radius for impostor billboard rendering and tile baking.
    pub fn impostor_bounds(&self) -> (Vec3, f32) {
        let h = self.rest.height.clamp(1.35, 2.20);
        let center = Vec3::new(self.place.x, self.floor + h * 0.52, self.place.y);
        let center = self.settled_at().map_or(center, |(hip, head)| (hip + head) * 0.5 + Vec3::Y * self.floor);
        let radius = (h * 0.60).max(1.05);
        (center, radius)
    }

    // Dress a character in a full, cohesive randomized outfit using the wardrobe library and procedural garments.
    fn dress_random(&mut self) {
        self.cloth.worn = [None, None, None];
        // 25% chance to pick a curated wardrobe .outfit and tint it uniquely
        if self.rnd() < 0.25 {
            let lib: Vec<_> = cloth::library().into_iter().filter(|p| p.ends_with(".outfit")).collect();
            if !lib.is_empty() {
                let pick = (self.rnd() * lib.len() as f32) as usize % lib.len();
                if self.cloth.load_design(&lib[pick]).is_ok() {
                    for i in 0..self.cloth.worn.len() {
                        let dh = (self.rnd() - 0.5) * 0.25;
                        let dv = (self.rnd() - 0.5) * 0.18;
                        if let Some(g) = &mut self.cloth.worn[i] {
                            g.k[4] = (g.k[4] + dh).rem_euclid(1.0);
                            g.k[5] = (g.k[5] + dv).clamp(0.12, 0.86);
                        }
                    }
                    return;
                }
            }
        }
        let who = cloth_dress::Wearer::plain(self.c.base.m[0] < 0.5, self.c.base.m[1]);
        self.cloth.worn = cloth_dress::outfit(&who, &mut || self.rnd());
    }

    // Dresses somebody for who they are, once more: by trade, means, age and the warmth of the day (cloth_dress.rs). The same
    // person gets the same clothes. What the impostor and the mesh read is made again with it.
    pub fn dress_for(&mut self, who: &cloth_dress::Wearer) {
        let mut s = self.seed ^ 0x00c1_0713;
        self.cloth.worn = cloth_dress::outfit(who, &mut || {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            (s >> 8) as f32 / 16777216.0
        });
        self.shoes = Some(self.shoes_for(who));
        self.rest = self.d.rest(&self.c);
        self.put_shoes_on();
        self.put_hat_on(who);
        self.put_extras_on(who);
        self.imp_hair_ready = false;
        self.made += 1;
        self.said.1 = u32::MAX;
        self.clothes_for_pictures();
    }
    // (dice of its own: the rest of the person stays as it was)
    fn shoes_for(&self, who: &cloth_dress::Wearer) -> cloth_dress::Shoes {
        let mut s = self.seed ^ 0x0051_0e50;
        cloth_dress::shoes(who, &mut || {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            (s >> 8) as f32 / 16777216.0
        })
    }
    // Their feet in the rest mesh become shoes: the body drawn in full, the meshes and the pictures are all bent from it
    fn put_shoes_on(&mut self) {
        self.shod.clear();
        let Some(s) = self.shoes else { return };
        for e in [".L", ".R"] {
            let leg: Vec<usize> = (0..self.d.nb).filter(|v| {
                let n = self.d.bones[self.hang[*v]].name.as_str();
                n.ends_with(e) && ["foot", "toe", "lowerleg"].iter().any(|b| n.starts_with(b))
            }).collect();
            let toe: Vec<usize> = leg.iter().map(|v| self.d.bones[self.hang[*v]].name.strip_prefix("toe").and_then(|n| n[..1].parse().ok()).unwrap_or(0)).collect();
            let (ankle, ball) = (self.rest.j[self.d.bone(&format!("foot{e}"))], self.rest.j[self.d.bone(&format!("toe3-1{e}"))]);
            let (p, n, floor) = (&mut self.rest.p, &mut self.rest.n, self.rest.floor);
            let leather = cloth_dress::last(p, n, &leg, &toe, ankle, ball, floor, s.boot);
            // Its upper edge is one line round the leg, whatever way the mesh of the body runs there: the last points that are leather go
            // onto it, the first that are skin right over it
            let (mut is, mut over) = (vec![0u8; self.d.nb], vec![]);
            leather.iter().for_each(|v| is[*v] = 1);
            for f in &self.d.face {
                let some = f.iter().any(|v| is[*v as usize] == 1 || is[*v as usize] == 2);
                if some && f.iter().any(|v| is[*v as usize] == 0 || is[*v as usize] == 3) {
                    for v in f {
                        is[*v as usize] = match is[*v as usize] { 1 | 2 => 2, _ => { over.push(*v as usize); 3 } };
                    }
                }
            }
            let line = cloth_dress::collar(ankle, floor, s.boot);
            let edge = |q: Vec3| line - 0.10 * (q - ankle).dot(((ball - ankle) * Vec3::new(1.0, 0.0, 1.0)).normalize_or(Vec3::Z));
            for v in leather.iter().copied().filter(|v| is[*v] == 2) {
                p[v].y = edge(p[v]);
            }
            for v in over {
                p[v].y = p[v].y.clamp(edge(p[v]) + 0.0015, edge(p[v]) + 0.004);
            }
            self.shod.extend(leather);
        }
    }
    // A hat for their head as it is (dice of its own). Under it the hair lies flat, so that the strands drawn in full stay inside
    fn put_hat_on(&mut self, who: &cloth_dress::Wearer) {
        let mut s = self.seed ^ 0x0007_a7a5;
        let hat = cloth_dress::hat(who, &mut || {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            (s >> 8) as f32 / 16777216.0
        });
        let hat = hat.map(|h| {
            let head = cloth_dress::HeadSize::of(&self.rest.p[..self.d.nb], self.rest.j[self.d.bone("head")]);
            std::sync::Arc::new(cloth_dress::hat_mesh(&h, head, 28))
        });
        if hat.is_some() {
            // volume, lift at roots, tie height, wave size, curl size, frizz (groom::KNOBS)
            for (k, most) in [(9, 0.004), (10, 0.15), (12, 0.74), (13, 0.004), (15, 0.003), (18, 0.3)] {
                let v = self.c.style.knob(k);
                *v = v.min(most);
            }
        }
        self.cloth.set_hat(hat);
    }
    // apron, belt and neck scarf (dice of their own)
    fn put_extras_on(&mut self, who: &cloth_dress::Wearer) {
        let mut s = self.seed ^ 0x00a9_0211;
        let e = cloth_dress::extras(who, &self.cloth.worn, &mut || {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            (s >> 8) as f32 / 16777216.0
        });
        self.cloth.set_extras(e);
    }
    // what meshes and pictures are coloured by. Trouser legs hang over the boots
    fn clothes_for_pictures(&mut self) {
        self.imp_cloth = self.cloth.impostor_clothes(&self.d);
        let Some(s) = self.shoes else { return };
        for &v in &self.shod {
            if self.imp_cloth[v].1 <= 0.0 {
                self.imp_cloth[v] = (s.colour, 1e-5, 5); // leather
            }
        }
    }
    // the same for the body drawn in full: in the paint over the skin, 2 says leather (human.wgsl)
    fn leather(&self) -> impl Fn(&mut [[f32; 4]]) + Send + 'static {
        let (shoes, shod) = (self.shoes, self.shod.clone());
        move |paint| {
            if let Some(Shoes { colour: [r, g, b], .. }) = shoes {
                shod.iter().for_each(|v| paint[*v] = [r, g, b, 2.0]);
            }
        }
    }

    pub fn place_world(&mut self, at: Vec2, yaw: f32) {
        self.place_world_on(at, yaw, crate::world::terrain_h(at.x, at.y));
    }
    // the same for somebody whose feet were that high: on the floor, the stairs or the bridge that is there, else on the land
    pub fn place_world_high(&mut self, at: Vec2, yaw: f32, high: f32) {
        // (a house has floors only once its rooms are known)
        for (_, k) in crate::inside::near(crate::world::to_abs2(at), 2.0) {
            crate::inside::make(k);
        }
        let land = crate::world::terrain_h(at.x, at.y);
        self.place_world_on(at, yaw, crate::towns::top(at, high + 0.3).map_or(land, |t| t.max(land)));
    }
    // where they are, once more: everything stored as a place begins anew
    pub fn put_back(&mut self) {
        let (at, yaw, high) = (self.place, self.world_facing(), self.act.ground());
        if self.settle.is_some() { self.place_crowd_on(at, yaw, high) } else { self.place_world_high(at, yaw, high) }
    }
    fn place_world_on(&mut self, at: Vec2, yaw: f32, y: f32) {
        self.place = at;
        self.floor = y;
        self.going = Vec3::ZERO;
        self.act.reset_at(y, at);
        if let Some(m) = &mut self.mover {
            m.put(at, yaw, Vec2::ZERO);
            if let Some(b) = &self.bank {
                m.stand(b);
            }
        }
        self.stage.clear_body();
        self.stage.trunks_dirty = true;
        self.stage.debris_dirty = true;
        self.steer = Some(Want { go: Vec2::ZERO, face: Some(yaw), gait: 1, exact: false });
        self.step(0.0);
    }
    // standing about, nothing in the works
    pub fn calm(&self) -> bool {
        self.on_their_feet() && self.going.length() < 0.05 && !self.act.busy() && !self.bags.moving() && !self.bags.digging()
    }
    // Places count from somewhere else now (world.rs): whatever is stored as a place goes along. place_world has to follow
    pub fn recentre(&mut self, by: Vec2) {
        let d = Vec3::new(by.x, 0.0, by.y);
        self.place += by;
        self.pose.t.iter_mut().chain(&mut self.body).for_each(|p| *p += d);
        self.led.set(self.led.get() + d);
        self.stage.recentre(d);
        self.bags.recentre(d);
    }
    pub fn set_world_steer(&mut self, go: Vec2, face: Option<f32>, gait: usize, cam: (Vec3, Vec3)) {
        let go = if self.hunger.dead() { Vec2::ZERO } else { go };
        self.steer = Some(Want { go, face, gait, exact: false });
        self.act.cam = Some(cam);
    }
    pub fn world_runs(&self) -> bool {
        self.on_their_feet() && self.mover.as_ref().is_some_and(|m| m.last_gait() == 2 && m.speed() > 2.6)
    }
    pub fn world_guarding(&self) -> f32 {
        self.mover.as_ref().map_or(0.0, |m| m.guarding())
    }
    // hold the fighting stance
    pub fn world_guard(&mut self, on: bool) {
        self.act.guard = on;
    }
    pub fn step_world(&mut self, dt: f32) {
        self.step(dt);
    }
    // each tells what came of it
    pub fn world_jump(&mut self) -> String {
        act::climb_it(self)
    }
    pub fn world_hop(&mut self) -> String {
        act::hop_it(self)
    }
    pub fn world_crouch(&mut self) -> String {
        act::crouch_it(self)
    }
    // a small scene; why not, if not
    pub fn world_emote(&mut self, idx: usize) -> Result<(), &'static str> {
        act::emote_it(self, idx)
    }
    // true: they collapse; false: they get up again
    pub fn world_death(&mut self, dir: usize) -> Result<bool, &'static str> {
        act::collapse_it(self, dir)
    }
    // not falling, not lying there, not on their way up (body.rs)
    pub fn on_their_feet(&self) -> bool {
        !matches!(self.world_ragdoll_state(), "fall" | "down" | "rise")
    }
    pub fn world_clip_info(&self) -> (String, (usize, usize)) {
        match (&self.bank, &self.mover) {
            (Some(b), Some(m)) => (m.playing(b).0.to_string(), b.mobility_coverage()),
            _ => ("-".to_string(), (0, 0)),
        }
    }
    // what they do at this moment, for tests
    pub fn world_trace(&self) -> Trace {
        let (b, m) = (self.bank.as_ref().unwrap(), self.mover.as_ref().unwrap());
        let yaw = |bone: &str| { let z = self.pose.r[self.d.bone(bone)] * Vec3::Z; z.x.atan2(z.z) };
        Trace { doing: self.act.name(), state: m.state_label(), clip: m.playing(b).0.to_string(), crouch: m.mode() == human::motion::LocoMode::Crouch, body: self.world_ragdoll_state(), facing: m.facing(), going: m.velocity(), chest: yaw("spine01"), head: yaw("head"), down: self.act.feet_down(b, m) }
    }
    pub fn world_yaw(&self) -> f32 {
        self.mover.as_ref().map_or(0.0, |m| m.facing())
    }
    // the same for people to read; directions as the camera sees them, to the right of straight ahead
    pub fn world_anim(&self, cam: f32) -> Option<crate::ui_proto::AnimInfo> {
        let (b, m) = (self.bank.as_ref()?, self.mover.as_ref()?);
        let q = self.world_trace();
        let seen = |yaw: f32| { let d = cam - yaw; d.sin().atan2(d.cos()) };
        let way = |v: Vec2, least: f32| (v.length() > least).then(|| seen(v.x.atan2(v.y)));
        let [sec, of, rate, _] = m.progress(b);
        let off = { let d = m.wants_to_face() - q.facing; d.sin().atan2(d.cos()).to_degrees().abs() };
        Some(crate::ui_proto::AnimInfo {
            doing: if !self.on_their_feet() { q.body } else if q.doing != "-" { q.doing } else { q.state },
            clip: q.clip.strip_prefix("MOB1_").unwrap_or(&q.clip).to_string(),
            computed: self.act.computed(),
            sec,
            of,
            rate,
            speed: m.speed(),
            crouch: q.crouch,
            down: q.down,
            facing: seen(q.facing),
            off,
            moving: way(m.velocity(), 0.15),
            asked: way(self.act.asked(), 0.05),
            ahead: self.act.ahead.as_ref().map(|(h, what)| format!("{:.2} m high, {:.1} m away: {what}", h.high, h.near.max(0.0))).unwrap_or_default(),
        })
    }
    pub fn world_joints(&self) -> Vec<Vec3> {
        ["head", "wrist.L", "wrist.R", "foot.L", "foot.R", "lowerarm01.L", "lowerarm01.R", "lowerleg01.L", "lowerleg01.R"].iter().map(|b| self.pose.t[self.d.bone(b)]).collect()
    }
    // the balls of the feet, and how high they are over the ground there
    pub fn world_soles(&self) -> [(Vec2, f32); 2] {
        ["toe3-1.L", "toe3-1.R"].map(|n| { let p = self.pose.t[self.d.bone(n)]; let at = Vec2::new(p.x, p.z); (at, p.y - self.stage.ground(at, self.act.ground(), 0.5)) })
    }
    pub fn act_ground(&self) -> f32 {
        self.act.ground()
    }
    pub fn world_poke(&mut self, force_n: f32) {
        if let Some(b) = &mut self.stage.body {
            b.poke(force_n);
        }
    }
    pub fn world_shove(&mut self, part: usize, force: Vec3, duration: f32) {
        if let Some(b) = &mut self.stage.body {
            b.shove(part, force, duration);
        }
    }
    pub fn world_flinch(&mut self, dir: Vec3) {
        if let Some(b) = &mut self.stage.body {
            b.flinch(dir);
        }
    }
    pub fn world_shove_mover(&mut self, by: Vec2) {
        if let Some(m) = &mut self.mover {
            m.shove(by);
        }
        self.place += by;
    }
    pub fn world_mass(&self) -> f32 {
        self.stage.body.as_ref().map_or(72.0, |b| b.mass())
    }
    pub fn world_is_puppet(&self) -> bool {
        self.stage.body.as_ref().map_or(true, |b| b.is_puppet())
    }
    pub fn world_facing(&self) -> f32 {
        self.mover.as_ref().map_or(0.0, |m| m.facing())
    }
    pub fn world_hips(&self) -> Vec3 {
        self.pose.t[self.d.bone("root")]
    }
    pub fn world_head(&self) -> Vec3 {
        self.pose.t[self.d.bone("head")]
    }
    pub fn world_ragdoll_state(&self) -> &'static str {
        self.stage.body.as_ref().map_or("off", |b| b.state())
    }
    // Live world-space contact spheres [x, y, z, radius] for interactive grass & soft foliage bending
    pub fn world_touch_spheres(&self) -> [[f32; 4]; 4] {
        let fl = self.pose.t[self.d.bone("foot.L")];
        let fr = self.pose.t[self.d.bone("foot.R")];
        let hip = self.pose.t[self.d.bone("root")];
        let chest = self.pose.t[self.d.bone("spine01")];
        [
            [fl.x, fl.y, fl.z, 0.24],
            [fr.x, fr.y, fr.z, 0.24],
            [hip.x, hip.y, hip.z, 0.40],
            // (or the bag that stands open before them)
            self.bags.open().map_or([chest.x, chest.y, chest.z, 0.38], |p| [p.x, p.y, p.z, 0.36]),
        ]
    }
}
// ---------------------------------------------------------------- the camera that films by itself
// Shots like a portrait film's: seconds, then where each begins and ends: yaw, pitch (degrees), distance and height (in body heights), lens, lamp.
const SHOTS: [(f32, [f32; 7], [f32; 7]); 8] = [
    (7.0, [-35.0, 4.0, 3.1, 0.52, 26.0, 0.3, 20.0], [35.0, 2.0, 2.5, 0.56, 26.0, 0.4, 50.0]),
    (6.0, [28.0, 1.0, 1.25, 0.90, 22.0, 0.8, 55.0], [10.0, 0.0, 0.72, 0.935, 20.0, 1.0, 45.0]),
    (5.0, [80.0, 2.0, 0.85, 0.93, 20.0, 1.0, 120.0], [58.0, 0.0, 0.80, 0.93, 20.0, 1.0, 95.0]),
    (6.0, [-30.0, -9.0, 2.0, 0.35, 30.0, 0.4, -50.0], [10.0, -7.0, 1.9, 0.60, 30.0, 0.4, -20.0]),
    (5.0, [62.0, 6.0, 0.95, 0.46, 22.0, 0.9, 40.0], [38.0, 4.0, 0.95, 0.47, 22.0, 0.9, 60.0]),
    (6.0, [140.0, 5.0, 2.4, 0.60, 26.0, 0.5, 200.0], [215.0, 3.0, 2.2, 0.66, 26.0, 0.5, 170.0]),
    (5.0, [-50.0, 12.0, 1.0, 0.90, 24.0, 0.8, -60.0], [-22.0, 2.0, 0.70, 0.93, 20.0, 1.0, -35.0]),
    (7.0, [0.0, 1.0, 1.1, 0.88, 24.0, 0.7, 35.0], [0.0, 3.0, 3.2, 0.52, 26.0, 0.2, 42.0]),
];
fn film_view(t: f32, h: f32) -> View {
    let all: f32 = SHOTS.iter().map(|s| s.0).sum();
    let mut t = t.rem_euclid(all);
    for (len, a, b) in SHOTS {
        if t < len {
            let v = |q: [f32; 7]| View { yaw: q[0].to_radians(), pitch: q[1].to_radians(), dist: q[2] * h, at: q[3] * h, fov: q[4], lens: q[5], lamp: q[6], on: [0.0; 2] };
            let k = t / len;
            return v(a).mix(&v(b), k * k * (3.0 - 2.0 * k) * 0.7 + k * 0.3);
        }
        t -= len;
    }
    unreachable!()
}

// ---------------------------------------------------------------- the panel
#[derive(Clone, Copy, PartialEq)]
enum Id {
    Room(usize), // pages::ROOMS
    Face(usize), // pages::FACES
    Find,        // the search
    Part(usize), // 0 the whole body, 1.. the parts
    Move(usize),
    See(usize),  // where the camera stands
    Show(usize), // what lies over the picture
    Even,        // both sides of the body alike
    Hair,        // the hair creator, or back to the body
    Drive,       // walk them around
    Cut(usize),  // a haircut from the list
    Flow(usize), // the way the hair runs
    Tool(usize), // groom::TOOLS
    Brush(usize),
    Knob(usize), // sliders of the style; the last is how loose it is
    Dye(usize),
    Detail(usize),
    Fiber(usize),
    HairGravity,
    Still,
    Do(usize),   // HAIR_ACTS
    Act(usize),
    Fold(usize),
    Macro(usize),
    Fine(usize),
    Soft(usize),
    Strength,
    Look(usize), // sliders
    Handed(usize), // 0 left, 1 right
    Pick(usize), // choices
    Closet,
    Layer(usize),
    Page(usize),
    Caption,
    Choice(usize,usize,usize),
    Swatch(usize,usize),
    Load(usize),
    Remove,
    Wear(usize),
    Sew(usize),    // sliders on the active garment
    Tailor(usize),
}
const SEES: [&str; 6] = ["front", "half", "side", "back", "face", "above"];
const HAIR_SEES: [&str; 5] = ["front", "half", "side", "back", "top"];
const HAIR_ACTS: [&str; 6] = ["undo", "redo", "clear brushing", "surprise me", "save hair", "load hair"];
const BRUSH: [&str; 2] = ["brush size", "strength"];
const DETAIL: [&str; 12] = ["pores", "freckles", "flush", "skin sheen", "veins", "sun exposure", "fine lines", "body hair", "collar & back", "abdomen", "arm definition", "leg definition"];
const DETAIL_DEFAULT: [f32; 12] = [0.53, 0.32, 0.52, 0.46, 0.27, 0.32, 0.28, 0.14, 0.64, 0.37, 0.46, 0.50];
const FIBER: [&str; 4] = ["root depth", "silk shine", "flyaways", "lock variation"];
const FIBER_DEFAULT: [f32; 4] = [0.55, 0.44, 0.36, 0.51];
const DYES: [&str; 3] = ["dye colour", "dye", "lighter tips"];
#[allow(non_snake_case)]
fn KNOB_NAMES() -> impl Iterator<Item = String> {
    groom::KNOBS.iter().map(|k| k.name.replace(' ', "_")).chain(std::iter::once("looseness".into()))
}
const ACTS: [&str; 6] = ["random person", "mix parts", "undo part", "reset", "save", "load"];
const LOOKS: [&str; 7] = ["skin tone", "hair dark", "hair red", "hair grey", "smile", "hair hold", "breeze"];
const PICKS: [&str; 5] = ["skin", "eyes", "brows", "lashes", "hair"];
const ROW: f32 = 22.0;
const TOP: f32 = 34.0;
const BAR: (f32, f32) = (138.0, 274.0);
type Row = (Id, [f32; 4], String); // x0, y0, x1, y1
struct Panel {
    ui: ui::Panel,
    part: usize,
    room: usize,
    find: String,                 // what is looked for among all sliders
    typing: Option<(Id, String)>, // a number, or the search, is being typed
    fine: Option<(f32, f32)>,     // Shift was pressed while dragging: the mouse and the slider at that moment
    tap: Option<(Id, std::time::Instant)>,
    folded: HashSet<usize>,
    scroll: f32,
    drag: Option<Id>,
    note: String,
    open: bool,
    even: bool,
    desk: workbench::Desk,
    hair: bool, // the hair creator is open
    tool: usize,
    brush: [f32; 2],
    still: bool,
}
impl Panel {
    fn new() -> Panel {
        Panel { desk: Default::default(), ui: ui::Panel::new(), part: 0, room: 0, find: String::new(), typing: None, fine: None, tap: None, folded: Self::folds().chain([103, 104, 105, 106]).collect(), scroll: 0.0, drag: None, note: String::new(), open: true, even: true, hair: false, tool: 0, brush: [0.035, 0.6], still: false }
    }
    fn hair_rows(&self) -> Vec<Row> {
        let w = ui::PW as f32;
        let (mut o, mut y): (Vec<Row>, f32) = (Vec::new(), TOP - self.scroll);
        let chips = |o: &mut Vec<Row>, y: &mut f32, per: usize, l: Vec<(Id, String)>| {
            let c = (w - 16.0) / per as f32;
            let lines = l.len().div_ceil(per);
            for (i, (id, s)) in l.into_iter().enumerate() {
                let (cx, cy) = ((i % per) as f32, (i / per) as f32);
                o.push((id, [8.0 + cx * c + 1.5, *y + cy * 26.0, 8.0 + (cx + 1.0) * c - 1.5, *y + cy * 26.0 + 23.0], s));
            }
            *y += lines as f32 * 26.0 + 5.0;
        };
        // false: folded
        let head = |o: &mut Vec<Row>, y: &mut f32, g: usize, n: &str| {
            o.push((Id::Fold(g), [6.0, *y, w - 6.0, *y + 22.0], n.to_string()));
            *y += 26.0;
            !self.folded.contains(&g)
        };
        let bars = |o: &mut Vec<Row>, y: &mut f32, l: Vec<(Id, &str)>| {
            for (id, s) in l {
                o.push((id, [8.0, *y, w - 8.0, *y + ROW], s.to_string()));
                *y += ROW;
            }
            *y += 4.0;
        };
        let named = |l: &[&str], f: &dyn Fn(usize) -> Id| l.iter().enumerate().map(|(i, n)| (f(i), n.to_string())).collect::<Vec<_>>();
        chips(&mut o, &mut y, 3, vec![(Id::Hair, "< back to body".into()), (Id::Even, "both sides".into()), (Id::Still, "hold still".into())]);
        chips(&mut o, &mut y, 5, named(&HAIR_SEES, &|i| Id::See(6 + i)));
        chips(&mut o, &mut y, 3, named(&HAIR_ACTS, &Id::Do));
        if head(&mut o, &mut y, 108, "Strand finish") {
            bars(&mut o, &mut y, FIBER.iter().enumerate().map(|(i, n)| (Id::Fiber(i), *n)).collect());
        }
        if head(&mut o,&mut y,109,"Hair motion") {
            bars(&mut o,&mut y,vec![(Id::HairGravity,"gravity"),(Id::Look(5),"style hold"),(Id::Look(6),"breeze")]);
        }
        if head(&mut o, &mut y, 100, "brushes: pick one, then draw on the hair") {
            chips(&mut o, &mut y, 5, named(&groom::TOOLS, &Id::Tool));
            bars(&mut o, &mut y, vec![(Id::Brush(0), BRUSH[0]), (Id::Brush(1), BRUSH[1])]);
        }
        if head(&mut o, &mut y, 101, "haircuts") {
            let l: Vec<&str> = std::iter::once("none").chain(groom::STYLES.iter().map(|s| s.name)).collect();
            chips(&mut o, &mut y, 3, named(&l, &Id::Cut));
        }
        for (g, n) in groom::GROUPS.iter().enumerate() {
            if !head(&mut o, &mut y, 102 + g, n) {
                continue;
            }
            if g == 1 {
                let l: Vec<&str> = groom::WAYS.iter().map(|s| s.0).collect();
                chips(&mut o, &mut y, 4, named(&l, &Id::Flow));
            }
            let mut l: Vec<(Id, &str)> = groom::KNOBS.iter().enumerate().filter(|k| k.1.group == g).map(|(i, k)| (Id::Knob(i), k.name)).collect();
            if g == 4 {
                l.push((Id::Knob(groom::KNOBS.len()), "looseness"));
            }
            bars(&mut o, &mut y, l);
        }
        if head(&mut o, &mut y, 107, "colour") {
            bars(&mut o, &mut y, (1..4).map(|i| (Id::Look(i), LOOKS[i])).chain(DYES.iter().enumerate().map(|(i, n)| (Id::Dye(i), *n))).collect());
        }
        o
    }
    fn rows(&self, scene: &Scene) -> Vec<Row> {
        if self.desk.open { return self.work_rows(scene); }
        if self.hair {
            return self.hair_rows();
        }
        self.room_rows(scene)
    }
    // where a value sits on its bar, 0 to 1. Some bars are finer at the small end
    fn spot(d: &Data, id: Id, v: f32) -> f32 {
        let (lo, hi, _) = Self::range(d, id);
        let bend = if let Id::Knob(i) = id { groom::KNOBS.get(i).map_or(1.0, |k| k.bend) } else { 1.0 };
        ((v - lo) / (hi - lo)).clamp(0.0, 1.0).powf(1.0 / bend)
    }
    fn value(d: &Data, id: Id, f: f32) -> f32 {
        let (lo, hi, _) = Self::range(d, id);
        let bend = if let Id::Knob(i) = id { groom::KNOBS.get(i).map_or(1.0, |k| k.bend) } else { 1.0 };
        lo + (hi - lo) * f.powf(bend)
    }
    // smallest, largest, at rest
    fn range(d: &Data, id: Id) -> (f32, f32, f32) {
        match id {
            Id::Macro(i) => (MACROS[i].1, MACROS[i].2, MACROS[i].3),
            Id::Fine(i) => (if d.sliders[i].neg.is_empty() { 0.0 } else { -1.0 }, 1.0, 0.0),
            Id::Soft(_) => (0.0, 2.0, 1.0),
            Id::Strength => (1.0, 10.0, 5.0),
            Id::Knob(i) => {
                let (lo, hi) = groom::KNOBS.get(i).map_or(groom::LOOSE, |k| (k.lo, k.hi));
                (lo, hi, lo)
            }
            Id::Brush(0) => (0.010, 0.090, 0.035),
            Id::Brush(_) => (0.05, 1.0, 0.6),
            Id::Detail(i) => (0.0, 1.0, DETAIL_DEFAULT[i]),
            Id::Fiber(i) => (0.0, 1.0, FIBER_DEFAULT[i]),
            Id::HairGravity => (0.0, 1.0, 0.5),
            Id::Dye(2) => (-0.8, 0.8, 0.0),
            Id::Look(0) => (-1.0, 1.0, 0.0),
            Id::Look(i) => (0.0, 1.0, [0.0, 0.45, 0.25, 0.0, 0.1, 0.5, 0.15][i]),
            _ => (0.0, 1.0, 0.0),
        }
    }
    fn get(&self, c: &Person, id: Id) -> f32 {
        let r = if self.part > 0 { c.own[self.part - 1].as_ref().unwrap_or(&c.base) } else { &c.base };
        match id {
            Id::Macro(i) => r.m[i],
            Id::Fine(i) => r.s[i],
            Id::Soft(i) => c.soft[i],
            Id::Strength => c.traits.strength,
            Id::Knob(i) => { let mut s = c.style; *s.knob(i) }
            Id::Brush(i) => self.brush[i],
            Id::Detail(i) => c.detail[i],
            Id::Fiber(i) => c.fiber[i],
            Id::HairGravity => c.hair_gravity,
            Id::Dye(i) => c.dye[i],
            Id::Look(i) => [c.tone, c.hair_dark, c.hair_red, c.hair_grey, c.smile, c.hold, c.breeze][i],
            _ => 0.0,
        }
    }
    fn set(&mut self, c: &mut Person, id: Id, v: f32) {
        if matches!(id, Id::Macro(_) | Id::Fine(_)) {
            let b = c.base.clone();
            // "whole" means whole: parts with a shape of their own follow too
            let all: Vec<&mut Recipe> = if self.part > 0 { vec![c.own[self.part - 1].get_or_insert(b)] } else { std::iter::once(&mut c.base).chain(c.own.iter_mut().flatten()).collect() };
            for r in all {
                match id {
                    // the three origins are shares of one whole: the other two make room
                    Id::Macro(i @ 6..=8) => {
                        let rest: f32 = (6..9).filter(|k| *k != i).map(|k| r.m[k]).sum();
                        for k in (6..9).filter(|k| *k != i) {
                            r.m[k] = if rest > 1e-3 { r.m[k] / rest * (1.0 - v) } else { (1.0 - v) * 0.5 };
                        }
                        r.m[i] = v;
                    }
                    Id::Macro(i) => r.m[i] = v,
                    Id::Fine(i) => r.s[i] = v,
                    _ => {}
                }
            }
        } else {
            match id {
                Id::Soft(i) => c.soft[i] = v,
                Id::Strength => c.traits.strength = (v * 2.0).round() * 0.5,
                Id::Knob(i) => *c.style.knob(i) = v,
                Id::Brush(i) => self.brush[i] = v,
                Id::Detail(i) => c.detail[i] = v,
                Id::Fiber(i) => c.fiber[i] = v,
                Id::HairGravity => c.hair_gravity = v,
                Id::Dye(i) => c.dye[i] = v,
                Id::Look(i) => *[&mut c.tone, &mut c.hair_dark, &mut c.hair_red, &mut c.hair_grey, &mut c.smile, &mut c.hold, &mut c.breeze][i] = v,
                _ => {}
            }
        }
    }
    fn draw(&mut self, buf: &mut [u32], w: usize, h: usize, s: &Scene, info: &str) {
        if !self.open {
            return;
        }
        let rect = ui::Panel::rect;
        let pw = ui::PW as f32;
        rect(buf, w, h, 0.0, 0.0, pw, h as f32, [14, 16, 20], 0.86);
        let (mx, my) = self.ui.mouse;
        let mut rows = self.rows(s);
        // the list got shorter (a group folded) or the window taller: do not stay scrolled past its end
        let past = self.scroll - rows.last().map_or(0.0, |r| (r.1[3] + self.scroll - h as f32 + 12.0).max(0.0));
        if past > 0.0 {
            self.scroll -= past;
            rows = self.rows(s);
        }
        let mut whole = String::new();
        for (id, b, name) in rows {
            if b[3] < TOP || b[1] > h as f32 {
                continue;
            }
            let hot = mx >= b[0] && mx < b[2] && my >= b[1] && my < b[3] || self.drag == Some(id);
            let tc = if hot { [255, 255, 255] } else { [202, 207, 216] };
            match id {
                Id::Room(_) | Id::Face(_) | Id::Handed(_) | Id::Part(_) | Id::Move(_) | Id::Act(_) | Id::See(_) | Id::Show(_) | Id::Even | Id::Hair | Id::Drive | Id::Cut(_) | Id::Flow(_) | Id::Tool(_) | Id::Still | Id::Do(_) | Id::Wear(_) | Id::Tailor(_) | Id::Closet | Id::Page(_) | Id::Layer(_) | Id::Choice(..) | Id::Remove | Id::Load(_) => {
                    let on = match id {
                        Id::Layer(i) => i==self.desk.layer,
                        Id::Page(i) => i==self.desk.page,
                        Id::Choice(k,i,max) => s.cloth.worn[self.desk.layer].is_some_and(|g| (g.get(k)*max as f32).round() as usize==i),
                        Id::Wear(i) if i >= cloth::WEARS.len() => s.cloth.rack.shoes == Some(i - cloth::WEARS.len()) || s.cloth.worn[self.desk.layer].is_some_and(|g| g.cut as usize == i - cloth::WEARS.len() + 1),
                        Id::Wear(i) => s.cloth.worn[self.desk.layer].is_some_and(|g| g.wear==i && g.cut==0),
                        Id::Tailor(1) => s.cloth.hold,
                        Id::Tailor(2) => s.cloth.inspect,
                        Id::Room(i) => i == self.room && self.part == 0 && self.find.is_empty(),
                        Id::Part(i) => i == self.part,
                        Id::Move(i) => i == s.kind,
                        Id::Show(i) => s.show[i],
                        Id::Even => self.even,
                        Id::Handed(k) => k == s.c.traits.strong(),
                        Id::Cut(i) => i == s.c.hair,
                        Id::Flow(i) => groom::WAYS[i].1 == s.c.style.way,
                        Id::Tool(i) => i == self.tool,
                        Id::Still => self.still,
                        _ => false,
                    };
                    rect(buf, w, h, b[0], b[1], b[2], b[3], if on { [196, 120, 74] } else if hot { [74, 80, 92] } else { [44, 48, 57] }, 1.0);
                    if matches!(id, Id::Part(i) if i > 0 && s.c.own[i - 1].is_some()) {
                        rect(buf, w, h, b[0], b[3] - 3.0, b[2], b[3], [240, 196, 120], 1.0); // this part is its own
                    }
                    self.ui.text(buf, w, h, b[0] + 6.0, b[1] + 16.0, 13, &name, if on { [255, 255, 255] } else { tc });
                }
                Id::Find => {
                    let typing = self.typing.as_ref().is_some_and(|t| t.0 == id);
                    rect(buf, w, h, b[0], b[1], b[2], b[3], if typing { [64, 72, 88] } else if hot { [48, 54, 64] } else { [30, 34, 41] }, 1.0);
                    let (t, c) = if typing || !self.find.is_empty() { (format!("{}{}", self.find, if typing { "_" } else { "" }), [255, 255, 255]) } else { ("Find a slider   Ctrl+F".into(), [140, 146, 158]) };
                    self.ui.text(buf, w, h, 14.0, b[1] + 16.0, 13, &t, c);
                    if !self.find.is_empty() {
                        self.ui.text(buf, w, h, b[2] - 16.0, b[1] + 16.0, 13, "x", tc);
                    }
                }
                Id::Caption => {
                    rect(buf,w,h,b[0],b[1],b[2],b[3],[34,39,47],1.0);
                    self.ui.text(buf,w,h,15.0,b[1]+16.0,13,&name,[242,191,145]);
                    if matches!(name.as_str(), "Base dye" | "Accent dye") {
                        if let Some(g)=s.cloth.worn[self.desk.layer] {
                            rect(buf,w,h,b[2]-80.0,b[1]+4.0,b[2]-6.0,b[3]-4.0,g.swatch(name=="Accent dye"),1.0);
                        }
                    }
                }
                Id::Swatch(_,i) => {
                    let c=cloth::dye(&workbench::SWATCHES[i]).to_array().map(|v|(255.0*v.powf(1.0/2.2)) as u8);
                    rect(buf,w,h,b[0],b[1],b[2],b[3],c,1.0);
                    if hot {rect(buf,w,h,b[0],b[3]-2.0,b[2],b[3],[255;3],1.0);}
                }
                Id::Fold(g) => {
                    rect(buf, w, h, b[0], b[1], b[2], b[3], [38, 42, 50], 1.0);
                    self.ui.text(buf, w, h, 14.0, b[1] + 16.0, 14, if self.folded.contains(&g) { "+" } else { "-" }, tc);
                    self.ui.text(buf, w, h, 30.0, b[1] + 16.0, 14, &name, tc);
                }
                Id::Pick(i) => {
                    let l = &s.lists;
                    let t = |f: &Vec<usize>, k: usize| s.d.fits[f[k % f.len()]].name.clone();
                    let v = match i {
                        0 => l.skins[s.c.skin % l.skins.len()].replace("skin4k_", "").replace("skin_", "").replace(".bc7", "").replace(".png", "").replace('_', " "),
                        1 => l.eyes[s.c.eyes % l.eyes.len()].replace("eye_", "").replace(".png", ""),
                        2 => t(&l.brows, s.c.brows),
                        3 => t(&l.lashes, s.c.lashes),
                        _ if s.c.hair == 0 => "none".into(),
                        _ => groom::STYLES[(s.c.hair - 1) % groom::STYLES.len()].name.into(),
                    };
                    self.ui.text(buf, w, h, 14.0, b[1] + 16.0, 13, &name, tc);
                    self.ui.text(buf, w, h, 112.0, b[1] + 16.0, 15, "<", tc);
                    self.ui.text(buf, w, h, BAR.0, b[1] + 16.0, 13, &v, tc);
                    self.ui.text(buf, w, h, pw - 24.0, b[1] + 16.0, 15, ">", tc);
                }
                _ => {
                    let (_, hi, mut def) = Self::range(&s.d, id);
                    let v=if let Id::Sew(i)=id {
                        let Some(g)=s.cloth.worn[self.desk.layer] else { continue };
                        def=cloth::Garment::template(g.wear,g.layer).get(i);
                        g.get(i)
                    } else { self.get(&s.c,id) };
                    let at = |v: f32| BAR.0 + (BAR.1 - BAR.0) * Self::spot(&s.d, id, v);
                    // a name too long for its place is cut; the line at the top says it whole
                    let short: String = if name.chars().count() > 19 { name.chars().take(18).chain(['.', '.']).collect() } else { name.clone() };
                    self.ui.text(buf, w, h, 14.0, b[1] + 16.0, 13, &short, tc);
                    if hot && short != name {
                        whole = name.clone();
                    }
                    rect(buf, w, h, BAR.0, b[1] + 10.0, BAR.1, b[1] + 12.0, [92, 98, 110], 1.0);
                    rect(buf, w, h, at(def).min(at(v)), b[1] + 9.0, at(def).max(at(v)), b[1] + 13.0, [224, 150, 96], 1.0);
                    rect(buf, w, h, at(v) - 3.0, b[1] + 4.0, at(v) + 3.0, b[1] + 18.0, if hot { [255, 255, 255] } else { [226, 229, 236] }, 1.0);
                    if matches!(id, Id::Dye(0) | Id::Sew(4 | 17)) {
                        // the colours themselves
                        for i in 0..38 {
                            let f = i as f32 / 38.0;
                            let c = [0.0f32, 0.6667, 0.3333].map(|o| ((((f + o).fract() * 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0) * 220.0) as u8 + 20);
                            rect(buf, w, h, BAR.0 + i as f32 * 4.0, b[1] + 8.0, BAR.0 + i as f32 * 4.0 + 4.0, b[1] + 14.0, c, 1.0);
                        }
                        rect(buf, w, h, at(v) - 2.0, b[1] + 4.0, at(v) + 2.0, b[1] + 18.0, [255, 255, 255], 1.0);
                    }
                    if let Some((_, t)) = self.typing.as_ref().filter(|t| t.0 == id) {
                        let t = format!("{t}_");
                        rect(buf, w, h, BAR.1 + 5.0, b[1] + 2.0, pw - 5.0, b[1] + 20.0, [64, 72, 88], 1.0);
                        self.ui.text(buf, w, h, BAR.1 + 9.0, b[1] + 16.0, 13, &t, [255, 255, 255]);
                        continue;
                    }
                    let t = match id {
                        _ if Self::say(s, id, v).is_some() => Self::say(s, id, v).unwrap(),
                        Id::Knob(i) if i < groom::KNOBS.len() => s.c.style.say(i),
                        Id::Sew(32) | Id::HairGravity => format!("{:.2}g",2.0*v),
                        Id::Sew(24..=28) => format!("{:.0}mm",65.0*v),
                        Id::Sew(29..=30) => format!("{:.0}mm",50.0*v),
                        Id::Sew(31) => format!("{:.0}mm",120.0*v),
                        Id::Sew(15) => format!("{:.0}mm",14.0+120.0*v),
                        Id::Sew(20) => format!("{:.0}mm",42.0*v),
                        Id::Brush(0) => format!("{:.0} mm", v * 1000.0),
                        _ if hi > 20.0 => format!("{:.0}", v),
                        _ => format!("{:.2}", v),
                    };
                    self.ui.text(buf, w, h, BAR.1 + 9.0, b[1] + 16.0, 13, &t, tc);
                }
            }
        }
        rect(buf, w, h, 0.0, 0.0, pw, TOP - 4.0, [22, 25, 31], 1.0);
        let t = if self.desk.open && self.note.is_empty() { "CLOTHING    /    Right-click a slider to reset".into() } else if !whole.is_empty() { whole } else if self.note.is_empty() { info.to_string() } else { self.note.clone() };
        self.ui.text(buf, w, h, 12.0, 20.0, 13, &t, [214, 220, 230]);
    }
}

// "2 stop;3 run 0;2 walk 90 face 0": seconds, pace, where to (degrees, 0 ahead, 90 to their left), where to look
fn script(t: &str, at: f32) -> Want {
    let mut left = at;
    let mut w = Want::default();
    for l in t.split(';') {
        let q: Vec<&str> = l.split_whitespace().collect();
        let n = |i: usize| q.get(i).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
        let way = n(2).to_radians();
        w = Want { go: Vec2::ZERO, face: None, gait: GAITS.iter().position(|g| Some(g) == q.get(1)).unwrap_or(1), exact: false };
        if q.get(1) != Some(&"stop") {
            w.go = Vec2::new(way.sin(), way.cos());
        }
        if let Some(i) = q.iter().position(|s| *s == "face") {
            w.face = Some(n(i + 1).to_radians());
        }
        left -= n(0);
        if left < 0.0 {
            break;
        }
    }
    w
}

pub fn run(w: u32, h: u32, a: &[String]) {
    let t0 = Instant::now();
    let d = std::sync::Arc::new(Data::load(&format!("{}body.bin", DIR)));
    let st = Studio::new(&d, w, h);
    let mut s = Scene::new(d, &st);
    println!("creator ready in {:.2} s on {}: {} points refined to {}, {} triangles, {} soft points", t0.elapsed().as_secs_f32(), st.gpu.name, s.d.nb, st.refined.0, st.refined.1, s.soft.as_ref().map_or(0, |sf| sf.count()));
    let arg = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1));
    let num = |n: &str, d: f32| arg(n).and_then(|s| s.parse().ok()).unwrap_or(d);
    for _ in 0..num("--random", 0.0) as usize {
        s.random();
    }
    if let Some(p) = arg("--person") {
        let t = std::fs::read_to_string(p).unwrap_or_else(|_| p.clone());
        s.read(&t);
    }
    if let Some(path)=arg("--outfit") {
        s.cloth.load_design(std::path::Path::new(path)).expect("Could not read outfit");
    } else if arg("--person").is_none() && a.first().is_none_or(|opt|opt.starts_with("--")) {
        s.cloth.read("top","shirt");
        s.cloth.read("bottom","trousers");
    }
    // --wear "dress,leggings"
    if let Some((top, bottom)) = arg("--wear").and_then(|w| w.split_once(',')) {
        s.cloth.read("top", top);
        s.cloth.read("bottom", bottom);
    }
    if let Some(over) = arg("--over") {
        s.cloth.read("outer", over);
    }
    if let Some(shoes) = arg("--shoes") {
        s.cloth.read("shoes", shoes);
    }
    if arg("--mix").is_some() {
        s.mix_parts();
    }
    // --as "woman 34 2 [trade or -] [means 0..1] [degrees]" [--seed 7]: somebody of the towns, of that sex, age and origin (0 african, 1 asian, 2 european), in the clothes they would wear
    if let Some(t) = arg("--as") {
        let q: Vec<&str> = t.split_whitespace().collect();
        let n = |i: usize, d: f32| q.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(d);
        let (woman, age) = (q.first() != Some(&"man"), n(1, 30.0).max(18.0));
        let trade = q.get(3).filter(|x| **x != "-").map(|x| { let x = x.replace('_', " "); worldsim::people::trades::TRADES.iter().position(|t| t.name.iter().any(|n| **n == *x)).unwrap_or_else(|| panic!("no trade {x}")) });
        s.seed = num("--seed", 1.0) as u32;
        s.random_as(Some(Looks { woman, age, kin: n(2, 2.0) as u32 }));
        s.reshape();
        s.dress_for(&cloth_dress::Wearer { trade, wealth: n(4, 0.5), warm: n(5, 14.0), ..cloth_dress::Wearer::plain(woman, age) });
        println!("{} {age:.0}: {}", ["man", "woman"][woman as usize], s.cloth.text().trim().replace('\n', ", "));
    }
    if let Some(i) = arg("--face").and_then(|n| pages::FACES.iter().position(|f| f.0.eq_ignore_ascii_case(n))) {
        Panel::new().start_face(&mut s, i);
    }
    s.reshape();
    s.looks(&st);
    // --at: metres above the floor, or below the top of the head if negative
    let at = num("--at", 0.54 * s.rest.height);
    let at = if at < 0.0 { s.rest.height + at } else { at };
    let mut v = View { yaw: num("--yaw", 18.0).to_radians(), pitch: num("--pitch", 3.0).to_radians(), dist: num("--dist", 2.85 * s.rest.height), at, fov: num("--fov", 26.0), lamp: num("--lamp", 42.0), lens: num("--lens", 0.0), on: [0.0; 2] };
    s.soft_on = arg("--soft").is_none_or(|x| x != "0");
    s.kind = num("--move", 0.0) as usize % MOVES.len();
    s.from = s.kind;
    s.stage.on = arg("--stage").is_some();     // the room with things to use and climb
    if let Some(v) = arg("--body") { s.stage.bodies = v != "0"; } // on unless `--body 0`: the person is a real body in the room (body.rs)
    s.stage.doll = arg("--doll").is_some();    // a mannequin instead of the person
    match a.first().map(|x| x.as_str()) {
        // creator act --stage 1 --walk "1 stop 0;4 stop 0 use can": what they do, in numbers
        Some("act") => act::check(&mut s, arg("--walk").map_or("2 stop 0", |t| t), num("--rate", 60.0), arg("--out").map(|x| x.as_str())),
        // creator still out.png [--person "muscle=1,legs.weight=0.9"] [--yaw ..] [--move 1] [--time 3.2]
        Some("still") => {
            // --sit 0.455, --lie 0.545: on something as high as that, after the first half of the time
            let on = arg("--sit").or(arg("--lie")).and_then(|h| h.parse::<f32>().ok());
            let n = (num("--time", 2.0) * 60.0) as usize;
            for i in 0..n {
                // --fall 0 to 3 (with --stage 1): they collapse, after half of the time
                if let (Some(way), true) = (arg("--fall"), i == n / 2) {
                    println!("falls: {:?}", act::collapse_it(&mut s, way.parse().unwrap_or(0)));
                }
                let Some(high) = on else { s.step(1.0 / 60.0); continue };
                let (lie, seat) = (arg("--lie").is_some(), crate::world::to_abs2(s.place) - glam::DVec2::Y * 0.5);
                let at = if lie { seat - glam::DVec2::Y * 0.3 } else { seat };
                let mut on = settle::Settle { at, high, way: if lie { 1.57 } else { 0.0 }, lie, edge: (seat, 0.0), k: 0.0 };
                on.k = ((i as f32 / 60.0 - n as f32 / 120.0) / on.takes()).clamp(0.0, 1.0);
                s.step_pre_phys(1.0 / 60.0);
                s.settle = Some(on);
                let p = std::mem::replace(&mut s.pose, human::Pose { r: vec![], t: vec![], blink: 0.0 });
                s.pose = s.settled(p);
                s.step_post_phys(1.0 / 60.0);
            }
            if s.cloth.pieces.is_empty() && s.cloth.worn.iter().any(Option::is_some) { s.step(0.0); }
            if let Some(path)=arg("--export") {
                s.cloth.export(&st.gpu,std::path::Path::new(path)).expect("Could not export outfit");
            }
            if !s.cloth.worn.iter().all(Option::is_none) {
                let [chest, hips] = s.cloth.bare(&s.d);
                println!("bare: chest {:.0} %, hips {:.0} %", chest * 100.0, hips * 100.0);
            }
            s.cloth.inspect = arg("--stretch").is_some();
            let shown = arg("--panel").is_some();
            if let Some(l) = arg("--show") {
                s.show = std::array::from_fn(|i| l.split(',').any(|n| n == marks::SHOW[i]));
                let (seen, hot) = (vec![s.show[0] as u32 as f32; s.handles.len()], arg("--hot").and_then(|n| s.handles.iter().position(|h| h.name == *n)));
                if let Some(h) = hot {
                    (s.pick, s.reach) = (s.body[s.handles[h].v].extend(0.9), s.handles[h].reach);
                }
                s.overlay(&st, &mut ui::Panel::new(), &seen, hot, None, None);
            }
            s.shift = if shown { ui::PW as f32 / w as f32 } else { 0.0 };
            st.draw(&s, &v, 0.0);
            let mut px = st.pixels();
            if shown {
                let mut b: Vec<u32> = px.chunks(4).map(|c| (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32).collect();
                let mut p = Panel::new();
                if let Some(i) = arg("--panel").and_then(|n| pages::ROOMS.iter().position(|r| r.eq_ignore_ascii_case(n))) {
                    p.room = i;
                    p.find = arg("--find").cloned().unwrap_or_default();
                    if arg("--open").is_some() {
                        p.folded.clear();
                    }
                    s.tapes = marks::tapes(&s.d, &s.rest, &s.hang);
                }
                if arg("--panel").is_some_and(|x| x == "hair") {
                    p.hair = true;
                    p.folded.clear();
                    p.scroll = num("--scroll", 0.0);
                }
                if let Some(index) = arg("--panel").and_then(|name| workbench::TABS.iter().position(|x| x.eq_ignore_ascii_case(name))) {
                    p.desk.open=true;
                    p.desk.page=index;
                    p.desk.layer=num("--layer",0.0).clamp(0.0,2.0) as usize;
                    p.desk.files=cloth::library();
                }
                if p.desk.page==4 { s.tapes=marks::tapes(&s.d,&s.rest,&s.hang); }
                p.scroll = num("--scroll",0.0);
                p.draw(&mut b, w as usize, h as usize, &s, "DELTAENGINE creator");
                px = b.iter().flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 255]).collect();
            }
            write_png(a.get(1).map_or("out/creator.png", |s| s), &px, w, h);
            println!("{:.0} cm", s.rest.height * 100.0);
            if let Some(p) = arg("--save") {
                std::fs::write(p, s.text()).unwrap();
            }
        }
        // creator video out.mp4 --secs 6 [--turn degrees per second]
        Some("video") => {
            use std::io::Write;
            let out = a.get(1).cloned().unwrap_or("out/creator.mp4".into());
            let size = format!("{}x{}", w, h);
            let mut ff = std::process::Command::new("ffmpeg")
                .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size, "-r", "60", "-i", "-", "-c:v", "libx264", "-crf", "19", "-pix_fmt", "yuv420p", "-movflags", "+faststart", &out])
                .stdin(std::process::Stdio::piped())
                .spawn()
                .expect("ffmpeg");
            for _ in 0..120 {
                s.step(1.0 / 60.0);
            }
            // --to "weight=1.5;sex=1,muscle=1.2": from the first person to each of these in turn
            let mut stops = vec![s.c.base.clone()];
            for t in arg("--to").map_or("", |t| t.as_str()).split(';').filter(|t| !t.is_empty()) {
                let keep = s.c.clone();
                s.c.base = stops[0].clone();
                s.read(t);
                stops.push(s.c.base.clone());
                s.c = keep;
            }
            let n = (num("--secs", 6.0) * 60.0) as usize;
            let (mut sway, mut swung) = (Vec::<usize>::new(), String::new());
            for i in 0..n {
                if stops.len() > 1 {
                    let f = i as f32 / n as f32 * (stops.len() - 1) as f32;
                    let (k, q) = (f as usize, ((f.fract() - 0.25) / 0.5).clamp(0.0, 1.0));
                    let q = q * q * (3.0 - 2.0 * q);
                    let mix = |a: f32, b: f32| a + (b - a) * q;
                    for x in 0..11 {
                        s.c.base.m[x] = mix(stops[k].m[x], stops[k + 1].m[x]);
                    }
                    for x in 0..stops[0].s.len() {
                        s.c.base.s[x] = mix(stops[k].s[x], stops[k + 1].s[x]);
                    }
                    let was = s.c.skin;
                    s.skin_for();
                    if was != s.c.skin {
                        s.looks(&st);
                    }
                    s.reshape();
                }
                if let Some(t) = arg("--walk") {
                    s.steer = Some(script(t, i as f32 / 60.0));
                    s.floor = 1.0;
                    let [e, f, ..] = v.frame();
                    act::cue(&mut s, t, i as f32 / 60.0, (i + 1) as f32 / 60.0, arg("--cam").map(|_| (e, f)));
                }
                s.step(1.0 / 60.0);
                v.yaw += num("--turn", 0.0).to_radians() / 60.0;
                if arg("--cinema").is_some() {
                    v = film_view(i as f32 / 60.0 + num("--cinema", 0.0), s.rest.height);
                }
                // --follow: the head stays in the middle
                // --track: the camera goes along, with them in the middle
                if arg("--track").is_some() {
                    v.on = s.place.into();
                    v.at = at + s.act.up;
                }
                if arg("--follow").is_some() {
                    let p = s.pose.t[s.d.bone("head")];
                    v.at = p.y + num("--follow", 0.06);
                    v.on = [p.x, p.z];
                }
                // --pick 20,50,90: only these pictures; the hair goes on in between without being drawn
                if arg("--pick").is_some_and(|l| !l.split(',').any(|n| n.parse() == Ok(i))) {
                    st.only_hair(&s, i as f32 / 60.0);
                    continue;
                }
                st.draw(&s, &v, i as f32 / 60.0);
                // --sway out.txt: how the longest strands behind the head hang, in every picture
                if let Some(f) = arg("--sway") {
                    use std::fmt::Write;
                    let l = s.hairs.iter().map(|h| st.guides(h)).find(|g| !g.is_empty()).unwrap_or_default();
                    if sway.is_empty() {
                        let long = |g: &Vec<Vec3>| g.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
                        let back = s.pose.r[s.d.bone("head")] * -Vec3::Z;
                        let mut k: Vec<usize> = (0..l.len()).filter(|k| l[*k][0].dot(back) > 0.0).collect();
                        k.sort_by(|a, b| long(&l[*b]).total_cmp(&long(&l[*a])));
                        sway = k.into_iter().take(60).collect();
                    }
                    let h = s.pose.t[s.d.bone("head")];
                    let _ = write!(swung, "{:.4} {:.4} {:.4} {:.4} {:.3} {:.3}", i as f32 / 60.0, h.x, h.y, h.z, s.going.x, s.going.z);
                    for k in &sway {
                        for p in [l[*k][0], l[*k][groom::GPER / 2], l[*k][groom::GPER - 1]] {
                            let _ = write!(swung, " {:.4} {:.4} {:.4}", p.x, p.y, p.z);
                        }
                    }
                    swung.push('\n');
                    if i + 1 == n {
                        std::fs::write(f, &swung).unwrap();
                    }
                }
                ff.stdin.as_mut().unwrap().write_all(&st.pixels()).unwrap();
            }
            drop(ff.stdin.take());
            ff.wait().unwrap();
        }
        // creator walk out.txt --walk "1 stop;3 run 0;...": a steered person in numbers, 60 times a second, to be measured or drawn as a figure
        Some("walk") => {
            let t = arg("--walk").cloned().unwrap_or("1 stop;4 run 0;2 stop".into());
            let (secs, rate) = (t.split(';').filter_map(|l| l.split_whitespace().next()?.parse::<f32>().ok()).sum::<f32>(), num("--rate", 60.0));
            let names = ["root", "spine03", "spine01", "neck01", "head", "upperarm01.L", "lowerarm01.L", "wrist.L", "finger3-1.L", "upperarm01.R", "lowerarm01.R", "wrist.R", "finger3-1.R", "upperleg01.L", "lowerleg01.L", "foot.L", "toe3-1.L", "upperleg01.R", "lowerleg01.R", "foot.R", "toe3-1.R"];
            let ids = names.map(|n| s.d.bone(n));
            let mut out = format!("# height {} floor {}\n# time clip frame jumps cost micros reach place(2) facing low | {}\n", s.rest.height, s.rest.floor, names.join(" "));
            let mut worst = 0.0f32;
            // --skin 1: do hands go into the body, and is skin pressed together or pulled apart? Shares of all edges, by the bone they hang on
            let skin = arg("--skin").is_some();
            let mut strain: std::collections::BTreeMap<String, [usize; 3]> = Default::default();
            let mut count = |s: &Scene, b: &[Vec3]| for f in &s.d.face {
                for x in 0..4 {
                    let (a, c) = (f[x] as usize, f[(x + 1) % 4] as usize);
                    let k = b[a].distance(b[c]) / s.rest.p[a].distance(s.rest.p[c]);
                    let e = strain.entry(s.d.bones[s.hang[a]].name.trim_end_matches(".L").trim_end_matches(".R").to_string()).or_default();
                    e[0] += 1;
                    e[1] += (k < 0.6) as usize;
                    e[2] += (k > 1.5) as usize;
                }
            };
            let part: Vec<usize> = (0..s.d.nb).map(|v| s.d.part_of(v)).collect();
            let (hands, trunk): (Vec<usize>, Vec<usize>) = ((0..s.d.nb).filter(|v| part[*v] == 3 && v % 4 == 0).collect(), (0..s.d.nb).filter(|v| matches!(part[*v], 1 | 4)).collect());
            let mut deep: Vec<f32> = Vec::new();
            if arg("--old").is_some() {
                for k in [0, 1, 2] {
                    for i in 0..20 {
                        let mut b = Vec::new();
                        s.d.skin(&s.rest, &s.rig.pose(&s.d, &s.rest, k, i as f32 * 0.17, s.wide), &mut b);
                        count(&s, &b);
                    }
                }
            }
            for i in 0..(secs * rate) as usize {
                s.steer = Some(script(&t, i as f32 / rate));
                let t0 = Instant::now();
                s.step(1.0 / rate);
                worst = worst.max(t0.elapsed().as_secs_f32() * 1000.0);
                let (Some(b), Some(m)) = (&s.bank, &s.mover) else { panic!("no recordings: python tools/bake_mobility_pro.py") };
                let low = s.body.iter().fold(f32::MAX, |a, p| a.min(p.y));
                let (clip, f) = m.playing(b);
                if skin && i % 12 == 0 {
                    if arg("--old").is_none() {
                        count(&s, &s.body);
                    }
                    deep.push(hands.iter().map(|h| {
                        let t = trunk.iter().min_by(|a, b| s.body[**a].distance_squared(s.body[*h]).total_cmp(&s.body[**b].distance_squared(s.body[*h]))).unwrap();
                        (s.body[*h] - s.body[*t]).dot(s.pose.r[s.hang[*t]] * s.rest.n[*t])
                    }).fold(f32::MAX, f32::min));
                }
                out += &format!("{:.4} {} {} {} {:.3} {:.0} {:.4} {:.4} {:.4} {:.4} {:.4}", i as f32 / rate, clip, f, m.jumps, m.cost, 0.0, m.reach, s.place.x, s.place.y, m.facing(), low);
                for p in ids.map(|b| s.pose.t[b]) {
                    out += &format!(" {:.4} {:.4} {:.4}", p.x, p.y, p.z);
                }
                for (a, b) in m.path(b) {
                    out += &format!(" {:.3} {:.3} {:.3} {:.3}", a.x, a.y, b.x, b.y);
                }
                out.push('\n');
            }
            std::fs::write(a.get(1).map_or("out/walk.txt", |s| s), out).unwrap();
            if skin {
                let l: Vec<String> = strain.iter().filter(|e| (e.1[1] + e.1[2]) * 40 > e.1[0]).map(|e| format!("{} {:.0}/{:.0}", e.0, e.1[1] as f32 * 100.0 / e.1[0] as f32, e.1[2] as f32 * 100.0 / e.1[0] as f32)).collect();
                println!("hands nearest to the body {:.0} mm, inside it {:.0}% of the time; skin pressed/pulled (% of edges): {}", deep.iter().fold(f32::MAX, |a, b| a.min(*b)) * 1000.0, deep.iter().filter(|d| **d < -0.004).count() as f32 * 100.0 / deep.len() as f32, l.join(", "));
            }
            println!("{} moments recorded, {:.1} s steered, slowest step {:.2} ms", s.bank.as_ref().map_or(0, |b| b.frames()), secs, worst);
        }
        // every slider pushed to both ends on a woman and a man: which ones do nothing?
        Some("check") => {
            let mut p = Panel::new();
            let mut ids: Vec<Id> = (0..MACROS.len()).map(Id::Macro).collect();
            ids.extend((0..s.d.sliders.len()).map(Id::Fine));
            let mut dead = 0;
            for id in ids {
                let mut far = 0.0f32;
                for sex in [0.0, 1.0] {
                    s.c.base = s.d.recipe();
                    s.c.base.m[0] = sex;
                    let was = s.d.rest(&s.c);
                    let (lo, hi, _) = Panel::range(&s.d, id);
                    for v in [lo, hi] {
                        s.c.base = s.d.recipe();
                        s.c.base.m[0] = sex;
                        p.set(&mut s.c, id, v);
                        let now = s.d.rest(&s.c);
                        far = now.p[..s.d.nb].iter().zip(&was.p).chain(now.fit.iter().zip(&was.fit)).fold(far, |a, q| a.max(q.0.distance(*q.1))); // the fitted parts too: teeth
                    }
                }
                if far < 0.0005 {
                    dead += 1;
                    println!("does nothing ({:.2} mm): {}", far * 1000.0, match id { Id::Macro(i) => MACROS[i].0.to_string(), Id::Fine(i) => format!("{}/{}", s.d.sliders[i].group, s.d.sliders[i].name), _ => String::new() });
                }
            }
            println!("{} sliders without effect", dead);
        }
        // numbers instead of pictures: does it move as it should?
        Some("gait") => {
            let (hd, fl, fr, hl, sl) = (s.d.bone("head"), s.d.bone("foot.L"), s.d.bone("foot.R"), s.d.bone("upperleg01.L"), s.d.bone("upperarm01.L"));
            let (hr, sr) = (s.d.bone("upperleg01.R"), s.d.bone("upperarm01.R"));
            for k in 0..5 {
                let p: Vec<human::Pose> = (0..1200).map(|i| s.rig.pose(&s.d, &s.rest, k, i as f32 / 120.0, s.wide)).collect();
                let mut b = Vec::new();
                let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                for q in p.iter().step_by(6) {
                    s.d.skin(&s.rest, q, &mut b);
                    let y = b.iter().fold(f32::MAX, |a, v| a.min(v.y));
                    (lo, hi) = (lo.min(y), hi.max(y));
                }
                let span = |f: &dyn Fn(&human::Pose) -> f32| p.iter().map(f).fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v)));
                let w = |f: &dyn Fn(&human::Pose) -> f32| { let q = span(f); (q.1 - q.0) * 1000.0 };
                let jolt = p.windows(3).map(|q| ((q[2].t[hd] - q[1].t[hd] * 2.0 + q[0].t[hd]) * 14400.0).length()).fold(0.0, f32::max);
                let with = |x: &dyn Fn(&human::Pose) -> f32, y: &dyn Fn(&human::Pose) -> f32| {
                    let (a, b): (f32, f32) = (p.iter().map(x).sum::<f32>() / 1200.0, p.iter().map(y).sum::<f32>() / 1200.0);
                    let c = p.iter().map(|q| (x(q) - a) * (y(q) - b)).sum::<f32>();
                    c / (p.iter().map(|q| (x(q) - a).powi(2)).sum::<f32>() * p.iter().map(|q| (y(q) - b).powi(2)).sum::<f32>()).sqrt()
                };
                let foot = |q: &human::Pose| q.t[fl].z - q.t[fr].z;
                println!("{}: lowest point {:.0}..{:.0} mm, left foot travels {:.0} mm, head up and down {:.0} mm, hardest head jolt {:.0} m/s2, hips with legs {:.2}, shoulders with legs {:.2}, shut eyes {:.0}% of the time", MOVES[k], lo * 1000.0, hi * 1000.0,
                    w(&|q| q.t[fl].x).hypot(w(&|q| q.t[fl].z)), w(&|q| q.t[hd].y), jolt, with(&foot, &|q| q.t[hl].z - q.t[hr].z), with(&foot, &|q| q.t[sl].z - q.t[sr].z), p.iter().filter(|q| q.blink > 0.5).count() as f32 / 12.0);
            }
            println!("blinking moves {}", s.rest.lids());
        }
        // creator body: the average woman and man against measured adults (army survey of 2012: middles; joint heights after Drillis and Contini)
        Some("body") => {
            for sex in [0.0f32, 1.0] {
                s.c.base = s.d.recipe();
                s.c.base.m[0] = sex;
                if let Some(p) = arg("--person") {
                    s.read(&p.clone());
                    s.c.base.m[0] = sex;
                }
                s.reshape();
                let r = &s.rest;
                let j = |n: &str| r.j[s.d.bone(n)];
                let h = r.height;
                // girth: the tape round a slice through the points of one part
                let girth = |y: f32, bones: &[&str], dir: Vec3, at: Vec3| {
                    let _ = y;
                    let (u, v) = { let u = if dir.y.abs() > 0.8 { Vec3::X } else { Vec3::Z }; let v = dir.cross(u).normalize(); (v.cross(dir), v) };
                    let mut q: Vec<(f32, f32)> = (0..s.d.nb).filter(|i| (r.p[*i] - at).dot(dir).abs() < 0.009 && bones.iter().any(|b| s.d.bones[s.d.bone_of(*i)].name.starts_with(b))).map(|i| ((r.p[i] - at).dot(u), (r.p[i] - at).dot(v))).collect();
                    q.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
                    let half = |it: &mut dyn Iterator<Item = (f32, f32)>| {
                        let mut o: Vec<(f32, f32)> = Vec::new();
                        for p in it {
                            while o.len() > 1 && { let (a, b) = (o[o.len() - 2], o[o.len() - 1]); (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0) <= 0.0 } {
                                o.pop();
                            }
                            o.push(p);
                        }
                        o.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum::<f32>()
                    };
                    (half(&mut q.clone().into_iter()) + half(&mut q.into_iter().rev())) * 100.0
                };
                let trunk = ["spine", "root", "pelvis", "breast", "clavicle", "shoulder", "upperleg"];
                let around = |y0: f32, y1: f32, most: bool| (0..30).map(|i| girth(0.0, &trunk, Vec3::Y, Vec3::new(0.0, r.floor + h * (y0 + (y1 - y0) * i as f32 / 29.0), 0.0))).fold(if most { 0.0 } else { f32::MAX }, |a, b| if most { a.max(b) } else { a.min(b) });
                let limb = |a: &str, b: &str, f: f32, n: &[&str]| { let (p, q) = (j(a), j(b)); girth(0.0, n, (q - p).normalize(), p + (q - p) * f) };
                let chin = (0..s.d.nb).min_by(|a, b| s.d.pos[*a].distance(Vec3::new(0.0, 0.625, 0.145)).total_cmp(&s.d.pos[*b].distance(Vec3::new(0.0, 0.625, 0.145)))).unwrap();
                let up = |n: &str| (j(n).y - r.floor) / h;
                let len = |a: &str, b: &str| j(a).distance(j(b)) / h;
                println!("{} {:.0} cm (real {})", ["woman", "man"][sex as usize], h * 100.0, ["163", "176"][sex as usize]);
                for (n, is, real) in [
                    ("chin height", (r.p[chin].y - r.floor) / h, [0.870, 0.870]), ("shoulder joint height", up("upperarm01.L"), [0.80, 0.80]), ("hip joint height", up("upperleg01.L"), [0.520, 0.525]), ("knee height", up("lowerleg01.L"), [0.283, 0.285]),
                    ("between shoulder joints", len("upperarm01.L", "upperarm01.R"), [0.205, 0.215]), ("between hip joints", len("upperleg01.L", "upperleg01.R"), [0.107, 0.100]), ("upper arm", len("upperarm01.L", "lowerarm01.L"), [0.159, 0.162]), ("forearm", len("lowerarm01.L", "wrist.L"), [0.152, 0.154]),
                ] {
                    println!("  {:<24} {:.3}  real {:.3}  {:+.0}%", n, is, real[sex as usize], (is / real[sex as usize] - 1.0) * 100.0);
                }
                for (n, is, real) in [
                    ("chest", around(0.70, 0.78, true), [94.7, 105.9]), ("waist", around(0.58, 0.68, false), [81.0, 92.0]), ("hips", around(0.47, 0.55, true), [102.1, 101.9]),
                    ("thigh", limb("upperleg01.L", "lowerleg01.L", 0.28, &["upperleg01.L", "upperleg02.L"]), [61.6, 62.5]), ("calf", (0..12).map(|i| limb("lowerleg01.L", "foot.L", 0.15 + i as f32 * 0.03, &["lowerleg01.L", "lowerleg02.L"])).fold(0.0, f32::max), [37.4, 39.2]),
                    ("upper arm round", limb("upperarm01.L", "lowerarm01.L", 0.5, &["upperarm01.L", "upperarm02.L"]), [29.5, 34.0]), ("neck", (3..15).map(|i| girth(0.0, &["neck", "head", "spine"], Vec3::new(0.0, 0.940, 0.342), j("neck01").lerp(j("head"), i as f32 / 16.0))).fold(f32::MAX, f32::min), [33.0, 39.8]), ("wrist", limb("lowerarm01.L", "wrist.L", 0.90, &["lowerarm01.L", "lowerarm02.L", "wrist.L"]), [15.5, 17.6]),
                ] {
                    println!("  {:<24} {:.0} cm  real {:.0}  {:+.0}%", n, is, real[sex as usize], (is / real[sex as usize] - 1.0) * 100.0);
                }
                // what the pose does to the skin: edges pressed together or pulled apart, by the bone they hang on
                for k in [0usize, 1] {
                    let mut worst: std::collections::BTreeMap<String, (usize, usize, usize)> = Default::default();
                    let mut b = Vec::new();
                    s.d.skin(r, &s.rig.pose(&s.d, r, k, 0.35, s.wide), &mut b);
                    for f in &s.d.face {
                        for x in 0..4 {
                            let (a, c) = (f[x] as usize, f[(x + 1) % 4] as usize);
                            let (was, now) = (r.p[a].distance(r.p[c]), b[a].distance(b[c]));
                            let e = worst.entry(s.d.bones[s.d.bone_of(a)].name.trim_end_matches(".L").trim_end_matches(".R").to_string()).or_default();
                            e.2 += 1;
                            e.0 += (now < was * 0.6) as usize;
                            e.1 += (now > was * 1.5) as usize;
                        }
                    }
                    let l: Vec<String> = worst.iter().filter(|w| (w.1 .0 + w.1 .1) * 50 > w.1 .2).map(|w| format!("{} {}%/{}%", w.0, w.1 .0 * 100 / w.1 .2, w.1 .1 * 100 / w.1 .2)).collect();
                    println!("  {}: skin pressed/pulled at {}", MOVES[k], l.join(", "));
                }
            }
        }
        // creator people: 200 made-up people; how different they are, and whether the skin folds anywhere
        Some("people") => {
            let across = |p: &[Vec3], f: &[u32; 4]| {
                let q = f.map(|i| p[i as usize]);
                (q[2] - q[0]).cross(q[3] - q[1]).normalize_or(Vec3::Y)
            };
            let near = |s: &Scene, at: [f32; 3]| (0..s.d.nb).min_by(|a, b| s.d.pos[*a].distance(Vec3::from(at)).total_cmp(&s.d.pos[*b].distance(Vec3::from(at)))).unwrap();
            let pts = [[0.0, 0.700, 0.165], [0.0, 0.625, 0.145], [0.065, 0.69, 0.06], [-0.065, 0.69, 0.06], [0.018, 0.695, 0.135], [-0.018, 0.695, 0.135], [0.0, 0.740, 0.140]].map(|p| near(&s, p));
            // where the spread comes from: only one kind of slider at a time, for each sex. Real adults: height +-7 cm, cheekbones +-6 mm, nose to chin +-5 mm
            for sex in [0.0, 1.0] {
                for (n, g) in [("all", ""), ("body sliders", "macro"), ("real face", "scan_face"), ("real body", "scan_body"), ("drawn face and body", "drawn")] {
                    let mut l: Vec<[f32; 4]> = Vec::new();
                    for _ in 0..120 {
                        s.random();
                        s.c.base.m[0] = sex;
                        if g != "" && g != "macro" {
                            let m = s.d.recipe().m;
                            s.c.base.m = m;
                            s.c.base.m[0] = sex;
                        }
                        for (v, q) in s.c.base.s.iter_mut().zip(&s.d.sliders) {
                            let mine = if q.group.starts_with("scan_") { q.group.as_str() } else { "drawn" };
                            if g != "" && g != mine {
                                *v = 0.0;
                            }
                        }
                        let r = s.d.rest(&s.c);
                        let w = |a: usize, b: usize| r.p[pts[a]].distance(r.p[pts[b]]) * 1000.0;
                        l.push([r.height * 100.0, w(2, 3), w(4, 5), w(0, 1)]);
                    }
                    let q: Vec<String> = (0..4).map(|k| {
                        let m = l.iter().map(|x| x[k]).sum::<f32>() / l.len() as f32;
                        format!("{:.0} +- {:.1}", m, (l.iter().map(|x| (x[k] - m).powi(2)).sum::<f32>() / l.len() as f32).sqrt())
                    }).collect();
                    println!("{} {}: height {} cm, cheeks {}, nose width {}, nose to chin {} mm", ["woman", "man"][sex as usize], n, q[0], q[1], q[2], q[3]);
                }
            }
            let (mut folds, mut tall, mut ms) = (Vec::new(), Vec::new(), 0.0);
            let mut sizes = vec![Vec::new(); 4];
            for _ in 0..200 {
                s.random();
                let t = Instant::now();
                let now = s.d.rest(&s.c);
                ms += t.elapsed().as_secs_f32() * 5.0;
                let mut bare = s.c.clone();
                for (v, q) in bare.base.s.iter_mut().zip(&s.d.sliders) {
                    if q.group.starts_with("scan_") {
                        *v = 0.0;
                    }
                }
                let was = s.d.rest(&bare);
                folds.push(s.d.face.iter().filter(|f| across(&now.p, f).dot(across(&was.p, f)) < 0.2).count());
                tall.push(now.height * 100.0);
                for (k, (a, b)) in [(2, 3), (4, 5), (6, 0), (0, 1)].into_iter().enumerate() {
                    sizes[k].push(now.p[pts[a]].distance(now.p[pts[b]]) * 1000.0);
                }
            }
            let span = |v: &[f32]| {
                let m = v.iter().sum::<f32>() / v.len() as f32;
                format!("{:.0} +- {:.1} ({:.0}..{:.0})", m, (v.iter().map(|x| (x - m).powi(2)).sum::<f32>() / v.len() as f32).sqrt(), v.iter().fold(f32::MAX, |a, b| a.min(*b)), v.iter().fold(0.0f32, |a, b| a.max(*b)))
            };
            println!("height {} cm; cheeks {} mm wide, nose {} mm wide, nose {} mm long, nose to chin {} mm", span(&tall), span(&sizes[0]), span(&sizes[1]), span(&sizes[2]), span(&sizes[3]));
            println!("people without any fold: {} of 200, most folded faces on one: {} of {}; a shape takes {:.2} ms", folds.iter().filter(|f| **f == 0).count(), folds.iter().max().unwrap(), s.d.face.len(), ms);
            let t = s.text();
            let keep = s.d.rest(&s.c);
            s.c.base = s.d.recipe();
            s.read(&t);
            let off = keep.p.iter().zip(&s.d.rest(&s.c).p).fold(0.0f32, |a, q| a.max(q.0.distance(*q.1)));
            println!("saved and loaded again: {:.3} mm apart", off * 1000.0);
        }
        // creator pull: grabs a few places, pulls them 12 mm each way and says how near they came
        Some("pull") => {
            let h = s.rest.height;
            // places on the body as modelled
            for (n, at) in [("nose", [0.0, 0.700, 0.165]), ("chin", [0.0, 0.625, 0.145]), ("cheek", [0.05, 0.69, 0.11]), ("waist", [0.13, 0.28, 0.02]), ("hip", [0.17, 0.05, 0.0]), ("thigh", [0.11, -0.25, 0.07]), ("calf", [0.12, -0.55, -0.06])] {
                let at = Vec3::from(at);
                let v = (0..s.d.nb).min_by(|a, b| s.d.pos[*a].distance(at).total_cmp(&s.d.pos[*b].distance(at))).unwrap();
                let mut g = s.d.grip(&s.rest, v);
                let from = s.rest.p[v];
                let mut said = format!("{} ({}):", n, s.d.grip_names(&g));
                for way in [Vec3::X, Vec3::Y, Vec3::Z] {
                    let keep = s.c.clone();
                    g.goal = from + way * 0.012;
                    for _ in 0..40 {
                        let now = s.rest.p[v];
                        s.d.pull(&g, now, &mut s.c.base, 0.5);
                        s.reshape();
                    }
                    said += &format!(" {:.1}", s.rest.p[v].distance(g.goal) * 1000.0);
                    s.c = keep;
                    s.reshape();
                }
                println!("{} mm left of 12 (sideways, up, forward)", said);
            }
            // the same by hand: what else moves when a grab point is pulled 8 mm forward and 5 up?
            println!("grab points, pulled by hand:");
            for i in 0..s.handles.len() {
                let (v, reach, name) = (s.handles[i].v, s.handles[i].reach, s.handles[i].name.clone());
                let was = s.rest.p.clone();
                let mut dent = human::Dent { v, by: Vec3::ZERO, reach, even: true };
                s.d.mold(&mut dent, Vec3::new(0.0, 0.005, 0.008), 1.0);
                s.c.base.dents = vec![dent];
                let now = s.d.rest(&s.c);
                s.c.base.dents.clear();
                let moved: Vec<(usize, f32)> = (0..s.d.nb).map(|k| (k, now.p[k].distance(was[k]))).filter(|q| q.1 > 2e-5).collect();
                let far = moved.iter().map(|q| now.p[q.0].distance(now.p[v]).min(now.p[q.0].distance(now.p[s.d.twin(v)]))).fold(0.0f32, f32::max);
                println!("  {:<26} {:>5.1} mm, {} points, none farther than {:.0} mm", name, now.p[v].distance(was[v]) * 1000.0, moved.len(), far * 1000.0);
            }
            let t = Instant::now();
            for i in 0..50 {
                s.d.hit(&s.body, Vec3::new(0.0, h * 0.5, 3.0), Vec3::new(0.0, 0.002 * i as f32, -1.0).normalize());
            }
            println!("finding the point under the hand: {:.2} ms", t.elapsed().as_secs_f32() * 20.0);
            let t = Instant::now();
            s.d.grip(&s.rest, 100);
            println!("taking hold: {:.1} ms", t.elapsed().as_secs_f32() * 1000.0);
        }
        Some("time") => {
            let t = Instant::now();
            for _ in 0..20 {
                s.reshape();
            }
            println!("a new shape: {:.1} ms", t.elapsed().as_secs_f32() * 50.0);
            let (t, mut c) = (Instant::now(), 0.0);
            for i in 0..300 {
                let q = Instant::now();
                s.step(1.0 / 60.0);
                c += q.elapsed().as_secs_f32();
                st.draw(&s, &v, i as f32 / 60.0);
                wait(&st.gpu);
            }
            let ms = t.elapsed().as_secs_f32() / 0.3;
            let (mut lo, mut hi) = ([f32::MAX; 6], [0.0f32; 6]);
            for _ in 0..240 {
                s.step(1.0 / 60.0);
                let mut bare = Vec::new();
                s.d.skin(&s.rest, &s.pose, &mut bare);
                for (k, o) in s.soft.as_ref().map_or([0.0; 6], |sf| sf.off(&s.body, &bare)).into_iter().enumerate() {
                    (lo[k], hi[k]) = (lo[k].min(o), hi[k].max(o));
                }
            }
            for k in 0..6 {
                println!("{}: moves between {:.0} and {:.0} mm", SOFT[k], lo[k] * 1000.0, hi[k] * 1000.0);
            }
            println!("a frame: {:.2} ms, of which skeleton and soft tissue {:.2} ms ({}x{}, 4x anti-aliasing)", ms, c / 0.3, w, h);
        }
        // creator soft: how far the tissue swings and gives way, on four different bodies
        Some("soft") => {
            for (who, m) in [("a slight woman", [0.0, 30.0, 0.4, 0.35]), ("a heavy woman", [0.0, 45.0, 0.4, 1.15]), ("a slight man", [1.0, 30.0, 0.5, 0.40]), ("a heavy man", [1.0, 50.0, 0.5, 1.15])] {
                s.c.base = s.d.recipe();
                s.c.base.m[..4].copy_from_slice(&m);
                s.reshape();
                s.soft = Some(Soft::new(&s.d, &s.rest, &s.c));
                for (name, kind, on) in [("stands", 0, None), ("walks", 1, None), ("runs", 2, None), ("sits", 0, Some((0.455, false))), ("lies", 0, Some((0.545, true)))] {
                    (s.kind, s.from, s.blend, s.settle) = (kind, kind, 1.0, None);
                    let (mut swing, mut left, mut ms) = ([0.0f32; 6], [(0.0f32, 0.0f32, 0.0f32, 0usize); 6], 0.0);
                    let mut jolt = 0.0f32;
                    let mut last: [Vec<Vec3>; 2] = Default::default();
                    let mut hard = [0.0f32; 3];
                    for i in 0..240 {
                        s.step_pre_phys(1.0 / 60.0);
                        if let Some((high, lie)) = on {
                            let seat = crate::world::to_abs2(s.place) - glam::DVec2::Y * 0.5;
                            let mut q = settle::Settle { at: if lie { seat - glam::DVec2::Y * 0.3 } else { seat }, high, way: if lie { 1.57 } else { 0.0 }, lie, edge: (seat, 0.0), k: 0.0 };
                            q.k = (i as f32 / 60.0 / q.takes()).clamp(0.0, 1.0);
                            s.settle = Some(q);
                            let p = std::mem::replace(&mut s.pose, human::Pose { r: vec![], t: vec![], blink: 0.0 });
                            s.pose = s.settled(p);
                        }
                        s.d.skin(&s.rest, &s.pose, &mut s.body);
                        let round = s.touches();
                        let mut soft = s.soft.take().unwrap();
                        let clock = Instant::now();
                        soft.step(&s.d, &s.rest, &s.pose, &round, &mut s.body, 1.0 / 60.0);
                        ms += clock.elapsed().as_secs_f32() * 1000.0 / 240.0;
                        if i > 60 {
                            for (k, o) in soft.swing(&s.body).into_iter().enumerate() {
                                swing[k] = swing[k].max(o);
                            }
                        }
                        if i > 200 {
                            for (a, b) in left.iter_mut().zip(soft.pressed(&s.pose, &round)) {
                                *a = (a.0.max(b.0), a.1.max(b.1), a.2.max(b.2), a.3.max(b.3));
                            }
                        }
                        // how much the way of a point changes from one picture to the next, beside what the skeleton does
                        let mut bare = vec![];
                        s.d.skin(&s.rest, &s.pose, &mut bare);
                        let off: Vec<Vec3> = s.body.iter().zip(&bare).map(|(a, b)| *a - *b).collect();
                        if i > 60 && last[1].len() == off.len() {
                            for k in 0..off.len() {
                                let t = (off[k] - last[0][k] * 2.0 + last[1][k]).length() * 1000.0;
                                hard = [hard[0].max(t), hard[1] + (t > 4.0) as u32 as f32, hard[2] + (t > 8.0) as u32 as f32];
                            }
                        }
                        let [a, _] = std::mem::take(&mut last);
                        last = [off, a];
                        jolt = jolt.max(s.body.iter().map(|p| if p.is_finite() { 0.0 } else { 1.0 }).fold(0.0, f32::max));
                        if i == 239 {
                            println!("    {}", soft.pressed_by(&s.pose, &round));
                        }
                        s.soft = Some(soft);
                    }
                    println!("{who} {name}: {ms:.2} ms a picture, worst jolt {:.0} mm, over 4 mm {:.1} points a picture, over 8 mm {:.1}{}", hard[0], hard[1] / 179.0, hard[2] / 179.0, if jolt > 0.0 { ", BROKEN" } else { "" });
                    println!("    mm: {}", (0..6).map(|k| format!("{} swings {:.0}{}", SOFT[k], swing[k] * 1000.0, if left[k].3 > 0 { format!(" (in it {:.0}, dent {:.0}, left {:.0}, {} points)", left[k].0 * 1000.0, left[k].1 * 1000.0, left[k].2 * 1000.0, left[k].3) } else { String::new() })).collect::<Vec<_>>().join("; "));
                }
            }
        }
        // creator hair [--styles "long straight,ponytail"]: how it moves, without drawing
        Some("hair") => sway::check(&st, &mut s, arg("--styles").map_or("long straight,ponytail,bob,long braid", |x| x)),
        // creator cloth: is the slope right, how fast is a step, does skin show through
        Some("cloth") => cloth::check(&mut s),
        _ => live(st, s, v),
    }
}

fn live(st: Studio, s: Scene, v: View) {
    use std::sync::Arc;
    use winit::application::ApplicationHandler;
    use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
    use winit::keyboard::{KeyCode, PhysicalKey};
    use winit::window::{Window, WindowId};
    struct App {
        st: Studio,
        s: Scene,
        v: View,
        p: Panel,
        win: Option<Arc<Window>>,
        screen: Option<window::Screen>,
        stale: bool,
        shape: bool, // the body has to be made again
        hold: Option<MouseButton>,
        goal: View,                           // where the camera is going
        film: Option<f32>,                    // it films by itself, seconds
        grip: Option<(human::Grip, Vec3, (f32, f32), f32)>, // what is pulled, where it was, the mouse then, the distance
        dent: Option<usize>,                  // the place being moulded, in the list of the recipe; none: the whole shape is pulled
        seen: Vec<f32>,                       // how clearly each grab point shows
        hot: Option<usize>,                   // the grab point under the hand
        over: Option<usize>,                  // the part of the body under the hand
        size: f32,                            // the hand: how much more or less skin than usual it takes
        shift: bool,
        stroke: Option<(Vec3, f32)>,          // the brush is down: where it was last, how long since it last touched
        hover: f32,
        rate: f32,                            // time slows down while something is pulled
        back: Vec<(Person, cloth::Outfit, Option<usize>)>, // (and the shoes)
        ahead: Vec<(Person, cloth::Outfit, Option<usize>)>,
        spare: Vec<(Person, cloth::Outfit, Option<usize>)>, // the redo list the last remember() set aside
        ctrl: bool,
        last: Instant,
        acc: f32,
        n: u32,
        info: String,
        driving: bool,
        keys: HashSet<KeyCode>,
        kept: HashSet<String>, // saves whose older file has been set aside in this run
        slow: bool,   // walking, not running
        aside: bool,  // they look where the camera looks, whichever way they go
        path: bool,   // the way ahead is drawn on the floor
    }
    impl App {
        // walk the person around, or back to making them
        fn drive(&mut self, on: bool) {
            if on && self.s.mover.is_none() {
                self.p.note = "no recordings: python tools/bake_mobility_pro.py".into();
                return;
            }
            if self.p.desk.open { self.clothing_mode(); }
            if self.p.hair {
                self.hair_mode();
            }
            self.driving = on;
            self.s.stage.on = on;
            (self.film, self.grip, self.stroke, self.hold, self.p.drag) = (None, None, None, None, None);
            self.keys.clear();
            self.p.open = !on;
            self.p.note.clear();
            self.s.still = false;
            self.s.extra.clear();
            self.s.go(0);
            if let Some(w) = &self.win {
                use winit::window::CursorGrabMode as G;
                let _ = if on { w.set_cursor_grab(G::Locked).or_else(|_| w.set_cursor_grab(G::Confined)) } else { w.set_cursor_grab(G::None) };
                w.set_cursor_visible(!on);
                println!("{}", if on { "walking around".to_string() } else { format!("back from a walk: {:.1} m away, {} recorded moments joined", self.s.place.length(), self.s.mover.as_ref().map_or(0, |m| m.jumps)) });
                w.set_title(if on { "DELTAENGINE creator    WASD move   mouse looks   Shift sprint   X walk or run   Q face the camera   E use, put down   Space climb, jump   C crouch   B mannequin   V path   G or Esc back" } else { "DELTAENGINE creator" });
            }
            if on {
                let h = self.s.rest.height;
                let behind = self.s.mover.as_ref().map_or(0.0, |m| m.facing()) + std::f32::consts::PI;
                let turn = std::f32::consts::TAU;
                self.goal = View { yaw: behind + ((self.v.yaw - behind) / turn).round() * turn, pitch: 0.16, dist: 2.1 * h, at: 0.62 * h, fov: 38.0, lens: 0.0, ..self.goal };
            } else {
                self.s.steer = None;
                self.goal.fov = 26.0;
                self.look_from(1);
            }
        }
        // what the keys ask for, as seen by the camera
        fn steer(&mut self) {
            let k = |a: KeyCode, b: KeyCode| (self.keys.contains(&a) || self.keys.contains(&b)) as i32 as f32;
            let (ahead, side) = (k(KeyCode::KeyW, KeyCode::ArrowUp) - k(KeyCode::KeyS, KeyCode::ArrowDown), k(KeyCode::KeyD, KeyCode::ArrowRight) - k(KeyCode::KeyA, KeyCode::ArrowLeft));
            let fwd = -Vec2::new(self.goal.yaw.sin(), self.goal.yaw.cos());
            let go = (fwd * ahead + Vec2::new(-fwd.y, fwd.x) * side).normalize_or_zero();
            let gait = if self.shift { 2 } else if self.slow { 0 } else { 1 };
            // a sprint goes where they look
            let face = if self.aside && !(gait == 2 && go != Vec2::ZERO) { Some(fwd.x.atan2(fwd.y)) } else { None };
            self.s.steer = Some(Want { go, face, gait, exact: false });
            let [eye, look, ..] = self.v.frame();
            self.s.act.cam = Some((eye, look));
        }
        fn trail(&mut self) {
            self.s.extra.clear();
            if let (true, Some(b), Some(m)) = (self.path, &self.s.bank, &self.s.mover) {
                let p = m.path(b);
                let ground = self.s.act.ground() + 0.012;
                let at = |v: Vec2| Vec3::new(v.x, ground, v.y);
                for (i, w) in p.windows(2).enumerate() {
                    let left = 1.0 - i as f32 / 11.0;
                    self.s.extra.push(marks::line(at(w[0].0), at(w[1].0), 3.0, [1.0, 0.62, 0.28, left], 0.35));
                    self.s.extra.push(marks::line(at(w[0].1), at(w[1].1), 2.0, [0.45, 0.80, 1.0, left], 0.35));
                }
                for k in [3, 7, 10] {
                    self.s.extra.push(marks::dot(at(p[k].0), 7.0, [1.0, 0.62, 0.28, 0.9], 0.35));
                }
            }
            // what E would use
            if let Some(t) = self.s.act.near {
                let p = act::where_is(&self.s.stage, t, self.s.place);
                self.s.extra.push(marks::ring(p, 15.0, [1.0, 0.80, 0.45, 0.95]));
            }
            if let (false, Some(w)) = (self.s.act.said.is_empty(), &self.win) {
                w.set_title(&format!("DELTAENGINE creator    {}", std::mem::take(&mut self.s.act.said)));
            }
        }
        fn slide(&mut self, id: Id) {
            let x = self.p.ui.mouse.0;
            let f = if self.shift {
                let now = match id {
                    Id::Sew(i) => self.s.cloth.worn[self.p.desk.layer].map_or(0.0, |g| g.get(i)),
                    _ => Panel::spot(&self.s.d, id, self.p.get(&self.s.c, id)),
                };
                let (x0, f0) = *self.p.fine.get_or_insert((x, now));
                f0 + (x - x0) * 0.1 / (BAR.1 - BAR.0)
            } else {
                self.p.fine = None;
                (x - BAR.0) / (BAR.1 - BAR.0)
            }.clamp(0.0, 1.0);
            if let Id::Sew(i) = id {
                if let Some(g)=&mut self.s.cloth.worn[self.p.desk.layer] { g.set(i,f); }
                return;
            }
            let v = Panel::value(&self.s.d, id, f);
            self.p.set(&mut self.s.c, id, v);
            self.shape |= !matches!(id, Id::Strength | Id::Knob(_) | Id::Brush(_) | Id::Dye(_) | Id::Detail(0..=7) | Id::Fiber(_) | Id::HairGravity | Id::Look(1..=3 | 5 | 6)); // hair alone does not change the body
            if matches!(id, Id::Soft(_)) && matches!(self.s.kind, 0 | 5) {
                self.s.go(2); // soft tissue only shows in motion
            }
            self.skin_follows(id);
        }
        // what has been typed becomes the slider's value
        fn typed(&mut self) {
            let Some((id, t)) = self.p.typing.take() else { return };
            let number: String = t.chars().map(|c| if c == ',' { '.' } else { c }).filter(|c| c.is_ascii_digit() || "+-.".contains(*c)).collect();
            if let Some(v) = number.parse::<f32>().ok().and_then(|x| Panel::hear(&self.s, id, x)) {
                self.remember();
                self.put(id, v);
            }
        }
        // a slider gets a value, and what hangs on it follows
        fn put(&mut self, id: Id, v: f32) {
            self.p.set(&mut self.s.c, id, v);
            self.shape = true;
            self.skin_follows(id);
        }
        // sex, age and origin of the whole body: the skin changes with them
        fn skin_follows(&mut self, id: Id) {
            if matches!(id, Id::Macro(0 | 1 | 6 | 7 | 8)) && self.p.part == 0 {
                let was = self.s.c.skin;
                self.s.skin_for();
                if was != self.s.c.skin {
                    self.s.looks(&self.st);
                }
            }
        }
        // where the mouse points in the picture, -1 to 1
        fn ndc(&self, m: (f32, f32)) -> (f32, f32) {
            let (w, h) = self.win.as_ref().map_or((self.st.w, self.st.h), |w| (w.inner_size().width.max(1), w.inner_size().height.max(1)));
            let (win, pic) = (w as f32 / h as f32, self.st.w as f32 / self.st.h as f32);
            ((m.0 / w as f32 * 2.0 - 1.0) * (win / pic).min(1.0) - self.s.shift, (1.0 - m.1 / h as f32 * 2.0) * (pic / win).min(1.0))
        }
        fn under(&self) -> Option<(usize, f32)> {
            let (x, y) = self.ndc(self.p.ui.mouse);
            let [eye, fwd, right, up] = self.v.frame();
            let th = (self.v.fov.to_radians() * 0.5).tan();
            let dir = (fwd + right * x * th * self.st.w as f32 / self.st.h as f32 + up * y * th).normalize();
            self.s.d.hit(&self.s.body, eye, dir)
        }
        // where a point is in the picture: pixels from its middle, and its distance
        fn seen_at(&self, p: Vec3) -> (f32, f32, f32) {
            let [eye, fwd, right, up] = self.v.frame();
            let (d, k) = (p - eye, self.st.h as f32 * 0.5 / (self.v.fov.to_radians() * 0.5).tan());
            let z = d.dot(fwd).max(0.01);
            (d.dot(right) / z * k, d.dot(up) / z * k, d.length())
        }
        fn ray(&self) -> (Vec3, Vec3, Vec3) {
            let (x, y) = self.ndc(self.p.ui.mouse);
            let [eye, fwd, right, up] = self.v.frame();
            let th = (self.v.fov.to_radians() * 0.5).tan();
            (eye, (fwd + right * x * th * self.st.w as f32 / self.st.h as f32 + up * y * th).normalize(), fwd)
        }
        fn guides(&self) -> Option<std::cell::Ref<'_, groom::Groom>> {
            self.s.hairs.iter().find_map(|h| h.groom.as_ref()).map(|g| g.0.borrow())
        }
        // where the brush is, measured from the joint of the head: on the hair, or else on the skin of the head
        fn brush_at(&self) -> Option<Vec3> {
            let b = self.s.d.bone("head");
            let (t, r) = (self.s.pose.t[b], self.s.pose.r[b].inverse());
            let (eye, dir, _) = self.ray();
            let skin = self.s.d.hit(&self.s.body, eye, dir);
            let (e, w) = (r * (eye - t), r * dir);
            let mut best = skin.filter(|h| self.s.d.part_of(h.0) == 0).map(|h| h.1);
            // roots stand in the skin: the hair lying over it does not count, unless there is nothing else there
            if self.p.tool > 7 && best.is_some() {
                return best.map(|k| e + w * k);
            }
            let g = self.guides()?;
            for p in g.hair.iter().zip(&g.shown).filter(|h| *h.1).flat_map(|h| h.0) {
                let v = Vec3::new(p[0], p[1], p[2]) - e;
                let k = v.dot(w);
                if k > 0.0 && v.length_squared() - k * k < 0.008 * 0.008 && best.is_none_or(|b| k < b) && skin.is_none_or(|s| k < s.1 + 0.01) {
                    best = Some(k);
                }
            }
            best.map(|k| e + w * k)
        }
        fn dab(&mut self, at: Vec3, by: Vec3) {
            let mut tool = if self.shift { groom::OPPOSITE[self.p.tool] } else { self.p.tool };
            if tool == 3 && self.guides().is_some_and(|g| g.bald(at)) {
                tool = 8; // nothing there to grow: plant some
            }
            // scissors cut along the line of sight
            let by = if tool == 2 { self.s.pose.r[self.s.d.bone("head")].inverse() * self.ray().1 } else { by };
            if self.s.c.dabs.len() < 4000 {
                self.s.c.dabs.push(groom::Dab { tool: tool as u8, even: self.p.even, at, by, r: self.p.brush[0], force: self.p.brush[1] });
            } else {
                self.p.note = "that is a lot of brushing: clear some first".into();
            }
        }
        // the brush: shows what it would touch, and works while the button is down
        fn groom(&mut self, dt: f32) {
            self.s.still = self.p.hair && (self.p.tool > 0 || self.p.still);
            let busy = self.p.open && (self.p.ui.mouse.0 as usize) < ui::PW && self.stroke.is_none() || self.hold.is_some() || self.p.drag.is_some();
            if !self.p.hair || self.p.tool == 0 || busy {
                return;
            }
            let b = self.s.d.bone("head");
            let (t, r) = (self.s.pose.t[b], self.s.pose.r[b]);
            let mut at = self.brush_at();
            if let Some((last, wait)) = self.stroke {
                // off the hair it goes on at the same depth
                let (eye, dir, fwd) = self.ray();
                let flat = r.inverse() * (eye + dir * ((t + r * last - eye).dot(fwd) / dir.dot(fwd)) - t);
                let to = at.filter(|a| self.p.tool > 7 || a.distance(flat) < 0.04).unwrap_or(flat);
                at = Some(to);
                let by = to - last;
                let due = match self.p.tool {
                    1 => by.length() > 0.0025,
                    2 => by.length() > self.p.brush[0] * 0.25,
                    _ => wait + dt > 0.06,
                };
                if due && self.p.tool == 1 {
                    self.dab(last, by);
                } else if due {
                    // a quick hand leaves no gaps
                    let n = if self.p.tool == 2 || self.p.tool > 7 { (by.length() / (self.p.brush[0] * 0.5)).ceil().clamp(1.0, 12.0) as usize } else { 1 };
                    for i in 1..=n {
                        self.dab(last + by * (i as f32 / n as f32), Vec3::ZERO);
                    }
                }
                self.stroke = Some((if due { to } else { last }, if due { 0.0 } else { wait + dt }));
            }
            let Some(at) = at else { return };
            let size = self.p.brush[0];
            let mut l = Vec::new();
            if let Some(g) = self.guides() {
                let brush = groom::Dab { tool: self.p.tool as u8, even: false, at, by: if self.p.tool == 2 { r.inverse() * self.ray().1 } else { Vec3::ZERO }, r: size, force: 0.0 };
                let inv_size18 = 1.0 / (size * 1.8);
                let sides: &[f32] = if self.p.even { &[1.0, -1.0] } else { &[1.0] };
                for h in g.hair.iter().zip(&g.shown).filter(|h| *h.1).map(|h| h.0) {
                    let p = h.map(|p| Vec3::new(p[0], p[1], p[2]));
                    for &side in sides {
                        let c = at * Vec3::new(side, 1.0, 1.0);
                        if p.windows(2).any(|w| brush.meets(w[0], w[1], side).0 < size) {
                            for w in p.windows(2) {
                                let near = (1.0 - w[0].distance(c) * inv_size18).max(0.0);
                                l.push(marks::line(t + r * w[0], t + r * w[1], 1.3, [1.0, 0.80, 0.50, 0.12 + 0.6 * near], 0.0));
                            }
                        }
                    }
                }
            }
            let c = t + r * at;
            let k = self.st.h as f32 * 0.5 / (self.v.fov.to_radians() * 0.5).tan() / self.v.frame()[0].distance(c);
            let mut ring = marks::ring(c, size * k, [1.0, 1.0, 1.0, if self.stroke.is_some() { 1.0 } else { 0.7 }]);
            ring.d[0] = 1.0;
            l.push(ring);
            self.s.extra = l;
        }
        fn hair_act(&mut self, i: usize) {
            if i == 2 || i == 3 || i == 5 {
                self.remember();
            }
            self.p.note.clear();
            match i {
                0 => self.undo(false),
                1 => self.undo(true),
                2 => self.s.c.dabs.clear(),
                3 => {
                    // a haircut from the list, a good way off from how it comes
                    let cut = 1 + (self.s.rnd() * groom::STYLES.len() as f32) as usize;
                    self.s.c.wear(cut);
                    for k in [0, 1, 2, 3, 8, 9, 10, 13, 15, 17, 18] {
                        let f = 0.7 + 0.6 * self.s.rnd();
                        let v = self.s.c.style.knob(k);
                        *v = (*v * f).clamp(groom::KNOBS[k].lo, groom::KNOBS[k].hi);
                    }
                    self.s.c.hair_dark = self.s.rnd();
                    self.s.c.hair_red = self.s.rnd() * 0.6;
                }
                4 => {
                    let c = &self.s.c;
                    let t = format!("# treeworld hair\n{}look_hair_dark {}\nlook_hair_red {}\nlook_hair_grey {}\n", self.s.hair_text(), c.hair_dark, c.hair_red, c.hair_grey);
                    self.p.note = match save_keeping("characters/hair.txt", &t, &mut self.kept) {
                        Ok(said) => said,
                        Err(e) => format!("could not save: {}", e),
                    };
                }
                _ => match std::fs::read_to_string("characters/hair.txt") {
                    Ok(t) => {
                        self.s.c.fiber=FIBER_DEFAULT;
                        self.s.c.hair_gravity=0.5;
                        // a haircut names no skin, and read() would then pick one anew: the chosen one stays
                        let skin = self.s.c.skin;
                        self.s.read(&t);
                        self.s.c.skin = skin;
                        self.p.note = "loaded characters/hair.txt".into();
                    }
                    Err(_) => {
                        self.forget();
                        self.p.note = "no hair saved yet".into();
                    }
                },
            }
        }
        fn clothing_mode(&mut self) {
            self.p.desk.open=!self.p.desk.open;
            self.p.hair=false;
            self.p.open=true;
            self.p.tool=0;
            self.p.scroll=0.0;
            self.p.note.clear();
            self.s.cloth.inspect=false;
            self.p.drag=None;
            self.stroke=None;
            self.p.desk.files=cloth::library();
            self.look_from(0);
        }
        fn tailor(&mut self, i:usize) {
            let layer=self.p.desk.layer;
            let result=match i {
                0=>{self.s.cloth.drape=true; return;}
                1=>{self.s.cloth.hold=!self.s.cloth.hold; return;}
                2=>{self.s.cloth.inspect=!self.s.cloth.inspect; return;}
                3=>{
                    let (inside,outside)=self.s.cloth.through(&self.s);
                    self.p.note=format!("Fit scan   {inside} inside / {outside} near protrusions");
                    return;
                }
                4=>self.s.cloth.save_design(Some(layer)),
                5=>self.s.cloth.save_design(None),
                6=>self.s.cloth.export_next(&self.st.gpu),
                _=>Ok("Library refreshed".into())
            };
            self.p.note=result.unwrap_or_else(|e|e.to_string());
            self.p.desk.files=cloth::library();
        }
        fn hair_mode(&mut self) {
            self.p.desk.open=false;
            self.p.drag=None;
            self.s.cloth.inspect=false;
            self.p.open=true;
            self.p.hair = !self.p.hair;
            (self.p.scroll, self.p.tool) = (0.0, 0);
            self.p.note.clear();
            self.look_from(if self.p.hair { 7 } else { 1 });
        }
        // which part the hand is over, which grab points show for it, and which of them is near enough to take
        fn feel(&mut self, dt: f32) -> Option<usize> {
            if self.grip.is_some() {
                return None;
            }
            let decay = (-dt * 14.0).exp();
            if self.p.hair || self.p.desk.open {
                (self.over, self.hot) = (None, None);
                self.seen.iter_mut().for_each(|s| *s *= decay);
                return None;
            }
            let busy = self.driving || self.p.open && (self.p.ui.mouse.0 as usize) < ui::PW || self.hold.is_some() || self.p.drag.is_some() || self.film.is_some();
            let hit = if busy { None } else { self.under() };
            if busy {
                self.over = None;
            } else if let Some((v, _)) = hit {
                self.over = Some(self.s.d.part_of(v));
            } else {
                self.over = None;
            }
            let m = self.ndc(self.p.ui.mouse);
            let m = (m.0 * self.st.w as f32 * 0.5, m.1 * self.st.h as f32 * 0.5);
            let [eye, fwd, right, up] = self.v.frame();
            let k_proj = self.st.h as f32 * 0.5 / (self.v.fov.to_radians() * 0.5).tan();
            let at: Vec<(f32, f32)> = self.s.handles.iter().map(|h| {
                let d = self.s.body[h.v] - eye;
                let inv_z = k_proj / d.dot(fwd).max(0.01);
                (d.dot(right) * inv_z, d.dot(up) * inv_z)
            }).collect();
            let mut shown: Vec<usize> = Vec::with_capacity(at.len());
            let mut best: Option<(usize, f32)> = None;
            let fade = 1.0 - decay;
            for i in 0..at.len() {
                let (dx, dy) = (at[i].0 - m.0, at[i].1 - m.1);
                let d2 = dx * dx + dy * dy;
                // those of the part under the hand, and any close to it. From far away they would lie on each other: then the first ones win
                let want = self.s.show[0] && !busy && (hit.is_some() && self.over == Some(self.s.handles[i].part) || d2 < 4900.0) && shown.iter().all(|&k| {
                    let (sx, sy) = (at[k].0 - at[i].0, at[k].1 - at[i].1);
                    sx * sx + sy * sy > 225.0
                });
                if want {
                    shown.push(i);
                    if d2 < 400.0 && best.is_none_or(|b| d2 < b.1) {
                        best = Some((i, d2));
                    }
                }
                let to = if want { 1.0 } else { 0.0 };
                self.seen[i] += (to - self.seen[i]) * fade;
            }
            // not through the body
            self.hot = best.map(|b| b.0).filter(|i| {
                let p = self.s.body[self.s.handles[*i].v];
                self.s.d.hit(&self.s.body, eye, (p - eye).normalize()).is_none_or(|h| h.1 > eye.distance(p) - 0.015)
            });
            match self.hot {
                Some(i) => Some(self.s.handles[i].v),
                None => hit.map(|h| h.0),
            }
        }
        // metres of skin that a pull at this point takes along
        fn reach_at(&self, v: usize) -> f32 {
            let d = &self.s.d;
            let usual = self.hot.map_or([if d.pos[v].z > 0.06 { 0.022 } else { 0.045 }, 0.10, 0.06, 0.018, 0.09, 0.035][d.part_of(v)], |h| self.s.handles[h].reach);
            (usual * self.size).clamp(0.008, 0.30)
        }
        fn recipe(&mut self, part: usize) -> &mut Recipe {
            let own = if self.p.part > 0 { Some(self.p.part - 1) } else if self.s.c.own[part].is_some() { Some(part) } else { None };
            let base = self.s.c.base.clone();
            match own { Some(p) => self.s.c.own[p].get_or_insert(base), None => &mut self.s.c.base }
        }
        fn look_from(&mut self, i: usize) {
            let h = self.s.rest.height;
            let (yaw, pitch, at, dist) = [(0.0f32, 3.0f32, 0.54 * h, 2.85 * h), (35.0, 3.0, 0.54 * h, 2.85 * h), (90.0, 3.0, 0.54 * h, 2.85 * h), (180.0, 3.0, 0.54 * h, 2.85 * h), (12.0, 1.0, h - 0.115, 0.85), (20.0, 50.0, 0.75 * h, 2.2),
                (0.0, 2.0, h - 0.17, 1.35), (35.0, 4.0, h - 0.17, 1.35), (90.0, 2.0, h - 0.17, 1.35), (180.0, 2.0, h - 0.17, 1.35), (0.0, 62.0, h - 0.10, 1.35)][i];
            let (yaw, turn) = (yaw.to_radians(), std::f32::consts::TAU);
            self.film = None;
            // the short way round
            self.goal.yaw = yaw + ((self.v.yaw - yaw) / turn).round() * turn;
            (self.goal.pitch, self.goal.at, self.goal.dist) = (pitch.to_radians(), at, dist);
        }
        fn remember(&mut self) {
            self.back.push((self.s.c.clone(),self.s.cloth.worn,self.s.cloth.rack.shoes));
            self.spare = std::mem::take(&mut self.ahead);
            if self.back.len() > 200 {
                self.back.remove(0);
            }
        }
        // the hand lets go: before the person is swapped for another, whose list of dents may be shorter
        fn let_go(&mut self) {
            (self.grip, self.dent, self.stroke) = (None, None, None);
        }
        // what was remembered changed nothing after all: no empty undo step, and the redo list stays
        fn forget(&mut self) {
            self.back.pop();
            self.ahead = std::mem::take(&mut self.spare);
        }
        fn undo(&mut self, again: bool) {
            self.let_go();
            let (from, to) = if again { (&mut self.ahead, &mut self.back) } else { (&mut self.back, &mut self.ahead) };
            if let Some((c,outfit,shoes)) = from.pop() {
                to.push((self.s.c.clone(),self.s.cloth.worn,self.s.cloth.rack.shoes));
                self.s.cloth.worn=outfit;
                self.s.cloth.rack.shoes=shoes;
                self.s.flow();
                self.s.c = c;
                self.s.looks(&self.st);
                self.p.note = if again { "done again" } else { "undone" }.into();
            }
        }
        // the pulled point follows the mouse, a little of the way every picture
        fn tug(&mut self) {
            let now = self.p.ui.mouse;
            let (a, b) = match &self.grip { Some(g) => (self.ndc(now), self.ndc(g.2)), None => return };
            let [_, _, right, up] = self.v.frame();
            let th = (self.v.fov.to_radians() * 0.5).tan();
            let Some((g, from, _, dist)) = &mut self.grip else { return };
            let way = (right * (a.0 - b.0) * self.st.w as f32 / self.st.h as f32 + up * (a.1 - b.1)) * th * *dist;
            let turn = self.s.pose.r[self.s.d.bone_of(g.v)];
            g.goal = *from + (turn.inverse() * way).clamp_length_max(0.25);
            let (v, part, left) = (g.v, g.part, g.goal - self.s.rest.p[g.v]);
            match self.dent {
                Some(i) => {
                    let mut d = self.recipe(part).dents[i];
                    self.s.d.mold(&mut d, left, 0.45);
                    self.recipe(part).dents[i] = d;
                }
                None => {
                    let mut rec = self.recipe(part).clone();
                    let Some((g, ..)) = &self.grip else { return };
                    self.s.d.pull(g, self.s.rest.p[v], &mut rec, 0.45);
                    *self.recipe(part) = rec;
                }
            }
            self.shape = true;
        }
        fn act(&mut self, i: usize) {
            self.p.note.clear();
            if i != 4 {
                self.let_go();
                self.remember();
                self.s.flow();
            }
            match i {
                0 => self.s.random(),
                1 => self.s.mix_parts(),
                2 if self.p.part > 0 => self.s.c.own[self.p.part - 1] = None,
                2 => self.s.c.own = Default::default(),
                3 => {
                    self.s.c.base = self.s.d.recipe();
                    self.s.c.detail = DETAIL_DEFAULT;
                    self.s.c.own = Default::default();
                    self.s.skin_for();
                }
                4 => {
                    self.p.note = match save_keeping("characters/last.txt", &self.s.text(), &mut self.kept) {
                        // (for the game that is played, or was last, and for new ones: saves.rs)
                        Ok(said) => match crate::saves::made_for(std::path::Path::new(""), &crate::front::Settings::read().save) {
                            Ok(()) => said,
                            Err(e) => format!("{said}; no game could be told of it: {e}"),
                        },
                        Err(e) => format!("could not save: {}", e),
                    };
                }
                _ => match std::fs::read_to_string("characters/last.txt") {
                    Ok(t) => {
                        self.s.c.base = self.s.d.recipe();
                        self.s.c.detail = DETAIL_DEFAULT;
                        self.s.c.fiber = FIBER_DEFAULT;
                        self.s.c.hair_gravity=0.5;
                        self.s.cloth.worn.fill(None);
                        self.s.cloth.rack.shoes = None;
                        self.s.c.own = Default::default();
                        self.s.read(&t);
                        self.p.note = "loaded characters/last.txt".into();
                    }
                    Err(_) => {
                        self.forget();
                        self.p.note = "nothing saved yet".into();
                    }
                },
            }
            self.s.looks(&self.st);
            if self.p.part == 0 {
                (self.goal.at, self.goal.dist) = (0.54 * self.s.rest.height, 2.85 * self.s.rest.height);
            }
        }
        fn moved(&mut self, x: f32, y: f32) {
            let was = std::mem::replace(&mut self.p.ui.mouse, (x, y));
            let (dx, dy) = (x - was.0, y - was.1);
            if self.grip.is_some() || self.stroke.is_some() || self.driving {
                return;
            }
            match (self.p.drag, self.hold) {
                (Some(id), _) => self.slide(id),
                (_, Some(MouseButton::Left)) => {
                    self.goal.yaw -= dx * 0.008;
                    self.goal.pitch = (self.goal.pitch + dy * 0.006).clamp(-0.5, 1.3);
                }
                (_, Some(MouseButton::Middle)) => self.goal.lamp += dx * 0.5,
                (_, Some(_)) => self.goal.at = (self.goal.at + dy * 0.0005 * self.v.dist).clamp(0.0, 2.2),
                _ => {}
            }
        }
        fn down(&mut self, button: MouseButton) {
            // a second button while the skin is held could switch the part it is held on
            if self.driving || self.grip.is_some() {
                return;
            }
            if self.p.open && (self.p.ui.mouse.0 as usize) < ui::PW {
                self.press(button == MouseButton::Right);
            } else {
                if self.film.take().is_some() {
                    self.goal = self.v;
                    self.p.open = true; // filming hid it, as C brings it back
                }
                // with no haircut there is nothing to brush: say so, the drag only turns the view
                if button == MouseButton::Left && self.p.hair && self.p.tool > 0 && self.s.c.hair == 0 {
                    self.p.note = "pick a haircut first: the brushes work on hair".into();
                }
                if button == MouseButton::Left && self.p.hair && self.p.tool > 0 && self.s.c.hair > 0 {
                    if let Some(at) = self.brush_at() {
                        self.remember();
                        self.stroke = Some((at, 0.0));
                        if self.p.tool != 1 {
                            self.dab(at, Vec3::ZERO);
                        }
                        return;
                    }
                }
                if button == MouseButton::Left && self.s.was.is_none() && !self.p.hair && !self.p.desk.open {
                    if let Some(v) = self.feel(0.0) {
                        self.remember();
                        let dist = self.v.frame()[0].distance(self.s.body[v]);
                        let (g, reach, even) = (self.s.d.grip(&self.s.rest, v), self.reach_at(v), self.p.even);
                        self.dent = None;
                        if self.shift {
                            self.p.note = format!("whole shape: {}", self.s.d.grip_names(&g));
                        } else {
                            let l = &mut self.recipe(g.part).dents;
                            self.dent = Some(l.iter().position(|d| d.v == v && (d.reach - reach).abs() < 1e-4 && d.even == even).unwrap_or_else(|| {
                                l.push(human::Dent { v, by: Vec3::ZERO, reach, even });
                                l.len() - 1
                            }));
                            self.p.note = "wheel: more or less skin".into();
                        }
                        self.grip = Some((g, self.s.rest.p[v], self.p.ui.mouse, dist));
                        return;
                    }
                }
                self.hold = Some(button);
            }
        }
        fn press(&mut self, right: bool) {
            let (x, y) = self.p.ui.mouse;
            if y < TOP {
                return;
            }
            let Some((id, _, _)) = self.p.rows(&self.s).into_iter().find(|r| x >= r.1[0] && x < r.1[2] && y >= r.1[1] && y < r.1[3]) else { return };
            self.p.note.clear();
            self.typed();
            self.p.fine = None;
            let twice = self.p.tap.replace((id, std::time::Instant::now())).is_some_and(|t| t.0 == id && t.1.elapsed().as_millis() < 400);
            match id {
                Id::Room(i) => {
                    (self.p.room, self.p.part, self.p.scroll) = (i, 0, 0.0);
                    self.p.find.clear();
                    let h = self.s.rest.height;
                    self.film = None;
                    (self.goal.at, self.goal.dist) = [(0.54 * h, 2.85 * h), (h - 0.12, 1.0), (0.46 * h, 1.7), (0.06, 1.4), (h - 0.12, 1.0), (0.54 * h, 2.85 * h)][i];
                }
                Id::Find if right || x > ui::PW as f32 - 30.0 => {
                    self.p.find.clear();
                    self.p.scroll = 0.0;
                }
                Id::Find => self.p.typing = Some((Id::Find, String::new())),
                Id::Face(i) => {
                    self.remember();
                    self.p.start_face(&mut self.s, i);
                    self.shape = true;
                }
                Id::Part(i) => {
                    self.p.part = i;
                    self.p.scroll = 0.0;
                    self.p.find.clear();
                    // the view goes where the part is
                    let h = self.s.rest.height;
                    self.film = None;
                    (self.goal.at, self.goal.dist) = [(0.54 * h, 2.85 * h), (h - 0.12, 1.2), (0.62 * h, 2.3), (0.6 * h, 2.6), (0.46 * h, 1.7), (0.27 * h, 2.7), (0.06, 1.4)][i];
                }
                Id::Move(i) => self.s.go(i),
                Id::Fold(g) => {
                    if !self.p.folded.remove(&g) {
                        self.p.folded.insert(g);
                    }
                }
                Id::Act(i) => self.act(i),
                Id::Closet=>self.clothing_mode(),
                Id::Caption=>{},
                Id::Layer(i)=>{self.p.desk.layer=i; self.p.scroll=0.0;}
                Id::Page(i)=>{self.p.desk.page=i; self.p.scroll=0.0;}
                Id::Remove | Id::Wear(_) => {
                    self.remember();
                    let layer=self.p.desk.layer;
                    if let Some(i) = match id { Id::Wear(i) => i.checked_sub(cloth::WEARS.len()), _ => None } {
                        let name = cloth::cuts::CUTS[i].0;
                        match cloth::cuts::cage(name, layer) {
                            Some(g) => self.s.cloth.worn[layer] = Some(g),
                            None => {
                                let shoes = &mut self.s.cloth.rack.shoes;
                                *shoes = if *shoes == Some(i) { None } else { Some(i) };
                                self.s.reshape(); // (the soles lift them)
                            }
                        }
                    } else { self.s.cloth.worn[layer]=match id {
                        Id::Wear(i)=>Some(cloth::Garment::template(i,layer)),
                        _=>None
                    } };
                }
                Id::Load(i)=>{
                    let path=&self.p.desk.files[i];
                    let (old,shod)=(self.s.cloth.worn,self.s.cloth.rack.shoes);
                    match self.s.cloth.load_design(path) {
                        Ok(())=>{
                            self.p.note=format!("Wearing {}",path.file_name().unwrap().to_string_lossy());
                            let new=std::mem::replace(&mut self.s.cloth.worn,old);
                            let shoes=std::mem::replace(&mut self.s.cloth.rack.shoes,shod);
                            self.remember();
                            self.s.cloth.worn=new;
                            self.s.cloth.rack.shoes=shoes;
                            self.s.reshape();
                        }
                        Err(e)=>self.p.note=e.to_string()
                    }
                }
                Id::Tailor(i) => self.tailor(i),
                Id::Sew(i) if right => {
                    self.remember();
                    if let Some(g)=&mut self.s.cloth.worn[self.p.desk.layer] {g.reset(i);}
                }
                Id::Choice(..) | Id::Swatch(..) => {
                    self.remember();
                    if let Some(g)=&mut self.s.cloth.worn[self.p.desk.layer] {
                        match id {
                            Id::Choice(k,i,max)=>g.set(k,i as f32/max as f32),
                            Id::Swatch(k,i)=>for (j,v) in workbench::SWATCHES[i].into_iter().enumerate(){g.set(k+j,v);},
                            _=>{}
                        }
                    }
                }
                Id::See(i) => self.look_from(i),
                Id::Show(i) => self.s.show[i] = !self.s.show[i],
                Id::Even => self.p.even = !self.p.even,
                Id::Handed(k) => {
                    self.remember();
                    self.s.c.traits.left = k == 0;
                }
                Id::Hair => self.hair_mode(),
                Id::Drive => self.drive(true),
                Id::Still => self.p.still = !self.p.still,
                Id::Tool(i) => self.p.tool = i,
                Id::Do(i) => self.hair_act(i),
                Id::Cut(i) => {
                    self.remember();
                    self.s.c.wear(i);
                }
                Id::Flow(i) => {
                    self.remember();
                    self.s.c.style.way = groom::WAYS[i].1;
                }
                Id::Pick(4) => {
                    self.remember();
                    let n = groom::STYLES.len() + 1;
                    let v = (self.s.c.hair + if x < BAR.0 - 4.0 { n - 1 } else { 1 }) % n;
                    self.s.c.wear(v);
                }
                Id::Pick(i) => {
                    self.remember();
                    let l = &self.s.lists;
                    let n = [l.skins.len(), l.eyes.len(), l.brows.len(), l.lashes.len()][i];
                    let c = &mut self.s.c;
                    let v = match i {
                        0 => &mut c.skin,
                        1 => &mut c.eyes,
                        2 => &mut c.brows,
                        _ => &mut c.lashes,
                    };
                    *v = (*v + if x < BAR.0 - 4.0 { n - 1 } else { 1 }) % n;
                    self.s.looks(&self.st);
                }
                _ if right || twice && x < BAR.0 - 8.0 => {
                    // the brush is a tool, not part of the person: nothing to undo
                    if !matches!(id, Id::Brush(_)) {
                        self.remember();
                    }
                    let def = match id {
                        Id::Knob(i) => { let mut s = groom::STYLES[self.s.c.hair.max(1) - 1]; *s.knob(i) } // as the haircut came
                        _ => Panel::range(&self.s.d, id).2,
                    };
                    self.p.set(&mut self.s.c, id, def);
                    self.shape = true;
                    self.skin_follows(id);
                }
                _ if x > BAR.1 + 5.0 && Panel::hear(&self.s, id, 0.0).is_some() => self.p.typing = Some((id, String::new())),
                _ if x > BAR.0 - 8.0 => {
                    if !matches!(id, Id::Brush(_)) {
                        self.remember();
                    }
                    self.p.drag = Some(id);
                    self.slide(id);
                }
                _ => {}
            }
        }
    }
    impl ApplicationHandler for App {
        fn resumed(&mut self, el: &ActiveEventLoop) {
            let attrs = Window::default_attributes().with_title("DELTAENGINE creator").with_inner_size(winit::dpi::PhysicalSize::new(self.st.w, self.st.h));
            let win = Arc::new(el.create_window(attrs).unwrap());
            self.screen = Some(window::Screen::new(&self.st.gpu, win.clone(), &self.st.out));
            self.win = Some(win);
        }
        fn device_event(&mut self, _: &ActiveEventLoop, _: winit::event::DeviceId, ev: winit::event::DeviceEvent) {
            if let (true, winit::event::DeviceEvent::MouseMotion { delta }) = (self.driving, ev) {
                self.goal.yaw -= delta.0 as f32 * 0.0026;
                self.goal.pitch = (self.goal.pitch + delta.1 as f32 * 0.0020).clamp(-0.25, 1.2);
            }
        }
        fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
            if !matches!(ev, WindowEvent::RedrawRequested) {
                self.stale = true;
            }
            let over = self.p.open && (self.p.ui.mouse.0 as usize) < ui::PW;
            match ev {
                WindowEvent::CloseRequested => el.exit(),
                WindowEvent::CursorMoved { position, .. } => self.moved(position.x as f32, position.y as f32),
                WindowEvent::Touch(t) => match t.phase {
                    winit::event::TouchPhase::Started => {
                        self.p.ui.mouse = (t.location.x as f32, t.location.y as f32);
                        self.down(MouseButton::Left);
                    }
                    winit::event::TouchPhase::Moved => self.moved(t.location.x as f32, t.location.y as f32),
                    _ => (self.p.drag, self.hold, self.grip, self.stroke) = (None, None, None, None),
                },
                WindowEvent::MouseWheel { delta, .. } => {
                    let dy = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                    };
                    if let Some((g, ..)) = &self.grip {
                        // the hand opens or closes while it holds
                        let (part, k) = (g.part, 1.12f32.powf(dy));
                        self.size = (self.size * k).clamp(0.3, 4.0);
                        if let Some(i) = self.dent {
                            let d = &mut self.recipe(part).dents[i];
                            d.reach = (d.reach * k).clamp(0.008, 0.30);
                            self.shape = true;
                        }
                    } else if self.ctrl && !over && self.p.hair {
                        self.p.brush[0] = (self.p.brush[0] * 1.12f32.powf(dy)).clamp(0.010, 0.090);
                    } else if self.ctrl && !over {
                        self.size = (self.size * 1.12f32.powf(dy)).clamp(0.3, 4.0);
                    } else if over {
                        let end = self.p.rows(&self.s).last().map_or(0.0, |r| r.1[3]) + self.p.scroll;
                        let h = self.win.as_ref().map_or(self.st.h, |w| w.inner_size().height) as f32;
                        self.p.scroll = (self.p.scroll - dy * 54.0).clamp(0.0, (end - h + 12.0).max(0.0));
                    } else {
                        self.goal.dist = (self.goal.dist * 0.89f32.powf(dy)).clamp(0.45, 9.0);
                    }
                }
                WindowEvent::MouseInput { state: ElementState::Released, .. } => {
                    self.p.drag = None;
                    self.hold = None;
                    // the comb was put down and lifted again without drawing
                    if self.stroke.take().is_some() && self.back.last().is_some_and(|b| b.0.dabs.len() == self.s.c.dabs.len()) {
                        self.forget();
                    }
                    if let Some(g) = self.grip.take() {
                        // a click that pulled nothing
                        if g.2 == self.p.ui.mouse {
                            self.forget();
                        }
                        println!("pulled {} by {:.0} mm, {:.0} mm from the hand", self.s.d.grip_names(&g.0), self.s.rest.p[g.0.v].distance(g.1) * 1000.0, self.s.rest.p[g.0.v].distance(g.0.goal) * 1000.0);
                        self.p.note.clear();
                        self.recipe(g.0.part).dents.retain(|d| d.by.length_squared() > 1e-10);
                    }
                }
                WindowEvent::MouseInput { button, .. } => self.down(button),
                WindowEvent::Focused(false) if self.driving => self.drive(false),
                WindowEvent::ModifiersChanged(m) => (self.ctrl, self.shift) = (m.state().control_key(), m.state().shift_key()),
                WindowEvent::KeyboardInput { event, .. } if self.driving => {
                    if let PhysicalKey::Code(k) = event.physical_key {
                        if event.state == ElementState::Released {
                            self.keys.remove(&k);
                        } else if self.keys.insert(k) {
                            match k {
                                KeyCode::Escape | KeyCode::KeyG => self.drive(false),
                                KeyCode::KeyX => self.slow = !self.slow,
                                KeyCode::KeyQ => self.aside = !self.aside,
                                KeyCode::KeyV => self.path = !self.path,
                                KeyCode::KeyE => act::use_it(&mut self.s, None),
                                KeyCode::Space => { act::climb_it(&mut self.s); }
                                KeyCode::KeyC => { act::crouch_it(&mut self.s); }
                                KeyCode::KeyB => self.s.stage.doll = !self.s.stage.doll,
                                // T: the person is a real body (body.rs) or only a pose; N: a shove (Shift+N: hard knockdown)
                                KeyCode::KeyT => self.s.stage.bodies = !self.s.stage.bodies,
                                KeyCode::KeyN => if let Some(b) = &mut self.s.stage.body { b.poke(if self.shift { 1150.0 } else { 480.0 }) },
                                _ => {}
                            }
                        }
                    }
                }
                // a number or a name is being typed: the keys mean letters now
                WindowEvent::KeyboardInput { event, .. } if self.p.typing.is_some() => {
                    if event.state == ElementState::Pressed {
                        let search = self.p.typing.as_ref().is_some_and(|t| t.0 == Id::Find);
                        match event.physical_key {
                            PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) => self.typed(),
                            PhysicalKey::Code(KeyCode::Escape) => {
                                self.p.typing = None;
                                if search { self.p.find.clear(); }
                            }
                            k => if let Some((_, t)) = &mut self.p.typing {
                                let t = if search { &mut self.p.find } else { t };
                                if k == PhysicalKey::Code(KeyCode::Backspace) {
                                    t.pop();
                                } else if t.chars().count() < if search { 30 } else { 6 } {
                                    t.extend(event.text.iter().flat_map(|t| t.chars()).filter(|c| !c.is_control()));
                                }
                                self.p.scroll = if search { 0.0 } else { self.p.scroll };
                            }
                        }
                    }
                }
                WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && !event.repeat => {
                    if let PhysicalKey::Code(k) = event.physical_key {
                        match k {
                            KeyCode::KeyF if self.ctrl => if !self.p.hair && !self.p.desk.open {
                                (self.p.open, self.p.scroll, self.p.typing) = (true, 0.0, Some((Id::Find, String::new())));
                            },
                            KeyCode::KeyG => self.drive(true),
                            // out of the hair creator or the workshop first: quitting from there would lose the work by surprise
                            KeyCode::Escape if self.p.desk.open => self.clothing_mode(),
                            KeyCode::Escape if self.p.hair => self.hair_mode(),
                            KeyCode::Escape => el.exit(),
                            KeyCode::Tab => self.p.open = !self.p.open,
                            KeyCode::KeyZ if self.ctrl => self.undo(false),
                            KeyCode::KeyY if self.ctrl => self.undo(true),
                            KeyCode::KeyC => {
                                self.goal = self.v;
                                self.film = if self.film.is_some() { None } else { Some(0.0) };
                                self.p.open = self.film.is_none();
                            }
                            KeyCode::KeyF => self.goal.lens = if self.goal.lens > 0.0 { 0.0 } else { 0.8 },
                            KeyCode::KeyH => self.hair_mode(),
                            KeyCode::KeyT => self.clothing_mode(),
                            KeyCode::KeyP => self.s.show[0] = !self.s.show[0],
                            KeyCode::KeyE => self.p.even = !self.p.even,
                            KeyCode::KeyV => {
                                // one view after the other, then plain skin again
                                let now = (1..6).find(|i| self.s.show[*i]).unwrap_or(0);
                                self.s.show[1..].fill(false);
                                if now < 5 {
                                    self.s.show[now + 1] = true;
                                }
                            }
                            KeyCode::KeyR => self.act(0),
                            KeyCode::KeyM => self.act(1),
                            KeyCode::F5 => self.act(4),
                            KeyCode::F9 => self.act(5),
                            KeyCode::Digit1 => self.s.go(0),
                            KeyCode::Digit2 => self.s.go(1),
                            KeyCode::Digit3 => self.s.go(2),
                            KeyCode::Digit4 => self.s.go(3),
                            KeyCode::Digit5 => self.s.go(4),
                            KeyCode::Digit6 => self.s.go(6),
                            _ => {}
                        }
                    }
                }
                WindowEvent::RedrawRequested => {
                    let now = Instant::now();
                    let dt = (now - self.last).as_secs_f32().min(0.05);
                    self.last = now;
                    self.tug();
                    if std::mem::take(&mut self.shape) {
                        self.s.reshape();
                    }
                    self.s.hairdo(&self.st);
                    self.groom(dt);
                    if self.driving {
                        self.steer();
                    }
                    let ease = |a: f32, b: f32, speed: f32| a + (b - a) * (1.0 - (-dt * speed).exp());
                    self.rate = ease(self.rate, if self.grip.is_some() { 0.06 } else { 1.0 }, 7.0);
                    let up = self.s.act.up;
                    self.s.step(dt * self.rate);
                    if self.driving {
                        self.trail();
                    }
                    // the camera goes up and down with them
                    let up = self.s.act.up - up;
                    (self.goal.at, self.v.at) = (self.goal.at + up, self.v.at + up);
                    self.s.floor = ease(self.s.floor, self.driving as u32 as f32, 5.0);
                    self.goal.on = self.s.place.into();
                    let on = [ease(self.v.on[0], self.goal.on[0], 16.0), ease(self.v.on[1], self.goal.on[1], 16.0)];
                    self.s.shift = ease(self.s.shift, if self.p.open { ui::PW as f32 / self.st.w as f32 } else { 0.0 }, 6.0);
                    // the camera glides after the hand; filming, it follows its shots
                    match &mut self.film {
                        Some(t) => {
                            *t += dt;
                            self.v = View { on: self.goal.on, ..film_view(*t, self.s.rest.height) };
                        }
                        None => self.v = View { on, ..self.v.mix(&self.goal, 1.0 - (-dt * if self.driving { 22.0 } else { 9.0 }).exp()) },
                    }
                    let felt = self.feel(dt);
                    let at = self.grip.as_ref().map(|g| g.0.v).or(felt);
                    self.s.reach = match (&self.grip, at) {
                        _ if self.shift && self.grip.is_none() => 0.0,
                        (Some(g), _) => { let part = g.0.part; self.dent.map_or(0.0, |i| self.recipe(part).dents[i].reach) }
                        (None, Some(v)) => self.reach_at(v),
                        _ => self.s.reach,
                    };
                    let held = self.grip.as_ref().map(|g| format!("{:.0} mm", self.s.rest.p[g.0.v].distance(g.1) * 1000.0));
                    let (hot, part) = (if self.grip.is_some() { None } else { self.hot }, self.over);
                    if (self.p.desk.open && self.p.desk.page==4 || self.p.sees_tapes()) && self.s.said.0!=self.s.made {
                        self.stale = true;
                        self.s.tapes=marks::tapes(&self.s.d,&self.s.rest,&self.s.hang);
                        self.s.said.0=self.s.made;
                    }
                    self.s.overlay(&self.st, &mut self.p.ui, &self.seen, hot, part, held);
                    self.hover = ease(self.hover, if self.grip.is_some() { 1.6 } else if at.is_some() { 0.7 } else { 0.0 }, 12.0);
                    let spot = at.map_or(self.s.pick.truncate(), |v| self.s.body[v]);
                    let spot = if self.s.pick.w > 0.05 { self.s.pick.truncate().lerp(spot, 1.0 - (-dt * 25.0).exp()) } else { spot };
                    self.s.pick = spot.extend(if self.hover > 0.01 { self.hover } else { 0.0 });
                    // no wall between the camera and the person
                    let mut v = self.v;
                    if self.driving {
                        let [eye, look, ..] = v.frame();
                        let mid = eye + look * v.dist;
                        if let Some(p) = self.s.stage.ray(mid, -look, v.dist + 0.15) {
                            v.dist = (p.distance(mid) - 0.15).max(0.45);
                        }
                    }
                    self.st.draw(&self.s, &v, self.s.clock);
                    if let (Some(sc), Some(w)) = (self.screen.as_mut(), self.win.as_ref()) {
                        let sz = w.inner_size();
                        if sc.fit(&self.st.gpu, sz.width, sz.height) || self.stale {
                            let (p, s, info) = (&mut self.p, &self.s, &self.info);
                            sc.set_panel(&self.st.gpu, |b, w, h| p.draw(b, w, h, s, info));
                            self.stale = false;
                        }
                        sc.show(&self.st.gpu);
                        w.request_redraw();
                    }
                    wait(&self.st.gpu);
                    self.acc += dt;
                    self.n += 1;
                    if self.acc > 0.5 {
                        self.info = if self.p.hair { format!("{:.0} fps   Shift: the opposite   Ctrl+wheel: brush size", self.n as f32 / self.acc) } else { format!("{:.0} fps   {:.0} cm   Click a number to type it", self.n as f32 / self.acc, self.s.rest.height * 100.0) };
                        (self.acc, self.n, self.stale) = (0.0, 0, true);
                    }
                }
                _ => {}
            }
        }
    }
    let el = EventLoop::new().unwrap();
    el.set_control_flow(ControlFlow::Poll);
    let goal = v;
    let seen = vec![0.0; s.handles.len()];
    let mut app = App { stroke: None, dent: None, seen, hot: None, over: None, size: 1.0, shift: false, st, s, v, goal, film: None, grip: None, hover: 0.0, rate: 1.0, back: vec![], ahead: vec![], spare: vec![], ctrl: false, p: Panel::new(), win: None, screen: None, stale: true, shape: false, hold: None, last: Instant::now(), acc: 0.0, n: 0, info: String::new(), driving: false, keys: HashSet::new(), kept: HashSet::new(), slow: false, aside: false, path: true };
    el.run_app(&mut app).unwrap();
}

#[cfg(test)]
mod save_tests {
    use super::*;

    #[test]
    fn a_save_replaces_the_old_one_and_leaves_nothing_beside_it() {
        let dir = std::env::temp_dir().join(format!("treeworld-save-{}", std::process::id()));
        let file = dir.join("sub/last.txt");
        let path = file.to_str().unwrap();
        save_text(path, "a long first save\n").unwrap();
        save_text(path, "short\n").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "short\n");
        assert_eq!(std::fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_file_from_before_this_run_is_kept_through_later_saves() {
        let dir = std::env::temp_dir().join(format!("treeworld-before-{}", std::process::id()));
        let file = dir.join("last.txt");
        let path = file.to_str().unwrap();
        let mut kept = HashSet::new();
        save_text(path, "mine\n").unwrap();
        assert!(save_keeping(path, "new one\n", &mut kept).unwrap().ends_with("last.before.txt"));
        save_keeping(path, "newer\n", &mut kept).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("last.before.txt")).unwrap(), "mine\n");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "newer\n");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
