// The blank room's furniture, for people to use (act.rs): things to pick up from the floor, a table and a high shelf, stairs, ledges and a wall
// to climb, and a door with a handle. Blocks stand still and are known to the shader; things and the door are real bodies (phys.rs): they
// fall, roll, stack and push each other. act.rs moves what a hand holds by writing `at`, `rot`, `held` (the door: `angle`, `held`) as before;
// `Stage::step` hands that to the world and reads back where everything is.
use crate::pipes::Keeps;
use super::goods::{self, Kind, Look, Place};
use super::Scene;
use crate::props::{snap, Debris, Grown, Taken};
use glam::{Quat, Vec2, Vec3};
#[path = "phys.rs"]
pub mod phys;
#[path = "body.rs"]
pub mod body;

#[derive(Clone, Copy)]
pub struct Block {
    pub lo: Vec3,
    pub hi: Vec3,
    pub tint: [f32; 3],
}
#[derive(Clone, Copy, Debug)]
pub enum Shape {
    Can(f32, f32), // radius, half its height
    Ball(f32),
    Crate(Vec3), // half its size
    Stick(Vec3), // half its size too, but a hand goes round it (Kind::grip)
    Stone(Vec3), // uneven, inside such a box
}
impl Shape {
    // how far its middle is above what it lies on
    pub fn half(&self) -> f32 {
        match self { Shape::Can(_, h) => *h, Shape::Ball(r) => *r, Shape::Crate(h) | Shape::Stick(h) | Shape::Stone(h) => h.y }
    }
    // half of what it measures each way
    pub fn size(&self) -> Vec3 {
        match *self { Shape::Can(r, h) => Vec3::new(r, h, r), Shape::Ball(r) => Vec3::splat(r), Shape::Crate(h) | Shape::Stick(h) | Shape::Stone(h) => h }
    }
    // for the world of bodies
    fn form(&self) -> phys::Form {
        match *self {
            Shape::Can(r, h) => phys::Form::Can(r, h),
            Shape::Ball(r) => phys::Form::Ball(r),
            Shape::Crate(h) => phys::Form::Box(h),
            Shape::Stick(h) => phys::Form::Box(h.max(Vec3::splat(0.016))),
            Shape::Stone(h) => phys::Form::Box(h * Vec3::new(0.80, 0.92, 0.80)),
        }
    }
}
// What is known of a piece of a broken branch: only litter may go when a place is wanted
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Had {
    #[default]
    Unknown, // nobody noted it down: a game from before. Only other pieces take its place, as they did then
    Scrap,   // broke off and lies where it came to rest
    Kept,    // somebody has had it in hand, dragged or shoved it: it stays
}
#[derive(Clone, Copy)]
pub struct Item {
    pub kind: Kind,
    pub place: Place, // lies about, in a hand, in a bag, on the back
    pub home: Option<super::stores::Home>, // it is still where the people of a house put it
    pub seen: bool,   // they have looked into it
    pub still: bool,  // lies as it grew: nobody has touched it, it needs no body yet
    pub had: Had,
    pub tow: Option<(Vec3, Vec3, f32)>, // somebody pulls at it: the place they hold, how fast that is to go, with how many newtons
    pub shape: Shape,
    pub at: Vec3,
    pub rot: Quat,
    pub v: Vec3,
    tint: [f32; 3],
    pub shown: (Vec3, Quat), // where it is drawn: between two steps of the world
    thrown: Option<(Vec3, f32)>, // it flies off somebody: how fast it turns, and for how long it touches nobody
}
impl Item {
    pub fn new(kind: Kind, shape: Shape, at: Vec3, tint: [f32; 3]) -> Item {
        Item { kind, place: Place::Loose, home: None, seen: false, still: false, had: Had::Unknown, tow: None, shape, at, rot: Quat::IDENTITY, v: Vec3::ZERO, tint, shown: (at, Quat::IDENTITY), thrown: None }
    }
    pub fn held(&self) -> bool {
        self.place == Place::Hand
    }
    pub fn loose(&self) -> bool {
        self.place == Place::Loose
    }
    // nobody walks through it
    pub fn solid(&self) -> Option<Vec3> {
        match self.shape { Shape::Crate(h) => Some(h), Shape::Stone(h) if h.y > 0.12 => Some(h * 0.8), _ => None }
    }
}
// The leaf turns about `hinge`; shut, it runs from there along `along`. Opening, it swings towards `away`
#[derive(Clone, Copy)]
pub struct Door {
    pub key: Option<crate::inside::Key>, // in the world: which door of which house this is
    pub y: f32,                          // the floor it stands on
    pub hinge: Vec2,
    pub along: Vec2,
    pub away: Vec2,
    pub angle: f32, // radians open
    pub speed: f32,
    pub lever: f32, // radians pressed down
    pub held: bool,
    had: bool, // held in the last picture, so what became of it is still to be told
    rest: f32, // seconds nobody touched it
    shown: f32, // the angle it is drawn at
}
pub const LEAF: (f32, f32, f32) = (0.88, 2.04, 0.022); // width, height, half its thickness
pub const SPINDLE: (f32, f32) = (0.81, 1.03); // the axle of the handle: from the hinge, above the floor
pub const LEVER: (f32, f32) = (0.125, 0.062); // how long the lever is, how far it stands off the middle of the leaf
impl Door {
    fn way(&self) -> Vec2 {
        let (s, c) = self.angle.sin_cos();
        self.along * c + self.away * s
    }
    // a place on the leaf: along it from the hinge, above the floor, out of it (positive: on the side it opens away from)
    pub fn at(&self, x: f32, y: f32, out: f32) -> Vec3 {
        let w = self.way();
        let n = self.face();
        let p = self.hinge + w * x + n * out;
        Vec3::new(p.x, self.y + y, p.y)
    }
    // square to the leaf, towards where a person who pushes it stands
    pub fn face(&self) -> Vec2 {
        let (s, c) = self.angle.sin_cos();
        self.along * s - self.away * c
    }
    // the middle of the grip of the lever, and which way it runs; side: 1 on the pushing side, -1 on the other
    pub fn grip(&self, side: f32) -> (Vec3, Vec3) {
        let w = self.way();
        let (sl, cl) = self.lever.sin_cos();
        let dir = -Vec3::new(w.x, 0.0, w.y) * cl - Vec3::Y * sl;
        (self.at(SPINDLE.0, SPINDLE.1, LEVER.1 * side) + dir * LEVER.0 * 0.62, dir)
    }
}
pub struct Stage {
    pub on: bool,
    pub world_mode: bool,              // true when running inside the big forest world (terrain_h + tree trunks instead of blank room)
    pub trunks: Vec<(Vec3, f32, f32)>, // nearby tree trunks in world mode: (base_pos, radius, height)
    pub trunks_dirty: bool,
    walls_seen: u32, // how many houses had rooms when the walls were last given to the physics
    pub debris: Vec<crate::props::Debris>, // nearby solid rocks, stumps, fallen logs, boulders in world mode
    pub debris_dirty: bool,
    pub others: Vec<Vec3>, // the feet of people nobody here holds, for the doors
    pub second: bool, // the second player's: the doors have been moved for both by the first
    lent: Vec<(usize, Place, (Vec3, Quat))>, // what this person has with them, while the other one's turn is on
    theirs_at: Option<Vec2>, // round here things are moved in the first player's world, not in this one
    pub tramples: bool, // they run: branches are nothing to step over, they break (`trample`)
    terrain_at: Vec2,                  // centre of the current Rapier heightfield patch
    terrain_half: f32,                 // and half the side of that patch: the one for a group is larger
    pub doll: bool, // a mannequin instead of the person
    pub blocks: Vec<Block>,
    pub items: Vec<Item>,
    pub stores: super::stores::Stores, // the houses that have their things
    pub grown: Vec<Grown>, // what those of them look like that come out of the forest (Look::Forest)
    pub taken: Vec<Taken>, // where they grew
    pub unread: Vec<crate::saves::Thing>, // of the saved game: what there is no knowing how to make; it goes into the next one as it came
    pub steady: f32, // 1: somebody holds on to a tree or a rock, not easily pushed over (body.rs)
    pub door: Door,
    pub tall: f32, // how high the person is now: what hangs higher is not in their way
    real: Option<Box<Real>>, // the bodies of all this, made at the first step
    pub bump: Vec2,                    // how fast they just walked into a wall, and which way, m/s (act.rs says, body.rs wakes on it)
    pub tumble: Option<Vec3>,          // they fall, this fast, and will not land on their feet (act.rs says, body.rs falls)
    pub bodies: bool,                  // the person is a real body (body.rs); off, they are only a pose
    pub body: Option<Box<body::Body>>,
    cues: Vec<(f32, usize, Vec3)>, // the test pile: at this second the thing gets this speed
    age: f32,
}
// What the world of bodies holds for the room, and what it said last: whatever differs from that, somebody else has changed
struct Real {
    w: phys::World,
    items: Vec<Option<Thing>>, // whatever is near and not packed away has a body
    door: Option<(phys::Id, f32, f32, bool)>,       // body; angle, speed as read back; was held (None in world_mode)
    side: f32,                                      // opening turns the leaf this way round the upright axis
    walls_at: Vec2,                                 // where the walls and floors of houses were last taken round
}
// walls and floors of houses are solid this far round the middle they were taken round
const SOLID: f32 = 9.0;
// a thing in a house farther from there has no floor under it for the physics
fn floorless(walls_at: Vec2, at: Vec3, indoors: impl Fn(Vec2, f32) -> bool) -> bool {
    let p = Vec2::new(at.x, at.z);
    p.distance(walls_at) > SOLID && indoors(p, at.y)
}
struct Thing {
    id: phys::Id,
    said: (Vec3, Quat, Vec3), // place, turn, speed as read back
    held: bool,
    ghost: f32, // nobody's body touches it for so long: somebody has just let go of it and is still in its way
    kg: f32,
    size: Vec3,
}
// the cell of the forest something grew in
fn home_cell(d: &Debris) -> glam::IVec2 {
    crate::props::cell(d.slot, crate::world::to_abs2(Vec2::new(d.pos.x, d.pos.z)).as_vec2())
}
// which way a branch or a log is long, and whether it is one that breaks
fn long_way(half: Vec3) -> Vec3 {
    if half.x > half.z { Vec3::X } else { Vec3::Z }
}
fn brittle(d: &Debris) -> bool {
    d.kind == 1 && snap::breaks(d.grown.mesh)
}
// a broken piece this far off may go: its place is wanted
const FAR: f32 = 18.0;
const DOOR_KG: f32 = 25.0;
const WOOD: [f32; 3] = [0.34, 0.25, 0.17];
const GREY: [f32; 3] = [0.27, 0.28, 0.30];
const EDGE: [f32; 3] = [0.36, 0.30, 0.20];
impl Default for Stage {
    fn default() -> Stage {
        let mut b: Vec<Block> = Vec::new();
        let mut put = |x: (f32, f32), y: (f32, f32), z: (f32, f32), tint: [f32; 3]| b.push(Block { lo: Vec3::new(x.0, y.0, z.0), hi: Vec3::new(x.1, y.1, z.1), tint });
        // a table
        put((-3.3, -1.9), (0.72, 0.76), (1.9, 2.6), WOOD);
        for (x, z) in [(-3.26, 1.94), (-1.98, 1.94), (-3.26, 2.52), (-1.98, 2.52)] {
            put((x, x + 0.04), (0.0, 0.72), (z, z + 0.04), GREY);
        }
        // shelves: 0.42, 1.10 and 1.80 high
        for y in [0.40, 1.08, 1.78] {
            put((-3.3, -1.9), (y, y + 0.02), (4.9, 5.22), WOOD);
        }
        for (x, z) in [(-3.34, 4.9), (-1.9, 4.9), (-3.34, 5.18), (-1.9, 5.18)] {
            put((x, x + 0.04), (0.0, 1.95), (z, z + 0.04), GREY);
        }
        // the wall with the door in it
        put((-1.5, -0.45), (0.0, 2.4), (7.0, 7.12), GREY);
        put((0.45, 1.5), (0.0, 2.4), (7.0, 7.12), GREY);
        put((-0.45, 0.45), (2.06, 2.4), (7.0, 7.12), GREY);
        // stairs up to a landing, with a stand on it
        for i in 0..4 {
            put((2.4, 3.8), (0.0, 0.17 * (i + 1) as f32), (1.5 + 0.30 * i as f32, 1.5 + 0.30 * (i + 1) as f32 + if i == 3 { 1.4 } else { 0.0 }), GREY);
        }
        put((2.9, 3.3), (0.68, 1.48), (3.45, 3.75), EDGE);
        // ledges to climb: knee, hip and over the head; a wall to get over
        put((2.4, 3.8), (0.0, 0.55), (6.0, 7.2), EDGE);
        put((4.6, 6.0), (0.0, 1.05), (6.0, 7.4), EDGE);
        put((6.8, 8.4), (0.0, 1.95), (6.0, 7.6), EDGE);
        put((-7.5, -5.0), (0.0, 0.90), (4.0, 4.20), EDGE);
        // a beam to creep under
        put((-1.3, 1.3), (1.27, 1.55), (-4.6, -4.35), EDGE);
        for x in [-1.42, 1.30] {
            put((x, x + 0.12), (0.0, 1.55), (-4.6, -4.35), GREY);
        }
        let it = |name, shape: Shape, x: f32, on: f32, z: f32, tint| {
            let kg = match shape { Shape::Ball(r) => 650.0 * 4.19 * r * r * r, Shape::Crate(h) => 280.0 * h.x * h.y * h.z * 8.0, _ => 0.4 };
            Item::new(Kind::plain(name, kg, shape.size().element_product() * 8000.0), shape, Vec3::new(x, on + shape.half(), z), tint)
        };
        // ROOM_PILE=1: a tower of crates, a heavy ball rolled into it and more crates falling on what is left (out/bark/pile.sh films it)
        let mut pile: Vec<Item> = Vec::new();
        let mut cues = Vec::new();
        if std::env::var("ROOM_PILE").is_ok() {
            let size = Vec3::new(0.17, 0.12, 0.13);
            for (row, n) in [4, 3, 2, 1].into_iter().enumerate() {
                for k in 0..n {
                    pile.push(it("box", Shape::Crate(size), -1.6 + 0.36 * (k as f32 - (n - 1) as f32 * 0.5), 0.24 * row as f32, 0.0, [0.40 + 0.02 * row as f32, 0.27, 0.14]));
                }
            }
            for k in 0..3 {
                pile.push(it("box", Shape::Crate(size), -1.6, 0.96 + 0.24 * k as f32, 0.0, [0.46, 0.31, 0.15]));
            }
            cues.push((3.2, 8 + pile.len(), Vec3::new(0.0, 0.0, -6.0)));
            pile.push(it("boulder", Shape::Ball(0.16), -1.55, 0.0, 5.5, [0.30, 0.31, 0.33]));
            for k in 0..6 {
                let mut c = it("box", Shape::Crate(size), -1.9 + 0.13 * k as f32, 3.0 + 0.3 * k as f32, -0.1 + 0.05 * (k % 3) as f32, [0.36, 0.24, 0.13]);
                c.rot = Quat::from_euler(glam::EulerRot::XYZ, 0.4 * k as f32, 0.9, 0.3 * k as f32);
                cues.push((4.6 + 0.4 * k as f32, 8 + pile.len(), Vec3::new(0.0, -0.5, 0.0)));
                pile.push(c);
            }
        }
        Stage {
            on: false,
            world_mode: false,
            trunks: Vec::new(),
            trunks_dirty: false,
            walls_seen: 0,
            debris: Vec::new(),
            debris_dirty: false,
            others: vec![], second: false, lent: vec![], theirs_at: None,
            tramples: false,
            terrain_at: Vec2::splat(1.0e9),
            terrain_half: 0.0,
            doll: false,
            blocks: b,
            stores: Default::default(),
            grown: Vec::new(),
            taken: Vec::new(),
            unread: Vec::new(),
            steady: 0.0,
            items: vec![
                it("can", Shape::Can(0.033, 0.058), 0.9, 0.0, 2.0, [0.60, 0.10, 0.07]),
                it("ball", Shape::Ball(0.038), -0.5, 0.0, 2.9, [0.55, 0.50, 0.08]),
                it("crate", Shape::Crate(Vec3::new(0.17, 0.12, 0.13)), 0.4, 0.0, 4.4, [0.42, 0.28, 0.14]),
                it("jar", Shape::Can(0.038, 0.065), -2.5, 0.76, 2.10, [0.10, 0.34, 0.42]),
                it("tin", Shape::Can(0.036, 0.050), -2.3, 1.80, 5.02, [0.14, 0.40, 0.20]),
                it("apple", Shape::Ball(0.036), -2.8, 0.42, 5.02, [0.50, 0.08, 0.06]),
                it("cup", Shape::Can(0.037, 0.048), -2.75, 1.10, 5.02, [0.60, 0.58, 0.54]),
                it("flask", Shape::Can(0.030, 0.085), 3.1, 1.48, 3.56, [0.12, 0.22, 0.50]),
            ].into_iter().chain(pile).collect(),
            door: Door { key: None, y: 0.0, hinge: Vec2::new(0.44, 7.06), along: -Vec2::X, away: Vec2::Y, angle: 0.0, speed: 0.0, lever: 0.0, held: false, had: false, rest: 0.0, shown: 0.0 },
            tall: 1.5,
            real: None,
            bump: Vec2::ZERO,
            tumble: None,
            bodies: std::env::var("BODY").map_or(true, |v| v != "0"), // always, unless switched off
            body: None,
            cues,
            age: 0.0,
        }
    }
}
// something across the way: from where to where (metres from here), how high over the ground there, where its top is
#[derive(Clone, Copy, Debug)]
pub struct Hurdle {
    pub near: f32,
    pub far: f32,
    pub high: f32,
    pub top: f32,
}
impl Stage {
    // switch into endless forest world mode: remove blank-room furniture, use world terrain_h + nearby tree trunks & debris
    pub fn enter_world(&mut self) {
        self.on = true;
        self.world_mode = true;
        self.blocks.clear();
        (self.items, self.grown, self.taken) = (Vec::new(), Vec::new(), Vec::new());
        self.stores = Default::default();
        self.unread.clear();
        self.cues.clear();
        self.real = None;
        self.body = None;
        self.terrain_at = Vec2::splat(1.0e9);
        self.trunks_dirty = true;
        self.debris_dirty = true;
    }
    #[cfg(test)]
    pub fn afresh(&mut self) {
        (self.items, self.real, self.body, self.terrain_at) = (Vec::new(), None, None, Vec2::splat(1e9));
    }
    // what lies at the beginning, around somebody who stands at `at` and faces `way`
    pub fn lay_out(&mut self, at: Vec2, way: f32) {
        let (f, r) = (Vec2::new(way.sin(), way.cos()), Vec2::new(-way.cos(), way.sin()));
        for (name, x, z) in goods::START {
            let Some((kind, shape, tint)) = goods::ware(name) else { continue };
            let wide = shape.size().x.max(shape.size().z);
            // the nearest place to the one meant that is free
            let p = (0..90).map(|k| { let (a, d) = (k as f32 * 2.4, (k as f32).sqrt() * 0.16); at + f * z + r * x + Vec2::new(a.cos(), a.sin()) * d }).find(|p| {
                self.out(*p, crate::world::terrain_h(p.x, p.y) - 0.3, wide + 0.05).length() < 1e-3 && self.world_surface(*p, 1.0e9) < crate::world::terrain_h(p.x, p.y) + 0.05 && self.items.iter().all(|i| { let s = i.shape.size(); Vec2::new(i.at.x, i.at.z).distance(*p) > wide + s.x.max(s.z) + 0.04 })
            });
            let Some(p) = p else { continue };
            let mut i = Item::new(kind, shape, Vec3::new(p.x, crate::world::terrain_h(p.x, p.y) + shape.half() + 0.03, p.y), tint);
            i.rot = Quat::from_rotation_y(x * 3.1 + z * 1.7);
            i.shown = (i.at, i.rot);
            self.items.push(i);
        }
    }
    // a branch or a stone of the forest as a thing that could be taken. None: that is rooted to the spot
    pub fn as_item(&self, d: &crate::props::Debris) -> Option<Item> {
        if !matches!(d.kind, 1 | 2 | 5 | 6) {
            return None;
        }
        let (name, kg) = goods::forest(d.kind, d.half, d.grown.solid);
        let wood = d.kind < 3;
        let along = if d.half.x > d.half.z { Vec3::X } else { Vec3::Z };
        let litres = if wood { d.grown.solid * 1000.0 * 4.0 + d.half.max_element() * 2.0 } else { kg / 2.6 * 1.3 };
        // a log is as thick as it is, a branch is a stick with twigs
        let shape = if wood { Shape::Stick(d.half) } else { Shape::Stone(d.half) };
        let grip = if wood { Some((d.grown.grip.0, along, d.grown.grip.1)) } else { None };
        let mut i = Item::new(Kind { look: Look::Forest(0), grip, ..Kind::plain(name, kg, litres) }, shape, d.pos, [0.0; 3]);
        (i.rot, i.shown, i.still) = (d.rot, (d.pos, d.rot), true);
        Some(i)
    }
    // it is taken out of the forest: from now on it is a thing like any other. `used`: things that are spoken of by their number
    pub fn lift(&mut self, slot: u32, used: &[usize]) -> Option<usize> {
        let k = self.debris.iter().position(|d| d.slot == slot)?;
        let mut i = self.as_item(&self.debris[k])?;
        // a new place at the end of the list, or, when there is none, that of a broken piece far behind
        let old = if self.grown.len() >= crate::props::LOOSE as usize { Some(self.spare(self.debris[k].pos, used)?) } else { None };
        i.kind.look = Look::Forest(old.map_or(self.grown.len() as u32, |o| o.1));
        let d = self.debris.remove(k);
        self.debris_dirty = true;
        self.taken.push(Taken { slot, tag: d.tag, cell: home_cell(&d) });
        if let Some((at, n)) = old {
            (self.grown[n as usize], self.items[at]) = (d.grown, i);
            return Some(at);
        }
        self.grown.push(d.grown);
        self.items.push(i);
        Some(self.items.len() - 1)
    }
    // the farthest litter from here: which thing it is, and its place among what was taken out of the forest
    fn spare(&self, from: Vec3, used: &[usize]) -> Option<(usize, u32)> {
        self.items.iter().enumerate().filter_map(|(i, t)| match t.kind.look {
            Look::Forest(g) if t.had == Had::Scrap && t.loose() && t.tow.is_none() && !used.contains(&i) => Some((t.at.distance(from), i, g)),
            _ => None,
        }).filter(|o| o.0 > FAR).max_by(|a, b| a.0.total_cmp(&b.0)).map(|o| (o.1, o.2))
    }
    // what of it stops a body: not what they run through
    fn hard(&self) -> Vec<Debris> {
        self.debris.iter().filter(|d| !self.tramples || !brittle(d)).copied().collect()
    }
    // they run now, or no longer do
    pub fn trampling(&mut self, on: bool) {
        self.debris_dirty |= on != self.tramples && self.debris.iter().any(brittle);
        self.tramples = on;
    }
    // has it a world of bodies of its own (other people share the player's)
    pub fn owns(&self) -> bool {
        self.real.is_some()
    }
    // Somebody as fast as this, with their feet here, runs into what breaks: how many branches did. `reach`: how far from the middle of them
    pub fn trample(&mut self, p: Vec3, v: Vec3, reach: f32) -> usize {
        let (me, go) = (Vec2::new(p.x, p.z), Vec2::new(v.x, v.z));
        let hit: Vec<(u32, f32)> = self.debris.iter().filter(|d| brittle(d)).filter_map(|d| {
            let long = d.rot * (long_way(d.half) * d.half.max_element() * 0.95);
            let l = Vec2::new(long.x, long.z);
            // the nearest place along it
            let u = ((me - Vec2::new(d.pos.x, d.pos.z)).dot(l) / l.length_squared().max(1e-6)).clamp(-1.0, 1.0);
            let q = d.pos + long * u;
            let gap = Vec2::new(q.x, q.z) - me;
            (gap.length() < reach + d.half.x.min(d.half.z) * 0.4 && gap.dot(go) > -0.1 * go.length() && p.y < q.y + d.half.y + 0.04 && p.y > q.y - d.half.y - 0.9).then_some((d.slot, u))
        }).collect();
        hit.into_iter().filter(|(slot, u)| self.snap(*slot, *u, v)).count()
    }
    // it breaks, so far along it (-1..1): where it lay there are two pieces now, and what was hit flies on with a part of that speed
    fn snap(&mut self, slot: u32, u: f32, v: Vec3) -> bool {
        const MOST: usize = 120; // so many pieces lie about: after that the farthest one goes
        let Some(k) = self.debris.iter().position(|d| d.slot == slot) else { return false };
        let d = self.debris[k];
        let Some(pair) = snap::pair(d.grown.mesh, u * 0.5 + 0.5) else { return false };
        // ---- room for two: at the end of the list, or in place of pieces that lie far behind
        let mut old: Vec<(f32, usize, u32)> = self.items.iter().enumerate().filter_map(|(i, t)| match (t.kind.look, t.place) {
            (Look::Forest(g), Place::Loose) if snap::is_piece(self.grown[g as usize].mesh) => Some((t.at.distance(d.pos), i, g)),
            _ => None,
        }).collect();
        let free = (crate::props::LOOSE as usize - self.grown.len().min(crate::props::LOOSE as usize)).min(MOST - old.len().min(MOST)).min(2);
        old.retain(|o| o.0 > FAR && self.items[o.1].had != Had::Kept);
        old.sort_by(|a, b| b.0.total_cmp(&a.0));
        if free + old.len() < 2 {
            return false;
        }
        // ---- the pieces, where they were a moment ago
        let (along, base) = (d.rot * long_way(d.half), d.pos - d.rot * d.grown.mid);
        for (side, (mesh, p)) in pair.iter().enumerate() {
            let (g, half) = p.grown(*mesh, &d.grown);
            let Some(mut i) = self.as_item(&Debris { pos: base + d.rot * g.mid, half, grown: g, ..d }) else { continue };
            // the broken end goes along with the leg, the other one lags: each half turns about it. What was not hit is only shaken
            let s = [-1.0, 1.0][side];
            let hit = if (u - (pair[0].1.end() * 2.0 - 1.0)) * s > -0.12 { 1.0 } else { 0.4 };
            let own = 0.8 + 0.4 * ((slot.wrapping_mul(2654435761) >> (8 * side)) & 255) as f32 / 255.0;
            let mid = (v * 0.50 + (along * s * 0.15 + Vec3::Y * 0.28) * v.length() + Vec3::Y * 0.4) * hit * own;
            let end = -along * s * half.max_element();
            let more = (v * 0.32 + Vec3::Y * 0.8) * hit * own;
            (i.still, i.had, i.v) = (false, Had::Scrap, mid.clamp_length_max(5.5));
            i.thrown = Some(((end.cross(more) / end.length_squared().max(0.01)).clamp_length_max(11.0), 0.9));
            if side < free {
                i.kind.look = Look::Forest(self.grown.len() as u32);
                self.grown.push(g);
                self.items.push(i);
            } else {
                let (_, at, n) = old[side - free];
                i.kind.look = Look::Forest(n);
                (self.grown[n as usize], self.items[at]) = (g, i);
            }
        }
        self.debris.remove(k);
        self.debris_dirty = true;
        self.taken.push(Taken { slot, tag: d.tag, cell: home_cell(&d) });
        true
    }
    // can one more be taken out of the forest: there is only so much room for what was
    pub fn full(&self, from: Vec3, used: &[usize]) -> bool {
        self.grown.len() >= crate::props::LOOSE as usize && self.spare(from, used).is_none()
    }
    // what lies around now (props.rs). What was taken from there may still be in that list for a moment
    pub fn found(&mut self, mut all: Vec<crate::props::Debris>) {
        // (by the place, not by the tag: that one is another as soon as anything about the land changes)
        all.retain(|d| !self.taken.iter().any(|t| t.slot == d.slot && t.cell == home_cell(d)));
        self.debris = all;
        self.debris_dirty = true;
    }
    // where the things from the forest are to be drawn; packed away they are nowhere
    pub fn grown_now(&self) -> Vec<(Grown, Vec3, Quat)> {
        let mut o: Vec<(Grown, Vec3, Quat)> = self.grown.iter().map(|g| (Grown { scale: 0.0, ..*g }, Vec3::ZERO, Quat::IDENTITY)).collect();
        for i in &self.items {
            if let (Look::Forest(k), Place::Loose | Place::Hand | Place::Theirs) = (i.kind.look, i.place) {
                o[k as usize] = (self.grown[k as usize], i.shown.0, i.shown.1);
            }
        }
        o
    }
    pub fn clear_body(&mut self) {
        if let (Some(b), Some(real)) = (self.body.take(), self.real.as_mut()) {
            b.gone(&mut real.w);
        }
    }
    fn carried(&self) -> Vec<(f32, Vec3)> {
        self.items.iter().enumerate().filter(|(_, i)| i.held()).map(|(k, i)| (goods::weight(&self.items, k), i.at)).collect()
    }
    pub fn clear_body_from_host(&mut self, host: &mut Stage) {
        if let Some(b) = self.body.take() {
            if let Some(real) = host.real.as_mut() {
                b.gone(&mut real.w);
            } else if let Some(real) = self.real.as_mut() {
                b.gone(&mut real.w);
            }
        }
    }
    #[cfg(test)]
    pub fn invalidate_terrain(&mut self) {
        self.terrain_at = Vec2::splat(-1.0e6);
    }
    // places count from somewhere else now (world.rs)
    pub fn recentre(&mut self, by: Vec3) {
        self.clear_body();
        self.real = None;
        self.terrain_at = Vec2::splat(1.0e9);
        (self.trunks_dirty, self.debris_dirty) = (true, true);
        self.lent.iter_mut().for_each(|l| l.2.0 += by);
        // (two players: the things of the world move once)
        for i in self.items.iter_mut().filter(|_| !self.second) {
            i.at += by;
            i.shown.0 += by;
            if let Some(t) = &mut i.tow {
                t.0 += by;
            }
        }
        self.trunks.iter_mut().for_each(|t| t.0 += by);
        self.debris.iter_mut().for_each(|d| d.pos += by);
    }
    // exact top Y of a debris item at horizontal world point `p` (accounts for slope tilt along logs and rocks!)
    fn debris_height_at(d: &crate::props::Debris, p: Vec2) -> Option<f32> {
        let dx = p.x - d.pos.x;
        let dz = p.y - d.pos.z;
        let rr = d.radius + 0.10;
        if dx * dx + dz * dz > rr * rr {
            return None;
        }
        let up = d.rot * Vec3::Y;
        let up_y = up.y.max(0.25);
        // point on the debris's own tilted mid-plane directly at (p.x, p.y)
        let mid_y = d.pos.y - (dx * up.x + dz * up.z) / up_y;
        let loc = d.rot.inverse() * Vec3::new(dx, mid_y - d.pos.y, dz);
        let thick = match d.kind {
            // stump: flat circular top
            3 => {
                let r = (d.half.x.max(d.half.z) * 0.86).max(0.08);
                if loc.x * loc.x + loc.z * loc.z <= r * r { Some(d.half.y) } else { None }
            }
            // fallen branch/wood (1) or fallen log (2): cylindrical crown across the shorter horizontal axis
            1 | 2 => {
                let (hx, hz) = ((d.half.x * 0.94).max(0.06), (d.half.z * 0.94).max(0.06));
                if loc.x.abs() <= hx && loc.z.abs() <= hz {
                    let cross = if hx < hz { loc.x / hx } else { loc.z / hz };
                    let crown = (1.0 - 0.35 * cross * cross).clamp(0.55, 1.0);
                    Some(d.half.y * crown)
                } else {
                    None
                }
            }
            // rocks & boulders (5, 6, 7): gently domed walkable top
            _ => {
                let (hx, hz) = ((d.half.x * 0.88).max(0.06), (d.half.z * 0.88).max(0.06));
                let nx = loc.x / hx;
                let nz = loc.z / hz;
                let r2 = nx * nx + nz * nz;
                if r2 <= 1.0 {
                    Some(d.half.y * (1.0 - 0.36 * r2))
                } else {
                    None
                }
            }
        }?;
        Some((mid_y + thick / up_y.max(0.5)).min(d.top))
    }
    // highest walkable surface at `p` in world mode: terrain plus any rock, branch, stump, or fallen log whose local height is <= `most`
    fn world_surface(&self, p: Vec2, most: f32) -> f32 {
        let mut h = crate::world::terrain_h(p.x, p.y);
        if let Some(t) = crate::towns::top(p, most) {
            h = h.max(t);
        }
        for d in &self.debris {
            if d.top <= h || self.tramples && brittle(d) {
                continue;
            }
            if let Some(sy) = Self::debris_height_at(d, p) {
                if sy <= most {
                    h = h.max(sy);
                }
            }
        }
        h
    }
    // The first thing that lies across the way from `p` on, not farther than `most`, for somebody as wide as two feet: a stick, a stone, a log
    // `all`: also what they would only break at this speed
    pub fn across(&self, p: Vec2, d: Vec2, most: f32, all: bool) -> Option<Hurdle> {
        let side = Vec2::new(d.y, -d.x);
        let close: Vec<_> = self.debris.iter().filter(|q| all || !self.tramples || !brittle(q)).filter(|q| { let c = Vec2::new(q.pos.x, q.pos.z) - p; c.dot(d) > -q.radius - 0.2 && c.dot(d) < most + q.radius + 0.1 && c.dot(side).abs() < q.radius + 0.3 }).collect();
        let mut o: Option<Hurdle> = None;
        for i in 0..if close.is_empty() { 0 } else { ((most + 0.7) / 0.04) as usize } {
            let at = 0.10 + i as f32 * 0.04;
            let (mut top, mut high) = (f32::MIN, 0.0f32);
            for w in [-0.16, 0.0, 0.16] {
                let q = p + d * at + side * w;
                let y = close.iter().filter_map(|t| Self::debris_height_at(t, q)).fold(f32::MIN, f32::max);
                if y > f32::MIN {
                    (top, high) = (top.max(y), high.max(y - crate::world::terrain_h(q.x, q.y)));
                }
            }
            match &mut o {
                Some(h) if at - h.far > 0.18 => break,
                Some(h) if high > 0.05 => (h.far, h.top, h.high) = (at, h.top.max(top), h.high.max(high)),
                None if high > 0.05 && at < most => o = Some(Hurdle { near: at, far: at, high, top }),
                None if at >= most => break,
                _ => {}
            }
        }
        o
    }
    // a place on top of it where somebody who jumps can land and stand: level all around, nothing in the way. How high it is, and whether it is a rock
    pub fn landing(&self, p: Vec2, d: Vec2, h: &Hurdle) -> Option<(Vec2, f32, bool)> {
        let n = ((h.far - 0.20 - h.near - 0.34) / 0.05).floor();
        (0..=n as i32).filter(|_| n >= 0.0).map(|i| p + d * (h.near + 0.34 + i as f32 * 0.05)).find_map(|q| {
            let y = self.top(q, f32::MAX);
            let level = (0..8).all(|k| { let a = Vec2::from_angle(k as f32 * 0.7854) * 0.17; (self.top(q + a, f32::MAX) - y).abs() < 0.11 });
            let way = |t: &(Vec3, f32, f32)| { let c = Vec2::new(t.0.x, t.0.z) - p; let u = c.dot(d).clamp(0.0, (q - p).length() + 0.3); (c - d * u).length() < t.1 + 0.26 };
            let rock = self.debris.iter().any(|t| t.kind >= 3 && Self::debris_height_at(t, q).is_some_and(|o| (o - y).abs() < 0.01));
            (level && !self.trunks.iter().any(way) && self.out(q, y, 0.24).length() < 0.02).then_some((q, y, rock))
        })
    }
    // push a circle `(q, r)` at height `y` out of solid debris whose local surface is taller than `y + step_max`
    fn push_debris(&self, mut q: Vec2, y: f32, r: f32, step_max: f32) -> Vec2 {
        for d in &self.debris {
            if d.top <= y + step_max || d.pos.y - d.half.y > y + self.tall || self.tramples && brittle(d) {
                continue;
            }
            let c = Vec2::new(d.pos.x, d.pos.z);
            let rel = q - c;
            let bound = d.radius + r + 0.14;
            if rel.length_squared() > bound * bound {
                continue;
            }
            // Check exact local height at the closest point of the debris (so a long tilted log on a hill doesn't falsely block!)
            let up = d.rot * Vec3::Y;
            let up_y = up.y.max(0.25);
            let mid_y = d.pos.y - (rel.x * up.x + rel.y * up.z) / up_y;
            let local_top = (mid_y + d.half.y / up_y.max(0.5)).min(d.top);
            if local_top <= y + step_max {
                continue;
            }
            if d.kind == 3 {
                // stump: upright cylinder
                let rad = (d.half.x.max(d.half.z) * 0.80).max(0.08);
                let min_d = rad + r;
                let l2 = rel.length_squared();
                if l2 < min_d * min_d {
                    let n = if l2 > 1e-10 { rel * (1.0 / l2.sqrt()) } else { Vec2::X };
                    q = c + n * min_d;
                }
            } else {
                // fallen wood/log or boulder/rock: oriented horizontal box with smooth rounded corners
                let scale = if d.kind == 1 || d.kind == 2 { 0.88 } else { 0.80 };
                let hx = (d.half.x * scale).max(0.06);
                let hz = (d.half.z * scale).max(0.06);
                let inv = d.rot.inverse();
                let loc = inv * Vec3::new(rel.x, mid_y - d.pos.y, rel.y);
                let l2 = Vec2::new(loc.x, loc.z);
                let clamped = l2.clamp(Vec2::new(-hx, -hz), Vec2::new(hx, hz));
                let diff = l2 - clamped;
                let d2 = diff.length_squared();
                let push_loc = if d2 > 1e-10 && d2 < r * r {
                    Some(clamped + diff * (r / d2.sqrt()) - l2)
                } else if d2 <= 1e-10 {
                    let s = [
                        (l2.x + hx, Vec2::new(-hx - r - l2.x, 0.0)),
                        (hx - l2.x, Vec2::new(hx + r - l2.x, 0.0)),
                        (l2.y + hz, Vec2::new(0.0, -hz - r - l2.y)),
                        (hz - l2.y, Vec2::new(0.0, hz + r - l2.y)),
                    ];
                    Some(s.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1)
                } else {
                    None
                };
                if let Some(pl) = push_loc {
                    let pw = d.rot * Vec3::new(pl.x, 0.0, pl.y);
                    q += Vec2::new(pw.x, pw.z);
                }
            }
        }
        q
    }
    // the highest ground here that is not above `most`
    pub fn top(&self, p: Vec2, most: f32) -> f32 {
        if !self.on {
            return 0.0;
        }
        if self.world_mode {
            return self.world_surface(p, most);
        }
        self.blocks.iter().filter(|b| b.hi.y <= most && p.x > b.lo.x && p.x < b.hi.x && p.y > b.lo.z && p.y < b.hi.z).fold(0.0, |a, b| a.max(b.hi.y))
    }
    // the ground for a foot of somebody who stands at `y`: what they can step up on, not boards that hang higher
    pub fn ground(&self, p: Vec2, y: f32, rise: f32) -> f32 {
        if !self.on {
            return 0.0;
        }
        if self.world_mode {
            return self.world_surface(p, y + rise);
        }
        self.blocks
            .iter()
            .filter(|b| b.hi.y <= y + rise && b.lo.y < y + 0.12 && (b.hi.x - b.lo.x).min(b.hi.z - b.lo.z) > 0.18 && p.x >= b.lo.x && p.x <= b.hi.x && p.y >= b.lo.z && p.y <= b.hi.z)
            .fold(0.0, |a, b| a.max(b.hi.y))
    }
    // height reachable by stepping up climbable treads (<= 0.28 m each) along the segment from `from` to `to`
    pub fn stair_y(&self, from: Vec2, to: Vec2, y0: f32) -> f32 {
        if !self.on {
            return 0.0;
        }
        if self.world_mode {
            return self.world_surface(to, y0 + 0.50);
        }
        let dist = from.distance(to);
        let steps = ((dist / 0.14).ceil() as usize).clamp(1, 8);
        let mut y = y0.max(self.ground(from, y0, 0.28));
        for i in 1..=steps {
            let q = from.lerp(to, i as f32 / steps as f32);
            y = y.max(self.ground(q, y, 0.28));
        }
        y
    }
    // how a point of a foot at this height gets out of what stands there: walls, crates, tree trunks, or tall debris
    pub fn foot_out(&self, p: Vec2, y: f32, me: Vec2) -> Vec2 {
        if !self.on {
            return Vec2::ZERO;
        }
        if self.world_mode {
            let mut q = p;
            for &(base, rad, _) in &self.trunks {
                let c = Vec2::new(base.x, base.z);
                let d = q - c;
                let min_d = rad + 0.06;
                let l2 = d.length_squared();
                if l2 < min_d * min_d {
                    let n = if l2 > 1e-8 { d * (1.0 / l2.sqrt()) } else { (me - c).normalize_or(Vec2::X) };
                    q = c + n * min_d;
                }
            }
            q = self.push_debris(q, y, 0.06, 0.48);
            q += crate::towns::out(q, y, 0.06, self.tall, 0.48);
            return q - p;
        }
        // always to the side where they stand
        let out = |q: Vec2, h: Vec2, o: Vec2| -> Vec2 {
            let d = h - q.abs();
            let far = o.abs() - h;
            if d.x <= 0.0 || d.y <= 0.0 { Vec2::ZERO } else if far.x > far.y { Vec2::new(h.x * o.x.signum() - q.x, 0.0) } else { Vec2::new(0.0, h.y * o.y.signum() - q.y) }
        };
        let mut by = Vec2::ZERO;
        for b in self.blocks.iter().filter(|b| b.hi.y > y + 0.45 && b.lo.y < y + 0.15) {
            let (c, h) = ((b.lo + b.hi) * 0.5, (b.hi - b.lo) * 0.5);
            let c = Vec2::new(c.x, c.z);
            by += out(p + by - c, Vec2::new(h.x, h.z), me - c);
        }
        for i in self.items.iter().filter(|i| i.loose()) {
            let Shape::Crate(h) = i.shape else { continue };
            if i.at.y - h.y > y + 0.15 || i.at.y + h.y < y {
                continue;
            }
            let q = i.rot.inverse() * (Vec3::new(p.x + by.x, i.at.y, p.y + by.y) - i.at);
            let m = i.rot.inverse() * (Vec3::new(me.x, i.at.y, me.y) - i.at);
            let o = out(Vec2::new(q.x, q.z), Vec2::new(h.x, h.z), Vec2::new(m.x, m.z));
            let o = i.rot * Vec3::new(o.x, 0.0, o.y);
            by += Vec2::new(o.x, o.z);
        }
        by
    }
    // how far a person (a round one, `r` wide) standing at height `y` has to move to be out of walls, tree trunks, or tall debris
    pub fn out(&self, p: Vec2, y: f32, r: f32) -> Vec2 {
        let mut q = p;
        if !self.on {
            return Vec2::ZERO;
        }
        if self.world_mode {
            for _ in 0..2 {
                let prev = q;
                for &(base, rad, h) in &self.trunks {
                    if y > base.y + h { continue; }
                    let c = Vec2::new(base.x, base.z);
                    let d = q - c;
                    let min_d = r + rad;
                    let l2 = d.length_squared();
                    if l2 < min_d * min_d {
                        let n = if l2 > 1e-10 { d * (1.0 / l2.sqrt()) } else { Vec2::X };
                        q = c + n * min_d;
                    }
                }
                q = self.push_debris(q, y, r, 0.48);
                q += crate::towns::out(q, y, r, self.tall, 0.48);
                if q == prev {
                    break;
                }
            }
            return q - p;
        }
        let r2 = r * r;
        for _ in 0..2 {
            let prev = q;
            for b in self.blocks.iter().filter(|b| b.hi.y > y + 0.28 && b.lo.y < y + self.tall) {
                let (lo, hi) = (Vec2::new(b.lo.x, b.lo.z), Vec2::new(b.hi.x, b.hi.z));
                let c = q.clamp(lo, hi);
                let d = q - c;
                let l2 = d.length_squared();
                if l2 > 1e-10 && l2 < r2 {
                    q = c + d * (r / l2.sqrt());
                } else if l2 <= 1e-10 {
                    // inside: out through the nearest side
                    let s = [(q.x - lo.x, Vec2::new(lo.x - r, q.y)), (hi.x - q.x, Vec2::new(hi.x + r, q.y)), (q.y - lo.y, Vec2::new(q.x, lo.y - r)), (hi.y - q.y, Vec2::new(q.x, hi.y + r))];
                    q = s.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
                }
            }
            if q == prev {
                break;
            }
            // (the leaf of the door is in nobody's way: the hand swings it)
        }
        q - p
    }
    // no room here to stand upright
    pub fn under(&self, p: Vec2, y: f32) -> bool {
        if self.world_mode { return false; }
        const R: f32 = 0.34;
        self.on && self.blocks.iter().any(|b| b.lo.y > y + 0.60 && b.lo.y < y + 1.85 && p.x > b.lo.x - R && p.x < b.hi.x + R && p.y > b.lo.z - R && p.y < b.hi.z + R)
    }
    // In the forest: the first log, stump or rock on the way that is more than a step high. The place on its near edge, the way straight over it,
    // how deep it is that way, where its top is. A log is crossed, whatever way they come to it; of a rock every side is as good
    pub fn obstacle(&self, p: Vec2, d: Vec2, y: f32, far: f32) -> Option<(Vec2, Vec2, f32, f32)> {
        let flat = |v: Vec3| Vec2::new(v.x, v.z);
        let high = |q: Vec2| self.debris.iter().filter(|t| t.top > y + 0.3).filter_map(|t| Self::debris_height_at(t, q)).fold(f32::MIN, f32::max);
        let side = Vec2::new(d.y, -d.x);
        let (at, it) = (0..=(far / 0.04) as usize).find_map(|i| {
            let q = p + d * (i as f32 * 0.04);
            [0.0, 0.14, -0.14].iter().find_map(|w| self.debris.iter().find(|t| t.top > y + 0.3 && Self::debris_height_at(t, q + side * *w).is_some_and(|h| h > y + 0.36)).map(|t| (q + side * *w, t)))
        })?;
        let (x, z) = (flat(it.rot * Vec3::X), flat(it.rot * Vec3::Z));
        let along = if it.kind > 2 { None } else if it.half.x > it.half.z * 1.5 { Some((x, it.half.x)) } else if it.half.z > it.half.x * 1.5 { Some((z, it.half.z)) } else { None };
        let (mut into, mut at) = (d, at);
        if let Some((a, half)) = along {
            let a = a.normalize_or(side);
            let n = Vec2::new(a.y, -a.x);
            let n = if n.dot(d) < 0.0 { -n } else { n };
            if n.dot(d) > 0.5 {
                into = n;
                // both hands need room on it
                let (u, most) = ((at - flat(it.pos)).dot(a), (half * 0.94 - 0.30).max(0.0));
                at += a * (u.clamp(-most, most) - u);
            }
        }
        let wide = Vec2::new(into.y, -into.x) * 0.14;
        let over = |s: f32| { let q = at + into * s; high(q).max(high(q + wide)).max(high(q - wide)) };
        let near = (-15..=15).map(|i| i as f32 * 0.03).find(|s| over(*s) > y + 0.30)?;
        let end = (1..=80).map(|i| near + i as f32 * 0.03).take_while(|s| over(*s) > y + 0.25).last().unwrap_or(near + 0.03);
        let top = (0..=8).map(|i| over(near + (end - near) * i as f32 / 8.0)).fold(f32::MIN, f32::max);
        Some((at + into * near, into, end - near, top))
    }
    // the first wall a person at `p` would walk into, going `dir`: the block, the place on its edge, the way out of it
    pub fn ahead(&self, p: Vec2, dir: Vec2, y: f32, far: f32) -> Option<(usize, Vec2, Vec2)> {
        if self.world_mode { return None; }
        let mut best: Option<(usize, Vec2, Vec2)> = None;
        let mut near = far;
        for (i, b) in self.blocks.iter().enumerate().filter(|(_, b)| self.on && b.hi.y > y + 0.28 && b.lo.y < y + 0.5) {
            for (n, d, lo, hi, across) in [
                (-Vec2::X, b.lo.x - p.x, b.lo.z, b.hi.z, true), (Vec2::X, p.x - b.hi.x, b.lo.z, b.hi.z, true),
                (-Vec2::Y, b.lo.z - p.y, b.lo.x, b.hi.x, false), (Vec2::Y, p.y - b.hi.z, b.lo.x, b.hi.x, false),
            ] {
                let c = -n.dot(dir);
                if d < -0.02 || c < 0.5 || d / c > near {
                    continue;
                }
                let q = p + dir * (d / c);
                let s = if across { q.y } else { q.x };
                if s > lo - 0.1 && s < hi + 0.1 {
                    near = d / c;
                    best = Some((i, p - n * d, n));
                }
            }
        }
        best
    }
    // where a ray meets a block, trunk, boulder, or the floor
    pub fn ray(&self, o: Vec3, d: Vec3, far: f32) -> Option<Vec3> {
        if self.world_mode {
            // Analytically intersect nearby tree trunks and tall boulders once to clamp the terrain march range
            let mut best_t = far;
            let mut hit_cyl = false;
            let a = d.x * d.x + d.z * d.z;
            let inv_a = if a > 1e-8 { 1.0 / a } else { 0.0 };
            let dy_ok = d.y.abs() > 1e-6;
            let inv_dy = if dy_ok { 1.0 / d.y } else { 0.0 };
            let mut test_cyl = |cx: f32, cz: f32, r: f32, y0: f32, y1: f32| {
                let ox = o.x - cx;
                let oz = o.z - cz;
                let (mut t0, mut t1);
                if a > 1e-8 {
                    let b = ox * d.x + oz * d.z;
                    let c = ox * ox + oz * oz - r * r;
                    let disc = b * b - a * c;
                    if disc <= 0.0 {
                        return;
                    }
                    let sq = disc.sqrt();
                    t0 = (-b - sq) * inv_a;
                    t1 = (-b + sq) * inv_a;
                } else if ox * ox + oz * oz < r * r {
                    t0 = 0.0;
                    t1 = best_t;
                } else {
                    return;
                }
                t0 = t0.max(0.25);
                t1 = t1.min(best_t);
                if t0 > t1 {
                    return;
                }
                if dy_ok {
                    let ya = (y0 - o.y) * inv_dy;
                    let yb = (y1 - o.y) * inv_dy;
                    t0 = t0.max(ya.min(yb));
                    t1 = t1.min(ya.max(yb));
                    if t0 > t1 {
                        return;
                    }
                } else if o.y < y0 || o.y > y1 {
                    return;
                }
                best_t = t0;
                hit_cyl = true;
            };
            for &(base, rad, h) in &self.trunks {
                test_cyl(base.x, base.z, rad + 0.08, base.y, base.y + h);
            }
            for db in &self.debris {
                if db.radius >= 0.45 {
                    test_cyl(db.pos.x, db.pos.z, db.radius * 0.72, db.pos.y - db.half.y, db.top + 0.05);
                }
            }
            if let Some(t) = crate::towns::hit(o, d, best_t) {
                (best_t, hit_cyl) = (t, true);
            }
            let mut t = 0.25f32;
            while t < best_t {
                let p = o + d * t;
                if p.y <= crate::world::terrain_h(p.x, p.z) {
                    return Some(p);
                }
                t += 0.22;
            }
            return hit_cyl.then(|| o + d * best_t);
        }
        let mut near = if d.y < -1e-4 { -o.y / d.y } else { f32::MAX };
        for b in self.blocks.iter().filter(|_| self.on) {
            let (x, y) = ((b.lo - o) / d, (b.hi - o) / d);
            let (a, e) = (x.min(y).max_element(), x.max(y).min_element());
            if a < e && e > 0.0 {
                near = near.min(a.max(0.0));
            }
        }
        (near < far).then(|| o + d * near)
    }
    fn push_room(&mut self, r: &mut Real, dt: f32) {
        for &(_, i, v) in self.cues.iter().filter(|c| c.0 > self.age && c.0 <= self.age + dt) {
            self.items[i].v = v;
        }
        self.age += dt;
        // what hands did since the last step
        r.items.resize_with(self.items.len(), || None);
        for (k, t) in r.items.iter_mut().enumerate() {
            let thrown = self.items[k].thrown.take();
            // (picked up, put away or pulled at: it is somebody's from now on)
            if self.items[k].place != Place::Loose || self.items[k].tow.is_some() {
                self.items[k].had = Had::Kept;
            }
            let i = &self.items[k];
            // another thing in the place of one that is gone
            if t.as_ref().is_some_and(|t| t.size != i.shape.size()) {
                r.w.remove(t.take().unwrap().id);
            }
            // packed away, untouched or far off it has no body: the ground there is not known to the bodies either
            let off = |from: Vec2| Vec2::new(i.at.x, i.at.z).distance(from) > 11.0;
            // (near both players it is a body with the first of them alone, else it would fall twice as fast)
            let far = self.world_mode && (off(self.terrain_at) || self.theirs_at.is_some_and(|a| !off(a)));
            let mut real = match i.place { Place::Hand => true, Place::Loose => !far && (!i.still || i.tow.is_some()), _ => false };
            // and in a house whose floor is not solid there it would fall through it: it stays where it is until it is
            if real && self.world_mode && i.loose() && floorless(r.walls_at, i.at, |p, y| crate::inside::at(p, y).is_some()) {
                real = false;
            }
            if !real {
                if let Some(t) = t.take() {
                    r.w.remove(t.id);
                }
                continue;
            }
            let kg = goods::weight(&self.items, k);
            let anew = t.is_none();
            let t = t.get_or_insert_with(|| Thing { id: r.w.thing(i.shape.form(), kg, i.at, i.rot), said: (i.at, i.rot, i.v), held: false, ghost: 0.0, kg, size: i.shape.size() });
            if t.kg != kg {
                r.w.weigh(t.id, kg);
                t.kg = kg;
            }
            if i.held() {
                r.w.hold(t.id, i.at, i.rot);
            } else if t.held || (anew && self.world_mode) || (i.at, i.rot, i.v) != t.said {
                r.w.put(t.id, i.at, i.rot, i.v, thrown.map_or(Vec3::ZERO, |t| t.0));
            }
            let was = t.ghost > 0.0;
            t.ghost = if i.held() || i.tow.is_some() { 0.7 } else { thrown.map_or(t.ghost, |t| t.1) - dt };
            if !i.held() && (was != (t.ghost > 0.0) || t.held) {
                r.w.ghost(t.id, t.ghost > 0.0);
            }
            t.held = i.held();
        }
        if let Some(door) = &mut r.door {
            let d = &mut self.door;
            let turned = |a: f32| Quat::from_rotation_y(a * r.side);
            let hinge = Vec3::new(d.hinge.x, 0.0, d.hinge.y);
            if d.held {
                r.w.hold(door.0, hinge, turned(d.angle));
                d.rest = 0.0;
            } else {
                if door.3 || d.angle != door.1 || d.speed != door.2 {
                    r.w.put(door.0, hinge, turned(d.angle), Vec3::ZERO, Vec3::Y * d.speed * r.side);
                }
                d.rest += dt;
                if d.lever.abs() > 1e-5 { d.lever *= (-dt * 16.0).exp(); } else { d.lever = 0.0; }
            }
            door.3 = d.held;
        }
    }
    fn pull_room(&mut self, r: &mut Real) {
        let swing = |w: &phys::World, id: phys::Id, side: f32, along: Vec2, away: Vec2| {
            let (_, q, _, spin) = w.now(id);
            let way = q * Vec3::new(along.x, 0.0, along.y);
            let way = Vec2::new(way.x, way.z);
            (way.dot(away).atan2(way.dot(along)), spin.y * side)
        };
        for (i, t) in self.items.iter_mut().zip(r.items.iter_mut()) {
            let (Some(t), true) = (t, i.loose()) else {
                i.shown = (i.at, i.rot);
                continue;
            };
            let (mut at, rot, mut v, _) = r.w.now(t.id);
            if self.world_mode {
                // what is thin can be pressed through the ground: up again
                let (g, s) = (crate::world::terrain_h(at.x, at.z), i.shape.size().min_element());
                if at.y < g - 0.03 {
                    (at.y, v) = (g + s + 0.03, Vec3::ZERO);
                    r.w.put(t.id, at, rot, v, Vec3::ZERO);
                }
            }
            (i.at, i.rot, i.v, i.still) = (at, rot, v, false);
            t.said = (at, rot, v);
            i.shown = r.w.seen(t.id);
        }
        if let Some(door) = &mut r.door {
            let d = &mut self.door;
            if d.held {
                d.shown = d.angle;
            } else {
                let (a, s) = swing(&r.w, door.0, r.side, d.along, d.away);
                (d.angle, d.speed) = if a.abs() < 0.002 && s.abs() < 0.01 { (0.0, 0.0) } else { (a, s) };
                (door.1, door.2) = (d.angle, d.speed);
                let way = r.w.seen(door.0).1 * Vec3::new(d.along.x, 0.0, d.along.y);
                d.shown = Vec2::new(way.x, way.z).dot(d.away).atan2(Vec2::new(way.x, way.z).dot(d.along));
            }
        }
    }
    fn door_tick(&self, r: &mut Real, who: Vec2) {
        let Some(door) = &r.door else { return };
        let d = &self.door;
        if d.held {
            return;
        }
        let pull = d.rest > 2.5 && who.distance_squared(d.hinge) > 1.5625;
        let (_, q, _, spin) = r.w.now(door.0);
        let way = q * Vec3::new(d.along.x, 0.0, d.along.y);
        let way = Vec2::new(way.x, way.z);
        let (a, s) = (way.dot(d.away).atan2(way.dot(d.along)), spin.y * r.side);
        let want = if pull && a != 0.0 { (-0.9 * (a * 2.0).clamp(-1.0, 1.0) - s) * 2.0 } else { -2.2 * s };
        r.w.turn(door.0, Vec3::Y * want * r.side * DOOR_KG * LEAF.0 * LEAF.0 * (1.0 / 3.0));
    }
    // those who pull at something do so in every step
    fn tow(&self, r: &mut Real) {
        for (i, t) in self.items.iter().zip(&r.items) {
            if let (Some((at, to, most)), Some(t)) = (i.tow, t) {
                let (p, q, _, _) = r.w.now(t.id);
                r.w.tow(t.id, p + q * at, to, most, phys::STEP);
            }
        }
    }
    pub fn step(&mut self, dt: f32, who: Vec2) {
        if !self.on || dt <= 0.0 {
            return;
        }
        let mut r = self.real.take().unwrap_or_else(|| Box::new(Real::new(self)));
        self.push_room(&mut r, dt);
        let steps = r.w.begin(dt);
        for step_i in 0..steps {
            self.door_tick(&mut r, who);
            self.tow(&mut r);
            r.w.tick_step(step_i + 1 == steps);
        }
        self.pull_room(&mut r);
        self.real = Some(r);
    }
}
impl Stage {
    // Two players: the things of the world are there once, with the first of them. While the second acts, they are with the second, and so
    // are the houses' stores and what was taken from the forest. What each has with them the other cannot reach
    pub fn lend(&mut self, to: &mut Stage) {
        let mine = |i: &Item| matches!(i.place, Place::Hand | Place::Back) || i.place != Place::Theirs && i.tow.is_some();
        self.lent = self.items.iter().enumerate().filter(|(_, i)| mine(i)).map(|(k, i)| (k, i.place, i.shown)).collect();
        std::mem::swap(&mut self.items, &mut to.items);
        std::mem::swap(&mut self.stores, &mut to.stores);
        std::mem::swap(&mut self.grown, &mut to.grown);
        std::mem::swap(&mut self.taken, &mut to.taken);
        std::mem::swap(&mut self.unread, &mut to.unread);
        self.lent.iter().for_each(|l| to.items[l.0].place = Place::Theirs);
        for (k, place, shown) in to.lent.drain(..) {
            (to.items[k].place, to.items[k].shown) = (place, shown);
        }
        to.theirs_at = to.second.then_some(self.terrain_at);
    }
    // They leave the world, and what they have with them goes too
    pub fn gone_with_them(&mut self) {
        let with = |l: &[Item], i: &Item| matches!(i.place, Place::Hand | Place::Back) || matches!(i.place, Place::In(b) if matches!(l[b].place, Place::Hand | Place::Back));
        let l: Vec<usize> = (0..self.items.len()).filter(|k| with(&self.items, &self.items[*k])).collect();
        for k in l {
            self.items[k].place = Place::Gone;
            self.stores.free.push(k);
        }
    }
    // In the world this is the door of a house they are nearest to; all the others move by themselves (inside.rs). who: everybody's feet, theirs first
    pub fn house_door(&mut self, who: &[Vec3], dt: f32) {
        let d = &mut self.door;
        if let Some(k) = d.key {
            let mut l = crate::inside::leaf(k);
            // (somebody else may have the handle)
            if d.held || d.had {
                (l.angle, l.speed, l.lever) = (d.angle, d.speed, d.lever);
                l.touch(d.held);
                crate::inside::set_leaf(k, l);
            }
        }
        d.had = d.held;
        if self.second {
        } else if self.others.is_empty() {
            crate::inside::swing(dt, who);
        } else {
            crate::inside::swing(dt, &[who, &self.others].concat());
        }
        self.door_there(who[0]);
    }
    // the door this person stands before, as it is now
    pub fn door_there(&mut self, feet: Vec3) {
        let d = &mut self.door;
        if !d.held {
            d.key = crate::inside::door_at(Vec2::new(feet.x, feet.z), feet.y);
        }
        match d.key.and_then(|k| Some((k, crate::inside::gate(k)?))) {
            Some((k, (hinge, along, away, y))) => {
                let l = crate::inside::leaf(k);
                (d.hinge, d.along, d.away, d.y) = (hinge, along, away, y);
                if !d.held {
                    (d.angle, d.speed, d.lever) = (l.angle, l.speed, l.lever);
                }
            }
            // none near: out of everybody's reach
            None => (d.key, d.hinge, d.y, d.angle, d.speed, d.lever, d.held) = (None, Vec2::splat(-1.0e6), 0.0, 0.0, 0.0, 0.0, false),
        }
        d.shown = d.angle;
    }
    // a townsman's hand on it: what it did in this picture
    pub fn door_told(&mut self) {
        let d = &mut self.door;
        if let (Some(k), true) = (d.key, d.held || d.had) {
            let mut l = crate::inside::leaf(k);
            (l.angle, l.speed, l.lever) = (d.angle, d.speed, d.lever);
            l.touch(d.held);
            crate::inside::set_leaf(k, l);
        }
        d.had = d.held;
    }
}
// One step of the room and of the person in it: body physics runs inside the fixed 60 Hz ticks so impulses, springs and balance are frame-rate independent
pub fn live(s: &mut Scene, dt: f32) {
    let place = s.place;
    if !s.stage.on || dt <= 0.0 {
        return;
    }
    let mut real = s.stage.real.take().unwrap_or_else(|| Box::new(Real::new(&s.stage)));
    if s.stage.world_mode {
        if place.distance_squared(s.stage.terrain_at) > 25.0 {
            real.w.set_terrain(place.x, place.y, 28.0, 57, |x, z| crate::world::terrain_h(x, z));
            (s.stage.terrain_at, s.stage.terrain_half) = (place, 28.0);
        }
        if std::mem::take(&mut s.stage.trunks_dirty) | (s.stage.walls_seen != crate::inside::news()) {
            s.stage.walls_seen = crate::inside::news();
            real.w.set_trunks(&s.stage.trunks);
            real.w.set_walls(&crate::towns::near(crate::world::to_abs2(place), 26.0), &crate::inside::boxes(place, SOLID));
            real.walls_at = place;
        }
        s.stage.house_door(&[Vec3::new(place.x, s.act.ground(), place.y)], dt);
        s.stage.stores(place, dt);
        if std::mem::take(&mut s.stage.debris_dirty) {
            real.w.set_debris(&s.stage.hard());
        }
    }
    let mut me = s.stage.body.take();
    if s.stage.bodies {
        if me.is_none() {
            me = Some(Box::new(body::Body::new(s, &mut real.w)));
        }
        let b = me.as_mut().unwrap();
        b.carried = s.stage.carried();
        b.begin_frame(s, dt);
    } else if let Some(b) = me.take() {
        b.gone(&mut real.w);
    }
    s.stage.push_room(&mut real, dt);
    let steps = real.w.begin(dt);
    for step_i in 0..steps {
        s.stage.door_tick(&mut real, place);
        s.stage.tow(&mut real);
        if let Some(b) = &mut me {
            b.step_before(s, &mut real.w, phys::STEP, step_i, steps);
        }
        real.w.tick_step(step_i + 1 == steps);
        if let Some(b) = &mut me {
            b.step_after(s, &mut real.w, phys::STEP);
        }
    }
    s.stage.pull_room(&mut real);
    if let Some((at, v)) = me.as_ref().and_then(|b| b.falling(&real.w)) {
        s.stage.trample(at, v, 0.40); // who falls breaks what they fall on
    }
    if let Some(b) = &mut me {
        b.apply_pose(s, &real.w);
        // what they hold is drawn in the hand of the body, not in the hand of the pose
        for i in s.stage.items.iter_mut().filter(|i| i.held()) {
            i.shown = b.carried_at(i.at, i.rot);
        }
    }
    s.stage.real = Some(real);
    s.stage.body = me;
}

// Multi-person world physics tick: Player (person_id=1) and all NPCs (person_id>=2) live in one shared Rapier World
// so their 20-part active ragdolls collide physically limb-to-limb, torso-to-torso, and domino into each other on real terrain/trees/rocks.
pub fn live_world_group(player: &mut Scene, npcs: &mut [(u32, &mut Scene)], dt: f32) {
    if !player.stage.on || dt <= 0.0 {
        return;
    }
    if npcs.is_empty() {
        live(player, dt);
        return;
    }
    let place = player.place;
    let mut real = player.stage.real.take().unwrap_or_else(|| Box::new(Real::new(&player.stage)));
    if player.stage.world_mode {
        // Wider 48 m terrain heightfield so NPCs walking/tumbling around the player have accurate Rapier terrain contact
        // (the smaller ground of somebody alone will not do, even here: others may be up to 40 m away)
        if place.distance_squared(player.stage.terrain_at) > 36.0 || player.stage.terrain_half < 48.0 {
            real.w.set_terrain(place.x, place.y, 48.0, 81, |x, z| crate::world::terrain_h(x, z));
            (player.stage.terrain_at, player.stage.terrain_half) = (place, 48.0);
        }
        if std::mem::take(&mut player.stage.trunks_dirty) | (player.stage.walls_seen != crate::inside::news()) {
            player.stage.walls_seen = crate::inside::news();
            real.w.set_trunks(&player.stage.trunks);
            real.w.set_walls(&crate::towns::near(crate::world::to_abs2(place), 30.0), &crate::inside::boxes(place, SOLID));
            real.walls_at = place;
        }
        let feet = |s: &Scene| Vec3::new(s.place.x, s.act.ground(), s.place.y);
        let who: Vec<Vec3> = std::iter::once(feet(player)).chain(npcs.iter().map(|n| feet(n.1))).collect();
        player.stage.house_door(&who, dt);
        player.stage.stores(place, dt);
        if std::mem::take(&mut player.stage.debris_dirty) {
            real.w.set_debris(&player.stage.hard());
        }
    }

    let mut p_body = player.stage.body.take();
    if player.stage.bodies {
        if p_body.is_none() {
            p_body = Some(Box::new(body::Body::new_for(player, &mut real.w, 1)));
        }
        let b = p_body.as_mut().unwrap();
        b.carried = player.stage.carried();
        b.begin_frame(player, dt);
    } else if let Some(b) = p_body.take() {
        b.gone(&mut real.w);
    }

    let mut n_bodies: Vec<Option<Box<body::Body>>> = Vec::with_capacity(npcs.len());
    for (pid, sc) in npcs.iter_mut() {
        let mut nb = sc.stage.body.take();
        if sc.stage.bodies {
            if nb.is_none() {
                nb = Some(Box::new(body::Body::new_for(sc, &mut real.w, *pid)));
            }
            let b = nb.as_mut().unwrap();
            b.carried.clear();
            b.begin_frame(sc, dt);
        } else if let Some(b) = nb.take() {
            b.gone(&mut real.w);
        }
        n_bodies.push(nb);
    }

    player.stage.push_room(&mut real, dt);
    let steps = real.w.begin(dt);
    for step_i in 0..steps {
        if let Some(b) = &mut p_body {
            b.step_before(player, &mut real.w, phys::STEP, step_i, steps);
        }
        for ((_, sc), nb) in npcs.iter_mut().zip(n_bodies.iter_mut()) {
            if let Some(b) = nb {
                b.step_before(sc, &mut real.w, phys::STEP, step_i, steps);
            }
        }
        player.stage.tow(&mut real);
        real.w.tick_step(step_i + 1 == steps);
        if let Some(b) = &mut p_body {
            b.step_after(player, &mut real.w, phys::STEP);
        }
        for ((_, sc), nb) in npcs.iter_mut().zip(n_bodies.iter_mut()) {
            if let Some(b) = nb {
                b.step_after(sc, &mut real.w, phys::STEP);
            }
        }
    }

    player.stage.pull_room(&mut real);
    if let Some((at, v)) = p_body.as_ref().and_then(|b| b.falling(&real.w)) {
        player.stage.trample(at, v, 0.40);
    }
    if let Some(b) = &mut p_body {
        b.apply_pose(player, &real.w);
        for i in player.stage.items.iter_mut().filter(|i| i.held()) {
            i.shown = b.carried_at(i.at, i.rot);
        }
    }
    for ((_, sc), nb) in npcs.iter_mut().zip(n_bodies.iter_mut()) {
        if let Some(b) = nb {
            b.apply_pose(sc, &real.w);
        }
        sc.stage.body = nb.take();
    }
    player.stage.real = Some(real);
    player.stage.body = p_body;
}
impl Real {
    fn new(s: &Stage) -> Real {
        let mut w = phys::World::new();
        if s.world_mode {
            return Real { w, items: Vec::new(), door: None, side: 1.0, walls_at: Vec2::splat(1.0e9) };
        }
        for b in &s.blocks {
            w.block(b.lo, b.hi);
        }
        let items = s.items.iter().enumerate().map(|(k, i)| { let kg = goods::weight(&s.items, k); Some(Thing { id: w.thing(i.shape.form(), kg, i.at, i.rot), said: (i.at, i.rot, Vec3::ZERO), held: false, ghost: 0.0, kg, size: i.shape.size() }) }).collect();
        let d = &s.door;
        let (along, away) = (Vec3::new(d.along.x, 0.0, d.along.y), Vec3::new(d.away.x, 0.0, d.away.y));
        let side = if (Quat::from_rotation_y(1.0) * along).dot(away) > 0.0 { 1.0 } else { -1.0 };
        // (it swings both ways: away from whoever walks through, from either side)
        let (least, most) = (-1.75, 1.75);
        let door = w.door(Vec3::new(d.hinge.x, 0.0, d.hinge.y), along, Vec3::new(LEAF.0, LEAF.1, LEAF.2 * 2.0), DOOR_KG, least, most);
        Real { w, items, door: Some((door, 0.0, 0.0, false)), side, walls_at: Vec2::splat(1.0e9) }
    }
}

#[cfg(test)]
mod place_tests {
    use super::*;

    // no place is left: what is picked up takes that of the farthest broken piece, never that of a thing somebody had
    #[test]
    fn litter_makes_room() {
        let wood = |x: f32, slot: u32, scale: f32| Debris { pos: Vec3::new(x, 0.1, 0.0), half: Vec3::new(0.05, 0.04, 0.6), kind: 1, slot, grown: Grown { scale, ..Default::default() }, ..Default::default() };
        let mut s = Stage::default();
        s.items.clear();
        s.grown = vec![Grown::default(); crate::props::LOOSE as usize];
        let lies = [(5.0, Had::Scrap), (40.0, Had::Scrap), (30.0, Had::Scrap), (90.0, Had::Kept), (80.0, Had::Unknown), (70.0, Had::Scrap), (60.0, Had::Scrap), (100.0, Had::Scrap)];
        for (n, (x, had)) in lies.into_iter().enumerate() {
            let mut i = s.as_item(&wood(x, 0, 1.0)).unwrap();
            (i.kind.look, i.had) = (Look::Forest(n as u32), had);
            s.items.push(i);
        }
        s.items[5].place = Place::Hand;
        s.items[7].place = Place::In(0);
        let used = [6];
        let was: Vec<f32> = s.items.iter().map(|i| i.at.x).collect();
        for (slot, at) in [(11, 1), (12, 2)] {
            s.debris = vec![wood(0.0, slot, 2.0)];
            assert!(!s.full(Vec3::ZERO, &used));
            assert_eq!(s.lift(slot, &used), Some(at));
            assert!(s.items.len() == lies.len() && s.grown.len() == crate::props::LOOSE as usize && s.debris.is_empty());
            assert!(s.items[at].at.x == 0.0 && s.items[at].kind.look == Look::Forest(at as u32) && s.grown[at].scale == 2.0 && s.items[at].had == Had::Unknown);
        }
        // the rest is near, somebody's, unknown or spoken of: no more room
        s.debris = vec![wood(0.0, 13, 2.0)];
        assert!(s.full(Vec3::ZERO, &used) && s.lift(13, &used).is_none() && s.debris.len() == 1 && s.taken.len() == 2);
        for n in [0, 3, 4, 5, 6, 7] {
            assert_eq!(s.items[n].at.x, was[n]);
        }
    }

    // once in a hand it is nobody's litter again
    #[test]
    fn what_was_held_stays() {
        let mut s = Stage { on: true, ..Default::default() };
        (s.items[0].had, s.items[0].place) = (Had::Scrap, Place::Hand);
        s.items[1].had = Had::Scrap;
        s.step(1.0 / 60.0, Vec2::ZERO);
        s.items[0].place = Place::Loose;
        s.step(1.0 / 60.0, Vec2::ZERO);
        assert!(s.items[0].had == Had::Kept && s.items[1].had == Had::Scrap);
    }
}

#[cfg(test)]
mod floor_tests {
    use super::*;

    #[test]
    fn no_body_in_a_house_without_its_floor() {
        let (here, house) = (Vec2::new(100.0, 100.0), |_: Vec2, _: f32| true);
        let out = |_: Vec2, _: f32| false;
        assert!(!floorless(here, Vec3::new(108.0, 3.0, 100.0), house));
        assert!(floorless(here, Vec3::new(110.0, 3.0, 100.0), house));
        assert!(!floorless(here, Vec3::new(110.0, 3.0, 100.0), out));
    }
}

// ---------------------------------------------------------------- drawing
type P = [f32; 10]; // place, normal, colour; the last number: 0 plain, 1 with lines, 2 the floor, 3 shiny
fn quad(o: &mut Vec<P>, p: [Vec3; 4], n: Vec3, c: [f32; 3], k: f32) {
    for i in [0, 1, 2, 0, 2, 3] {
        o.push([p[i].x, p[i].y, p[i].z, n.x, n.y, n.z, c[0], c[1], c[2], k]);
    }
}
fn cuboid(o: &mut Vec<P>, mid: Vec3, half: Vec3, r: Quat, c: [f32; 3], k: f32) {
    for a in 0..3 {
        for s in [-1.0f32, 1.0] {
            let ax = [Vec3::X, Vec3::Y, Vec3::Z];
            let (n, u, v) = (ax[a] * s, ax[(a + 1) % 3], ax[(a + 2) % 3]);
            let p = |x: f32, y: f32| mid + r * ((n + u * x + v * y) * half);
            quad(o, [p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)], r * n, c, k);
        }
    }
}
// a round bar from a to b, `ra` and `rb` thick, round ends or flat ones
pub fn bar(o: &mut Vec<P>, a: Vec3, b: Vec3, ra: f32, rb: f32, c: [f32; 3], k: f32, round: bool) {
    let w = (b - a).normalize_or(Vec3::Y);
    let u = w.any_orthonormal_vector();
    let v = w.cross(u);
    const S: usize = 14;
    static RING_14: std::sync::OnceLock<[(f32, f32); S]> = std::sync::OnceLock::new();
    let trig = RING_14.get_or_init(|| std::array::from_fn(|i| (i as f32 * (std::f32::consts::TAU / S as f32)).sin_cos()));
    let mut ring = [(Vec3::ZERO, 0.0f32, 0.0f32, 0.0f32); 10]; // middle, radius, normal: sideways and along
    let mut rn = 0usize;
    if round {
        for i in 0..4 {
            let x = i as f32 * (std::f32::consts::FRAC_PI_2 * 0.25);
            let (sx, cx) = x.sin_cos();
            ring[rn] = (a - w * (ra * cx), ra * sx, sx, -cx);
            rn += 1;
        }
    }
    ring[rn] = (a, ra, 1.0, 0.0);
    ring[rn + 1] = (b, rb, 1.0, 0.0);
    rn += 2;
    if round {
        for i in (0..4).rev() {
            let x = i as f32 * (std::f32::consts::FRAC_PI_2 * 0.25);
            let (sx, cx) = x.sin_cos();
            ring[rn] = (b + w * (rb * cx), rb * sx, sx, cx);
            rn += 1;
        }
    }
    let verts = (rn - 1) * S * 6 + if round { 0 } else { S * 6 };
    o.reserve(verts);
    let dirs: [Vec3; S] = std::array::from_fn(|i| {
        let (s, co) = trig[i];
        u * co + v * s
    });
    let fill = |q: &(Vec3, f32, f32, f32)| -> [P; S] {
        std::array::from_fn(|i| {
            let d = dirs[i];
            let (p, n) = (q.0 + d * q.1, d * q.2 + w * q.3);
            [p.x, p.y, p.z, n.x, n.y, n.z, c[0], c[1], c[2], k]
        })
    };
    let mut prev = fill(&ring[0]);
    for r_i in 1..rn {
        let cur = fill(&ring[r_i]);
        for i in 0..S {
            let j = if i + 1 == S { 0 } else { i + 1 };
            let (va, vb, vc, vd) = (prev[i], prev[j], cur[j], cur[i]);
            o.extend([va, vb, vc, va, vc, vd]);
        }
        prev = cur;
    }
    if !round {
        for (m, r, n) in [(a, ra, -w), (b, rb, w)] {
            let cm: P = [m.x, m.y, m.z, n.x, n.y, n.z, c[0], c[1], c[2], k];
            let rim: [P; S] = std::array::from_fn(|i| {
                let p = m + dirs[i] * r;
                [p.x, p.y, p.z, n.x, n.y, n.z, c[0], c[1], c[2], k]
            });
            for i in 0..S {
                let j = if i + 1 == S { 0 } else { i + 1 };
                o.extend([cm, rim[i], rim[j]]);
            }
        }
    }
}
// the mannequin: the same pose without a body
fn doll(s: &Scene, o: &mut Vec<P>) {
    let j = |n: &str| s.pose.t[s.d.bone(n)];
    let (bone, left, right) = ([0.50, 0.49, 0.46], [0.60, 0.36, 0.16], [0.18, 0.38, 0.58]);
    let mut b = |a: Vec3, c: Vec3, ra: f32, rb: f32, t: [f32; 3]| bar(o, a, c, ra, rb, t, 0.0, true);
    let (hl, hr) = (j("upperleg01.L"), j("upperleg01.R"));
    let mid = (hl + hr) * 0.5;
    let up = (j("neck01") - mid).normalize();
    let (sl, sr, ch, nk) = (j("upperarm01.L"), j("upperarm01.R"), j("spine01"), j("neck01"));
    b(hl.lerp(hr, 0.25), hl.lerp(hr, 0.75), 0.095, 0.095, bone);
    b(mid + up * 0.03, j("spine03") + up * 0.04, 0.105, 0.10, bone);
    // one even block for the chest
    b(j("spine03") + up * 0.04, ch + up * 0.02, 0.105, 0.135, bone);
    b(ch + (sl - sr) * 0.22 + up * 0.02, ch - (sl - sr) * 0.22 + up * 0.02, 0.085, 0.085, bone);
    b(sl, ch * 0.4 + nk * 0.6, 0.05, 0.055, bone);
    b(sr, ch * 0.4 + nk * 0.6, 0.05, 0.055, bone);
    b(nk, j("head"), 0.05, 0.05, bone);
    let (h, r) = (j("head"), s.pose.r[s.d.bone("head")]);
    b(h + r * Vec3::new(0.0, 0.030, 0.030), h + r * Vec3::new(0.0, 0.10, 0.005), 0.070, 0.092, bone);
    b(h + r * Vec3::new(0.0, 0.055, 0.098), h + r * Vec3::new(0.0, 0.035, 0.112), 0.010, 0.013, bone);
    for e in ["eye.L", "eye.R"] {
        let (p, q) = (j(e), s.pose.r[s.d.bone(e)]);
        let f = p + r * Vec3::Z * 0.006;
        b(f, f + Vec3::Y * 0.001, 0.015, 0.015, [0.75, 0.75, 0.73]);
        b(f + q * Vec3::Z * 0.0115, f + q * Vec3::Z * 0.012, 0.0065, 0.0065, [0.02, 0.03, 0.05]);
    }
    for (e, t) in [(".L", left), (".R", right)] {
        let j = |n: &str| j(&format!("{n}{e}"));
        b(j("upperarm01"), j("lowerarm01"), 0.045, 0.037, t);
        b(j("lowerarm01"), j("wrist"), 0.037, 0.025, t);
        let w = j("wrist");
        for f in 1..=5 {
            let p: [Vec3; 3] = std::array::from_fn(|k| j(&format!("finger{f}-{}", k + 1)));
            let q = s.pose.r[s.d.bone(&format!("finger{f}-3{e}"))] * (s.rest.j[s.d.bone(&format!("finger{f}-3{e}"))] - s.rest.j[s.d.bone(&format!("finger{f}-2{e}"))]);
            b(w.lerp(p[0], 0.25), p[0], 0.016, 0.0115, t);
            b(p[0], p[1], 0.0105, 0.0095, t);
            b(p[1], p[2], 0.0095, 0.0085, t);
            b(p[2], p[2] + q * 0.85, 0.0085, 0.007, t);
        }
        b(j("upperleg01"), j("lowerleg01"), 0.080, 0.054, t);
        b(j("lowerleg01"), j("foot"), 0.053, 0.036, t);
        let (a, q) = (j("toe3-1"), s.pose.r[s.d.bone(&format!("toe3-1{e}"))]);
        let foot = s.pose.r[s.d.bone(&format!("foot{e}"))];
        b(j("foot") + foot * Vec3::new(0.0, -0.032, -0.02), a, 0.034, 0.024, t);
        b(a, a + q * Vec3::Z * 0.045, 0.022, 0.016, t);
    }
}
impl Stage {
    fn things(&self, o: &mut Vec<P>) {
        for i in self.items.iter().filter(|i| !matches!(i.place, Place::In(_) | Place::Stands | Place::Gone) && !matches!(i.kind.look, Look::Forest(_) | Look::Thing(_))) {
            // (bags.rs draws the bags)
            if i.kind.sack().is_none() {
                thing(o, i);
            }
        }
    }
}
// simple shapes until there are models: everything is told from everything else by outline and colour
fn thing(out: &mut Vec<P>, i: &Item) {
    let (at, rot, c) = (i.shown.0, i.shown.1, i.tint);
    let h = i.shape.size();
    let dark = c.map(|c| c * 0.55);
    let steel = [0.42, 0.42, 0.41];
    let p = |x: f32, y: f32, z: f32| at + rot * Vec3::new(x, y, z);
    let block = |o: &mut Vec<P>, m: Vec3, h: Vec3, c: [f32; 3]| cuboid(o, at + rot * m, h, rot, c, 0.0);
    let o = out;
    match i.kind.look {
        Look::Axe => {
            block(o, Vec3::new(0.165, 0.0, 0.025), Vec3::new(0.030, 0.009, 0.032), steel);
            block(o, Vec3::new(0.165, 0.0, 0.052), Vec3::new(0.040, 0.004, 0.010), [0.62, 0.62, 0.60]);
            bar(o, p(-0.20, 0.0, 0.0), p(0.20, 0.0, 0.0), 0.015, 0.013, c, 0.0, true);
        }
        Look::Bar => {
            bar(o, p(-0.33, 0.0, 0.0), p(0.29, 0.0, 0.0), 0.011, 0.011, c, 3.0, true);
            bar(o, p(0.29, 0.0, 0.0), p(0.325, 0.0, 0.035), 0.011, 0.008, c, 3.0, true);
        }
        Look::Torch => {
            bar(o, p(-0.095, 0.0, 0.0), p(0.055, 0.0, 0.0), 0.016, 0.016, c, 3.0, false);
            bar(o, p(0.055, 0.0, 0.0), p(0.090, 0.0, 0.0), 0.016, 0.024, c, 3.0, false);
            bar(o, p(0.090, 0.0, 0.0), p(0.095, 0.0, 0.0), 0.022, 0.022, [0.85, 0.83, 0.72], 3.0, false);
        }
        Look::Toolbox => {
            block(o, Vec3::ZERO, h, c);
            block(o, Vec3::new(0.0, h.y * 0.55, 0.0), Vec3::new(h.x + 0.003, 0.004, h.z + 0.003), dark);
            for s in [-0.08f32, 0.08] {
                bar(o, p(s, h.y, 0.0), p(s, 0.125, 0.0), 0.007, 0.007, steel, 3.0, true);
            }
            bar(o, p(-0.08, 0.125, 0.0), p(0.08, 0.125, 0.0), 0.012, 0.012, dark, 0.0, true);
        }
        Look::Motor => {
            block(o, Vec3::new(0.0, 0.02, 0.0), h * Vec3::new(0.80, 0.80, 0.80), c);
            block(o, Vec3::new(h.x * 0.45, 0.06, 0.0), h * Vec3::new(0.45, 0.50, 0.90), [0.10, 0.10, 0.10]);
            for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                bar(o, p(x * h.x * 0.96, -h.y, z * h.z * 0.96), p(x * h.x * 0.96, h.y, z * h.z * 0.96), 0.012, 0.012, steel, 3.0, true);
            }
            for y in [-1.0f32, 1.0] {
                for s in [-1.0f32, 1.0] {
                    bar(o, p(-h.x * 0.96, y * h.y * 0.97, s * h.z * 0.96), p(h.x * 0.96, y * h.y * 0.97, s * h.z * 0.96), 0.012, 0.012, steel, 3.0, true);
                    bar(o, p(s * h.x * 0.96, y * h.y * 0.97, -h.z * 0.96), p(s * h.x * 0.96, y * h.y * 0.97, h.z * 0.96), 0.012, 0.012, steel, 3.0, true);
                }
            }
        }
        // a round body along z, and a handle over it
        Look::Duffle | Look::Pack | Look::Sling => {} // (bags.rs)
        _ => match i.shape {
            Shape::Can(r, h) => {
                bar(o, p(0.0, -h, 0.0), p(0.0, h, 0.0), r, r, c, 3.0, false);
                bar(o, p(0.0, h, 0.0), p(0.0, h + 0.004, 0.0), r * 0.86, r * 0.86, [0.5, 0.5, 0.5], 3.0, false);
            }
            Shape::Ball(r) => bar(o, p(0.0, -1e-4, 0.0), p(0.0, 1e-4, 0.0), r, r, c, 3.0, true),
            Shape::Crate(h) | Shape::Stick(h) | Shape::Stone(h) => {
                cuboid(o, at, h, rot, c, 0.0);
                for s in [-1.0f32, 1.0] {
                    cuboid(o, p(0.0, h.y * 0.80 * s, 0.0), Vec3::new(h.x + 0.004, h.y * 0.14, h.z + 0.004), rot, c.map(|c| c * 0.7), 0.0);
                }
            }
        },
    }
}
impl Stage {
    fn mesh(&self, s: &Scene, o: &mut Vec<P>) {
        if self.world_mode {
            if self.doll {
                doll(s, o);
            }
            self.things(o);
            s.bags.mesh(s.world_hips(), o);
            return;
        }
        if self.doll && !self.on {
            doll(s, o);
        }
        s.bags.mesh(s.world_hips(), o);
        if !self.on {
            return;
        }
        let e = 30.0;
        let m = s.place;
        quad(o, [Vec3::new(m.x - e, 0.0, m.y - e), Vec3::new(m.x + e, 0.0, m.y - e), Vec3::new(m.x + e, 0.0, m.y + e), Vec3::new(m.x - e, 0.0, m.y + e)], Vec3::Y, [0.125, 0.122, 0.12], 2.0);
        if self.doll {
            doll(s, o);
        }
        for b in &self.blocks {
            cuboid(o, (b.lo + b.hi) * 0.5, (b.hi - b.lo) * 0.5, Quat::IDENTITY, b.tint, (b.hi - b.lo).min_element().gt(&0.2) as u32 as f32);
        }
        self.things(o);
        let d = &Door { angle: self.door.shown, ..self.door };
        let w = d.way();
        let r = Quat::from_mat3(&glam::Mat3::from_cols(Vec3::new(w.x, 0.0, w.y), Vec3::Y, Vec3::new(w.x, 0.0, w.y).cross(Vec3::Y)));
        cuboid(o, d.at(LEAF.0 * 0.5, 0.01 + LEAF.1 * 0.5, 0.0), Vec3::new(LEAF.0 * 0.5, LEAF.1 * 0.5, LEAF.2), r, [0.30, 0.32, 0.34], 0.0);
        for y in [0.55, 1.55] {
            cuboid(o, d.at(LEAF.0 * 0.5, y, 0.0), Vec3::new(0.30, 0.36, LEAF.2 + 0.004), r, [0.25, 0.27, 0.29], 0.0);
        }
        let steel = [0.55, 0.54, 0.50];
        bar(o, d.at(SPINDLE.0, SPINDLE.1, -LEVER.1), d.at(SPINDLE.0, SPINDLE.1, LEVER.1), 0.010, 0.010, steel, 3.0, true);
        for side in [1.0f32, -1.0] {
            let (m, dir) = d.grip(side);
            bar(o, m - dir * LEVER.0 * 0.62, m + dir * LEVER.0 * 0.38, 0.0105, 0.0095, steel, 3.0, true);
            bar(o, d.at(SPINDLE.0, SPINDLE.1, LEAF.2 * side), d.at(SPINDLE.0, SPINDLE.1, (LEAF.2 + 0.008) * side), 0.026, 0.026, steel, 3.0, false);
        }
    }
}
pub struct Draw {
    pipe: wgpu::RenderPipeline,
    sun: wgpu::RenderPipeline,
    vb: std::cell::RefCell<Option<(wgpu::Buffer, u64)>>,
    scratch: std::cell::RefCell<Vec<P>>,
    n: std::cell::Cell<(u32, u32)>, // how many points, how many of them are the floor
}
impl Draw {
    pub fn new(dv: &wgpu::Device, g0: &wgpu::BindGroupLayout, hdr: wgpu::TextureFormat, reverse_z: bool) -> Draw {
        let b = Stage::default().blocks;
        let v = |p: Vec3| format!("vec4<f32>({:.4}, {:.4}, {:.4}, 0.0)", p.x, p.y, p.z);
        let known = format!("const BLOCKS_N: u32 = {}u;\nvar<private> BLOCKS: array<vec4<f32>, {}> = array<vec4<f32>, {}>({});\n", b.len(), b.len() * 2, b.len() * 2, b.iter().map(|b| format!("{}, {}", v(b.lo), v(b.hi))).collect::<Vec<_>>().join(", "));
        let m = dv.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("stage"), source: wgpu::ShaderSource::Wgsl(format!("{}\n{}\n{}", crate::daylight::human(reverse_z), known, include_str!("stage.wgsl")).into()) });
        let pl = dv.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("stage"), bind_group_layouts: &[Some(g0)], immediate_size: 0 });
        let vb = wgpu::VertexBufferLayout { array_stride: 40, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4] };
        let pipe = |vs: &str, fs: Option<&str>, shadow: bool| {
            let t = Some(wgpu::ColorTargetState { format: hdr, blend: None, write_mask: wgpu::ColorWrites::ALL });
            let targets = [t.clone(), t.clone(), t];
            let cmp = if reverse_z && !shadow { wgpu::CompareFunction::GreaterEqual } else { wgpu::CompareFunction::LessEqual };
            dv.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(vs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[Some(vb.clone())] },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(cmp), stencil: Default::default(), bias: Default::default() }),
                multisample: wgpu::MultisampleState { count: if shadow { 1 } else { 4 }, ..Default::default() },
                fragment: fs.map(|f| wgpu::FragmentState { module: &m, entry_point: Some(f), compilation_options: Default::default(), targets: if shadow { &[] } else { &targets } }),
                multiview_mask: None,
                cache: None,
            })
        };
        Draw { pipe: pipe("vs_stage", Some("fs_stage"), false), sun: pipe("vs_stage_sun", None, true), vb: Default::default(), scratch: Default::default(), n: Default::default() }
    }
    pub fn ready(&self, dv: &wgpu::Device, q: &wgpu::Queue, s: &Scene) {
        let mut v = self.scratch.borrow_mut();
        v.clear();
        s.stage.mesh(s, &mut v);
        self.n.set((v.len() as u32, if s.stage.on && !s.stage.world_mode { 6 } else { 0 }));
        if v.is_empty() {
            return;
        }
        let size = v.len() as u64 * 40;
        let mut b = self.vb.borrow_mut();
        if b.as_ref().is_none_or(|b| b.1 < size) {
            *b = Some((dv.create_buffer(&wgpu::BufferDescriptor { label: Some("stage"), size: size * 2, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }), size * 2));
        }
        q.write_buffer(&b.as_ref().unwrap().0, 0, bytemuck::cast_slice(&v));
    }
    pub fn show(&self, p: &mut wgpu::RenderPass, shadow: bool) {
        let b = self.vb.borrow();
        let (Some(b), (n @ 1.., floor)) = (b.as_ref(), self.n.get()) else { return };
        p.set_pipeline(if shadow { &self.sun } else { &self.pipe });
        p.set_vertex_buffer(0, b.0.slice(..));
        p.draw(if shadow { floor } else { 0 }..n, 0..1);
    }
}
