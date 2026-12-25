// What comes and goes between the houses while one is there: building sites that grow a little every day, the graves of a place, the arch of a
// wedding, a ladder where somebody mends a roof, and the cart of a household that moves. Made of the same few shapes as the yards (a part of yards.rs)
//   - doings.rs says what there is today; everything is made on a thread and only the finished pieces reach the card (`lay`)
//   - a building site is worked out from the house that will stand there: its size, its windows, its roof. It grows with the hours people work, and
//     is never drawn as a house: that stands the next time the world is loaded
use super::*;
use crate::build::Opening;

// what belongs together and is made at once
pub struct Group {
    pub key: u64,
    pub at: DVec2,
    pub step: u32, // made anew when this has changed
    items: Vec<Item>, // the big ones first
    big: usize,
    solid: Vec<Block>,
    cast: Vec<rays::Caster>, // what throws a shadow beside its pieces
    pub signs: Vec<(DVec2, f32, String)>, // what can be read there, and from how near
}
// where there was no room for it
pub fn nothing(key: u64, at: DVec2) -> Group {
    Group { key, at, step: 0, items: vec![], big: 0, solid: vec![], cast: vec![], signs: vec![] }
}
impl Group {
    pub fn of_step(self, step: u32) -> Group {
        Group { step, ..self }
    }
    pub fn things(&self) -> usize {
        self.items.len()
    }
    pub(super) fn held(&self, d: &wgpu::Device) -> Option<Held> {
        let mut h = hold(d, &self.items, self.big)?;
        h.cast.extend(&self.cast);
        Some(h)
    }
}
static LAID: Mutex<Vec<Arc<Group>>> = Mutex::new(vec![]);
// what lies there from now on
pub fn lay(l: Vec<Arc<Group>>) {
    *LAID.lock().unwrap_or_else(|e| e.into_inner()) = l;
}
pub fn laid() -> Vec<Arc<Group>> {
    LAID.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
pub(super) fn blocks(p: DVec2, far: f32, mut f: impl FnMut(&Block)) {
    for g in laid().iter().filter(|g| off(p, g.at).length() < far + 40.0) {
        g.solid.iter().filter(|b| off(p, b.at).length() < far + b.half.length()).for_each(&mut f);
    }
}
// the same for whoever looks for a way
pub fn each_block(p: DVec2, far: f32, mut f: impl FnMut(DVec2, Vec2, Vec2)) {
    blocks(p, far, |b| f(b.at, b.along, b.half));
}
// what somebody reads who stands there and looks that way: a name on a stone, whose house it will be
pub fn sign(p: DVec2, look: Vec2) -> Option<String> {
    let l = LAID.lock().unwrap_or_else(|e| e.into_inner());
    let near = l.iter().filter(|g| off(p, g.at).length() < 40.0).flat_map(|g| &g.signs).map(|s| (off(p, s.0), s));
    near.filter(|(d, s)| d.length() < s.1 && d.dot(look) > d.length() * 0.6).min_by(|a, b| a.0.length().total_cmp(&b.0.length())).map(|(_, s)| s.2.clone())
}
const HANGS: u32 = 1 << 31; // in the number of a thing: it does not stand on the ground, and gets no darker towards its foot
const OUT: f32 = 0.32; // so far a roof stands out
const COURSE: f32 = 0.28;
const PLASTER: [f32; 3] = [0.42, 0.40, 0.35];
const NEW_WOOD: [f32; 3] = [0.36, 0.25, 0.12];
const TURF: [f32; 3] = [0.055, 0.085, 0.025];

// a piece of ground without a house
fn flat(at: DVec2, along: Vec2, half: Vec2) -> Solid {
    let y = land_abs(at.x, at.y).0;
    Solid { at, along, half, foot: y, eave: y, ridge: y, hip: 0.0, rise: 0.0, deck: false, paint: [0.0; 3], cover: [0.0; 3], k: towns::DUE - 1, inner: None, shop: towns::NO_SHOP }
}
fn yard<'a>(own: &'a Solid, door: f32, seed: u32, ways: Ways<'a>) -> Yard<'a> {
    let mut houses: Vec<Solid> = towns::near(own.at, 24.0).into_iter().filter(|s| !s.deck).collect();
    houses.push(*own);
    Yard { own, houses, ways, centres: vec![], door, facts: own.inner.map_or_else(Default::default, |i| i.facts), seed, year: towns::year(), dice: Dice(seed), taken: vec![], big: vec![], small: vec![], solid: vec![], lamps: vec![], trees: vec![], stand_in: vec![] }
}
impl Yard<'_> {
    // like `put`, but it is there only `when`. The dice fall the same either way: what is there already does not change when something is added
    #[allow(clippy::too_many_arguments)]
    fn some(&mut self, when: bool, big: bool, shape: u32, u: f32, up: f32, v: f32, half: [f32; 3], turn: f32, col: [f32; 3], sort: u32) {
        self.put(big, shape, u, up, v, half, turn, col, sort);
        let l = if big { &mut self.big } else { &mut self.small };
        if !when {
            l.pop();
        } else if let Some(i) = l.last_mut().filter(|_| up > 0.4 && sort != PAVE) {
            i.seed |= HANGS;
        }
    }
    // the same at a height over the sea
    #[allow(clippy::too_many_arguments)]
    fn high(&mut self, when: bool, big: bool, shape: u32, u: f32, y: f32, v: f32, half: [f32; 3], turn: f32, col: [f32; 3], sort: u32) {
        self.some(when, big, shape, u, 0.0, v, half, turn, col, sort);
        if when {
            let i = if big { self.big.last_mut() } else { self.small.last_mut() }.unwrap();
            i.at[1] = y;
            i.seed |= HANGS;
        }
    }
    fn group(self, key: u64, step: u32) -> Group {
        let (mut big, mut small) = (self.big, self.small);
        big.sort_by_key(|i| i.shape);
        small.sort_by_key(|i| i.shape);
        let n = big.len();
        big.extend(small);
        Group { key, at: self.own.at, step, items: big, big: n, solid: self.solid, cast: vec![], signs: vec![] }
    }
}
pub type Ways<'a> = &'a [(DVec2, Vec2, f32)];
pub fn ways_at(t: &Towns, p: DVec2) -> Ways<'static> {
    index(t).ways.get(&cell_of(p)).map_or(&[], |w| w)
}

// ---------------------------------------------------------------- a building site
// how far along it is counts from 0 (the first spade) to 1 (the last tile, and swept)
const FLOOR: f32 = 0.10;
const WALLS: (f32, f32) = (0.13, 0.60);
const TIMBER: (f32, f32) = (0.62, 0.72);
const TILES: (f32, f32) = (0.73, 0.88);
const JOINERY: (f32, f32) = (0.89, 0.95);
const PAINTED: (f32, f32) = (0.94, 0.99);
const STEPS: f32 = 1200.0;
pub fn step_of_site(p: f32) -> u32 {
    ((p + 1.0) * STEPS) as u32
}
// `p` below 0: it is staked out
pub fn site(ways: Ways, own: &Solid, openings: &[Opening], p: f32, key: u64) -> Group {
    let door = build::front_door(openings).at;
    let seed = own.inner.map_or(7, |i| i.seed) ^ 0x51e5;
    let mut y = yard(own, door, seed, ways);
    let h = own.half;
    let step = step_of_site(p);
    let floor = own.floor();
    // ---- pegs and a string round it
    let pegs = p < 0.05;
    for (a, b) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        y.some(pegs, false, BOX, a * h.x, -0.2, b * h.y, [0.03, 0.75, 0.03], 0.0, NEW_WOOD, BOARDS);
    }
    let (up, down) = (y.ground(0.0, -h.y).max(y.ground(0.0, h.y)), 0.45);
    for (u, v, x, z) in [(0.0, -h.y, h.x, 0.006), (0.0, h.y, h.x, 0.006), (-h.x, 0.0, 0.006, h.y), (h.x, 0.0, 0.006, h.y)] {
        y.high(pegs, false, BOX, u, up + down, v, [x, 0.012, z], 0.0, WHITE, PLAIN);
    }
    if p < 0.0 {
        return y.group(key, step);
    }
    let along = |from: (f32, f32), k: f32| from.0 + (from.1 - from.0) * k; // when in a stretch of the work something comes
    let brick = y.facts.land.wood <= 0.45 || own.inner.is_some_and(|i| i.trade != crate::houses::HOME);
    let raw = if !brick { NEW_WOOD } else { let c = stone(y.facts.land.rock); if y.facts.land.rock == build::BASALT { ROCK } else { c } };
    let sort = if brick { STONE } else { BOARDS };
    // ---- the ground is opened, a footing is laid, then a floor
    let foot = own.foot + 0.4;
    let sides = |half: Vec2| [(0.0, -half.y, half.x, 0.0), (0.0, half.y, half.x, 0.0), (half.x, 0.0, half.y, 1.0), (-half.x, 0.0, half.y, 1.0f32)]; // front, back, and the ends
    let flat_wall = |f: usize, half: Vec2, m: f32, w: f32| { let s = sides(half)[f]; let q = if f < 2 { (m, s.1) } else { (s.0, m) }; (q.0, q.1, if f < 2 { [w, 0.0, 0.13] } else { [0.13, 0.0, w] }) };
    let inner = h - 0.13;
    let mut n = 0;
    for f in 0..4 {
        let long = if f < 2 { h.x } else { h.y };
        let k = (long * 2.0 / 1.3).ceil() as i32;
        for i in 0..k {
            let w = long / k as f32;
            let m = -long + (2 * i + 1) as f32 * w;
            let (u, v, mut half) = flat_wall(f, inner, m, w);
            let ground = y.ground(u, v);
            // earth thrown out beside it, until it is laid
            let out = if f % 2 == 0 { -0.55 } else { 0.55 } * if f > 1 { -1.0 } else { 1.0 };
            let q = if f < 2 { (u, v + out) } else { (u + out, v) };
            y.some(p >= 0.004 * n as f32 && p < 0.07 + 0.0015 * n as f32, true, BLOB, q.0, -0.12, q.1, [w * 0.9, 0.42, w * 0.9], 0.3 * i as f32, EARTH, SOIL);
            half[1] = (floor - 0.04 - foot).max(0.2);
            y.high(p >= 0.03 + 0.0018 * n as f32, true, BOX, u, foot, v, half, 0.0, ROCK, STONE);
            let _ = ground;
            n += 1;
        }
    }
    let k = (h.x * 2.0 / 0.8).ceil() as i32;
    for i in 0..k {
        let w = h.x / k as f32;
        y.high(p >= along((0.085, 0.125), i as f32 / k as f32), true, BOX, -h.x + (2 * i + 1) as f32 * w, floor - 0.12, 0.0, [w - 0.01, 0.12, h.y - 0.05], 0.0, if brick { [0.20, 0.19, 0.175] } else { NEW_WOOD }, if brick { PLAIN } else { BOARDS });
    }
    // ---- walls: strips between the openings that grow a course at a time, each a little ahead of its neighbour or behind it
    let tall = own.eave - floor;
    let courses = (tall / COURSE).ceil().max(1.0);
    let risen = |k: f32| (((p - WALLS.0) / (WALLS.1 - WALLS.0)) * (courses + 3.0) - k * 3.0).floor().clamp(0.0, courses) * COURSE;
    for f in 0..4usize {
        let long = if f < 2 { h.x } else { h.y };
        let holes: Vec<&Opening> = openings.iter().filter(|o| o.face == f as u8 && o.kind != build::SIGN).collect();
        // where along the wall something begins or ends
        let mut cuts: Vec<f32> = holes.iter().flat_map(|o| [o.at - o.half.x, o.at + o.half.x]).chain([-long, long]).collect();
        cuts.sort_by(f32::total_cmp);
        for (i, c) in cuts.windows(2).enumerate().filter(|c| c.1[1] - c.1[0] > 0.02) {
            let parts = ((c[1] - c[0]) / 1.4).ceil() as i32;
            for j in 0..parts {
                let w = (c[1] - c[0]) * 0.5 / parts as f32;
                let m = c[0] + (2 * j + 1) as f32 * w;
                let top = risen(grove_unit(seed ^ (f as u32) << 8 ^ (i as u32) << 4 ^ j as u32)).min(tall);
                // what of this strip is wall, from below: between the openings that lie over each other in it
                let mut from = 0.0;
                let mut over: Vec<(f32, f32)> = holes.iter().filter(|o| (o.at - m).abs() < o.half.x).map(|o| (o.y - o.half.y, o.y + o.half.y)).collect();
                over.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (lo, hi) in over.into_iter().chain([(tall, tall)]) {
                    let to = lo.min(top);
                    let (u, v, mut half) = flat_wall(f, inner, m, w);
                    half[1] = (to - from).max(0.01);
                    y.high(to > from + 0.02, true, BOX, u, floor + from, v, half, 0.0, raw, sort);
                    from = hi;
                }
            }
        }
        // and at the end it is painted, or plastered: a skin over it, wall by wall
        for (i, c) in cuts.windows(2).enumerate().filter(|c| c.1[1] - c.1[0] > 0.02) {
            let (w, m) = ((c[1] - c[0]) * 0.5, (c[1] + c[0]) * 0.5);
            let mut from = 0.0;
            let mut over: Vec<(f32, f32)> = holes.iter().filter(|o| (o.at - m).abs() < o.half.x).map(|o| (o.y - o.half.y, o.y + o.half.y)).collect();
            over.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (lo, hi) in over.into_iter().chain([(tall, tall)]) {
                let (u, v, mut half) = flat_wall(f, h, m, w + 0.01);
                half[if f < 2 { 2 } else { 0 }] = 0.015;
                half[1] = (lo - from).max(0.01);
                y.high(lo > from + 0.02 && p >= along(PAINTED, (f as f32 + i as f32 / cuts.len() as f32) * 0.25), true, BOX, u, floor + from, v, half, 0.0, own.paint, if brick { PLAIN } else { BOARDS });
                from = hi;
            }
        }
        // ---- windows and doors
        for (i, o) in holes.iter().enumerate() {
            let there = p >= along(JOINERY, (f as f32 + i as f32 / holes.len() as f32) * 0.25);
            let (u, v, _) = flat_wall(f, h - 0.1, o.at, o.half.x);
            let leaf = if f < 2 { [o.half.x, o.half.y * 2.0, 0.03] } else { [0.03, o.half.y * 2.0, o.half.x] };
            let bar = |w: f32, high: f32| if f < 2 { [w, high, 0.05] } else { [0.05, high, w] };
            let low = floor + o.y - o.half.y;
            if o.kind == build::WINDOW {
                y.high(there, false, BOX, u, low, v, leaf, 0.0, [0.05, 0.07, 0.085], DARK);
                y.high(there, false, BOX, u, low + o.half.y - 0.03, v, bar(o.half.x, 0.06), 0.0, WHITE, PLAIN);
                y.high(there, false, BOX, u, low, v, bar(0.03, o.half.y * 2.0), 0.0, WHITE, PLAIN);
                y.high(there, false, BOX, u, low - 0.05, v, bar(o.half.x + 0.06, 0.07), 0.0, WHITE, PLAIN);
                y.high(there, false, BOX, u, low + o.half.y * 2.0 - 0.02, v, bar(o.half.x + 0.06, 0.07), 0.0, WHITE, PLAIN);
            } else {
                y.high(there, true, BOX, u, low, v, leaf, 0.0, WOOD.map(|c| c * 1.3), BOARDS);
            }
        }
    }
    // ---- the gables, narrower with every course
    let rise = own.ridge - own.eave;
    let n = (rise / 0.42).ceil().max(1.0) as i32;
    for f in 2..4usize {
        for i in 0..n {
            let (lo, k) = (rise * i as f32 / n as f32, (i as f32 + 0.75) / n as f32);
            let (u, v, mut half) = flat_wall(f, inner, 0.0, (h.y * (1.0 - k)).max(0.1));
            half[1] = rise / n as f32;
            y.high(p >= along((0.58, 0.66), (i as f32 + (f - 2) as f32 * 0.5) / n as f32), true, BOX, u, own.eave + lo, v, half, 0.0, raw, sort);
        }
    }
    // ---- rafters, the ridge, and on them the tiles from the eaves up
    let slope = rise / h.y;
    let (reach, low) = (h.y + OUT, own.eave - slope * OUT);
    let n = (h.x * 2.0 / 0.85).ceil() as i32 + 1;
    for i in 0..n {
        let u = -h.x + 0.08 + (h.x * 2.0 - 0.16) * i as f32 / (n - 1) as f32;
        for s in [-1.0f32, 1.0] {
            let turn = if s < 0.0 { 0.0 } else { std::f32::consts::PI };
            y.high(p >= along(TIMBER, i as f32 / n as f32), true, LEAN, u, low, s * reach * 0.5, [0.045, slope * reach, reach * 0.5], turn, NEW_WOOD, BOARDS);
        }
    }
    y.high(p >= TIMBER.0, true, BOX, 0.0, own.ridge - 0.12, 0.0, [h.x, 0.16, 0.05], 0.0, NEW_WOOD, BOARDS);
    let (rows, cols) = (((reach / 0.8).ceil() as i32).clamp(3, 7), ((h.x + OUT) * 2.0 / 1.25).ceil() as i32);
    for s in [-1.0f32, 1.0] {
        let turn = if s < 0.0 { 0.0 } else { std::f32::consts::PI };
        for (r, c) in (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))) {
            let (w, deep) = ((h.x + OUT) / cols as f32, reach / rows as f32);
            let from = r as f32 * deep;
            let when = along(TILES, ((r as f32 + c as f32 / cols as f32) / rows as f32 + if s > 0.0 { 0.12 } else { 0.0 }) / 1.13);
            let u = -(h.x + OUT) + (2 * c + 1) as f32 * w;
            // (each row a little over the one below)
            y.high(p >= when, true, LEAN, u, low + slope * from + 0.10 + 0.012 * (r % 2) as f32, s * (reach - from - deep * 0.5), [w, slope * (deep + 0.05), deep * 0.5 + 0.025], turn, own.cover, BOARDS);
        }
    }
    y.high(p >= TILES.1, true, BOX, 0.0, own.ridge + 0.06, 0.0, [h.x + OUT, 0.13, 0.11], 0.0, own.cover.map(|c| c * 0.8), BOARDS);
    let u = if door > 0.0 { -h.x * 0.55 } else { h.x * 0.55 };
    let stack = (own.ridge - own.eave) * 0.75 + 1.0;
    for i in 0..4 {
        y.high(p >= along((0.82, 0.88), i as f32 / 4.0), true, BOX, u, own.eave + rise * 0.3 + stack * i as f32 / 4.0, h.y * 0.12, [0.34, stack / 4.0, 0.3], 0.0, [0.27, 0.10, 0.06], STONE);
    }
    // ---- the scaffolding goes up with the walls and comes down when the roof is on
    let lift = 1.75;
    let far = 0.85;
    let decks = ((tall - 0.6) / lift).floor() as i32;
    for f in 0..4usize {
        let long = if f < 2 { h.x } else { h.y } + if f < 2 { far } else { 0.3 };
        let k = (long * 2.0 / 2.3).ceil() as i32;
        let gone = 0.885 + 0.012 * f as f32;
        for d in 1..=decks {
            let up = floor + d as f32 * lift - 0.3;
            // (needed once the wall is as high as one can reach from below)
            let from = WALLS.0 + (WALLS.1 - WALLS.0) * ((d as f32 * lift - 0.7) / tall).clamp(0.0, 1.0);
            for i in 0..k {
                let w = long / k as f32;
                let (u, v, half) = flat_wall(f, h + far * 0.55, -long + (2 * i + 1) as f32 * w, w);
                let half = if f < 2 { [half[0], 0.05, 0.32] } else { [0.32, 0.05, half[2]] };
                y.high(p >= from + 0.004 * i as f32 && p < gone, true, BOX, u, up, v, half, 0.0, OLD_WOOD.map(|c| c * 1.3), BOARDS);
            }
        }
        for i in 0..=k {
            let m = -long + 2.0 * long * i as f32 / k as f32;
            let (u, v, _) = flat_wall(f, h + far, m, 0.05);
            let ground = y.ground(u, v);
            let top = floor + decks as f32 * lift + 0.7;
            // on the way to the door there is none
            let free = f == 0 && (m - door).abs() < 0.9;
            y.high(decks > 0 && !free && p >= WALLS.0 + 0.10 && p < gone, true, ROUND, u, ground - 0.2, v, [0.05, top - ground + 0.2, 0.05], 0.0, OLD_WOOD.map(|c| c * 1.2), PLAIN);
        }
    }
    if decks > 0 {
        // a ladder to the first planks
        let (u, up) = (h.x * if door > 0.0 { -0.5 } else { 0.5 }, floor + lift - 0.3);
        let ground = y.ground(u, -h.y - 2.0);
        ladder(&mut y, p >= WALLS.0 + 0.12 && p < 0.885, u, -h.y - far - 0.12, ground, up + 0.7 - ground);
    }
    // ---- what is needed for it lies before it and dwindles
    let front = -h.y - 2.6;
    let places = [(h.x * 0.7, front, 0.0), (-h.x * 0.7, front, 0.0), (h.x + 2.4, 0.0, 1.571), (-h.x - 2.4, 0.0, 1.571), (h.x + 2.4, h.y, 1.571), (-h.x - 2.4, h.y, 1.571), (0.0, h.y + 2.8, 0.0), (h.x * 0.8, h.y + 2.8, 0.0), (-h.x * 0.8, h.y + 2.8, 0.0f32)];
    let mut free = places.into_iter();
    let mut room = |y: &mut Yard, half: Vec2| free.by_ref().find(|q| y.room(q.0, q.1, half, q.2));
    if let Some((u, v, turn)) = room(&mut y, Vec2::new(1.0, 0.6)) {
        // stones, or boards, for the walls
        let (left, there) = (1.0 - ((p - WALLS.0) / (WALLS.1 - WALLS.0)).clamp(0.0, 1.0), p > 0.05);
        let layers = (left * 5.0).ceil() as i32;
        for k in 0..5 {
            y.some(there && k < layers, true, BOX, u, k as f32 * 0.2 - 0.05, v, [0.95 - 0.03 * k as f32, 0.21, 0.5 - 0.02 * k as f32], turn, raw, sort);
        }
        if there && layers > 0 { y.block(u, v, Vec2::new(0.95, 0.5), turn, layers as f32 * 0.2); }
    }
    if let Some((u, v, turn)) = room(&mut y, Vec2::new(0.95, 0.95)) {
        // sand, and a trough to mix it in
        let left = 1.0 - ((p - 0.1) / 0.85).clamp(0.0, 1.0);
        let r = 0.35 + 0.6 * left;
        y.some(p > 0.02 && p < 0.955, true, CONE, u, -0.08, v, [r, r * 0.75, r], turn, [0.36, 0.28, 0.15], SOIL);
        y.some(p > 0.03 && p < 0.955, false, BOX, u + 0.9 * turn.sin().abs(), 0.0, v - 0.9 * turn.cos().abs(), [0.45, 0.26, 0.28], turn, OLD_WOOD, BOARDS);
        if p > 0.02 && p < 0.955 { y.block(u, v, Vec2::splat(r * 0.7), 0.0, r * 0.6); }
    }
    if let Some((u, v, turn)) = room(&mut y, Vec2::new(1.5, 0.45)) {
        // beams for the roof
        let left = 1.0 - ((p - TIMBER.0) / (TIMBER.1 - TIMBER.0)).clamp(0.0, 1.0);
        let there = p > 0.4 && left > 0.0;
        for k in 0..4 {
            let side = 0.2 * (k % 2 * 2 - 1) as f32;
            let (u, v) = if turn == 0.0 { (u, v + side) } else { (u + side, v) };
            y.some(there && (k as f32) < left * 4.0, true, BOX, u, 0.02 + (k / 2) as f32 * 0.17, v, [1.45, 0.15, 0.16], turn, NEW_WOOD, BOARDS);
        }
        if there { y.block(u, v, Vec2::new(1.45, 0.4), turn, 0.4); }
    }
    if let Some((u, v, turn)) = room(&mut y, Vec2::new(0.7, 0.5)) {
        // tiles, stood on edge
        let left = 1.0 - ((p - TILES.0) / (TILES.1 - TILES.0)).clamp(0.0, 1.0);
        let there = p > 0.6 && left > 0.0;
        for k in 0..3 {
            y.some(there && (k as f32) < left * 3.0, true, BOX, u, k as f32 * 0.31, v, [0.65 - 0.06 * k as f32, 0.3, 0.4], turn, own.cover, BOARDS);
        }
        if there { y.block(u, v, Vec2::new(0.65, 0.4), turn, 0.8); }
    }
    // nobody walks through it
    let at = Vec2::ZERO;
    let wall = risen(0.5);
    y.block(at.x, at.y, h, 0.0, 0.0);
    let b = y.solid.last_mut().unwrap();
    (b.foot, b.top) = (own.foot, if p < 0.03 { own.foot } else if p < WALLS.0 { floor + 0.5 } else { floor + wall.max(0.9) });
    let mut g = y.group(key, step);
    if p > (TILES.0 + TILES.1) * 0.5 {
        // (the rows of tiles are too thin to be followed one by one)
        g.cast.push(rays::Caster { at: own.at, foot: own.eave, high: rise - 0.1, along: own.along, half: h - 0.1, gable: true, colour: own.cover });
    }
    g
}
fn grove_unit(h: u32) -> f32 {
    (worldsim::grid::hash(h) >> 8) as f32 / 16777216.0
}
// a ladder that leans against something at (u, v), from ground `y0`, so high
fn ladder(y: &mut Yard, when: bool, u: f32, v: f32, y0: f32, high: f32) {
    let deep = high * 0.14;
    for s in [-0.2f32, 0.2] {
        y.high(when, true, LEAN, u + s, y0 - 0.05, v - deep, [0.03, high, deep], 0.0, OLD_WOOD.map(|c| c * 1.4), PLAIN);
    }
    let n = (high / 0.32) as i32;
    for i in 1..n {
        let k = i as f32 / n as f32;
        y.high(when, false, BOX, u, y0 + high * k, v - deep * 2.0 * (1.0 - k), [0.2, 0.035, 0.02], 0.0, OLD_WOOD.map(|c| c * 1.4), PLAIN);
    }
}
// somebody mends a house: a ladder at its eaves and what they need on the ground. roof: tiles, else a trough and a heap
pub fn mended(t: &Towns, own: &Solid, roof: bool, key: u64) -> Option<Group> {
    mending(t, own, roof).map(|m| m.0.group(key, roof as u32))
}
// where whoever does it stands: at the foot of the ladder, and at what lies ready
pub fn mender_spots(t: &Towns, own: &Solid, roof: bool) -> Vec<(DVec2, f32)> {
    let (back, h) = (own.back(), own.half);
    let abs = |q: Vec2| own.at + own.turn(q).as_dvec2();
    // (no room for a ladder: somewhere before the house, or beside it)
    let l = mending(t, own, roof).map_or_else(|| {
        let beside = [1.2f32, 1.7, 2.4, 3.2].into_iter().flat_map(|far| (0..9).map(move |i| Vec2::new(h.x * (i as f32 / 4.0 - 1.0), -h.y - far)).chain([-1.0f32, 1.0].into_iter().flat_map(move |s| (0..5).map(move |i| Vec2::new(s * (h.x + far), h.y * (i as f32 / 2.0 - 1.0))))));
        beside.filter(|q| super::clear(abs(*q), 0.3)).take(1).collect()
    }, |m| m.1);
    l.into_iter().map(|q| (abs(q), back.x.atan2(back.y))).collect()
}
fn mending<'a>(t: &Towns, own: &'a Solid, roof: bool) -> Option<(Yard<'a>, Vec<Vec2>)> {
    let inner = own.inner?;
    let openings = build::openings(&inner);
    let door = build::front_door(&openings).at;
    let mut y = yard(own, door, inner.seed ^ 0x3e2d, ways_at(t, own.at));
    let h = own.half;
    // where along the front no window is behind it
    let clear = |m: f32| openings.iter().filter(|o| o.face == 0 && o.storey == 0).all(|o| (o.at - m).abs() > o.half.x + 0.3);
    let n = (h.x * 2.0 / 0.25) as i32;
    // (what the yard has there already stays: a fence, a bed, a bench)
    let bare = |u: f32, v: f32, r: f32| super::clear(own.at + own.turn(Vec2::new(u, v)).as_dvec2(), r);
    let off = if roof { OUT + 0.12 } else { 0.1 };
    let high = |ground: f32| own.eave - ground + if roof { 0.7 } else { -0.3 };
    let foot = |ground: f32| -h.y - off - high(ground) * 0.28;
    let u = (1..n).map(|k| -h.x + k as f32 * 0.25).filter(|m| clear(*m) && y.fits(*m, -h.y - 1.7, Vec2::new(0.3, 0.4), 0.0, false) && { let v = foot(y.ground(*m, -h.y - 1.0)); bare(*m, v, 0.25) && bare(*m, v - 0.5, 0.3) }).max_by(|a, b| (a - door).abs().total_cmp(&(b - door).abs()))?;
    let ground = y.ground(u, -h.y - 1.0);
    let high = high(ground);
    ladder(&mut y, true, u, -h.y - off, ground, high);
    let mut spots = vec![Vec2::new(u, foot(ground) - 0.5)];
    let q = [(u + 1.3, -h.y - 1.9), (u - 1.3, -h.y - 1.9), (u + 2.2, -h.y - 1.9), (u - 2.2, -h.y - 1.9)].into_iter().find(|q| bare(q.0, q.1, 0.5) && bare(q.0, q.1 - 0.75, 0.3) && y.room(q.0, q.1, Vec2::new(0.5, 0.4), 0.0));
    if let Some((u, v)) = q {
        if roof {
            for k in 0..2 {
                y.some(true, false, BOX, u, k as f32 * 0.3, v, [0.45 - 0.08 * k as f32, 0.29, 0.3], 0.1, own.cover, BOARDS);
            }
        } else {
            y.some(true, false, CONE, u, -0.05, v, [0.45, 0.35, 0.45], 0.0, [0.36, 0.28, 0.15], SOIL);
            y.some(true, false, ROUND, u + 0.55, 0.0, v - 0.1, [0.15, 0.28, 0.15], 0.0, IRON, DARK);
        }
        y.block(u, v, Vec2::new(0.45, 0.3), 0.0, 0.6);
        spots.push(Vec2::new(u, v - 0.75));
    }
    Some((y, spots))
}

// ---------------------------------------------------------------- the dead of a place
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grave {
    pub who: u32,
    pub row: usize, // which of the places
    pub days: i32,  // since they were buried; less than 0: they will be, 0: today
    pub loved: bool, // somebody comes with flowers
}
const PLOT: (f32, f32) = (1.75, 2.85);
// how many there is room for
pub fn room_for(g: &towns::Plot) -> usize {
    let (n, m) = rows(g);
    n * m
}
fn rows(g: &towns::Plot) -> (usize, usize) {
    ((((g.half.x - 1.6) / PLOT.0).floor() as usize) * 2, ((g.half.y * 2.0 - 1.6) / PLOT.1).floor() as usize)
}
// the middle of the k-th, and which way its foot looks: (along, towards the back) of the plot. The first ones lie furthest back
fn grave_at(g: &towns::Plot, k: usize) -> Vec2 {
    let (n, _) = rows(g);
    let (i, j) = (k % n, k / n);
    // half on each side of the way through the middle
    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
    Vec2::new(side * (1.35 + (i / 2) as f32 * PLOT.0), g.half.y - 1.1 - (j as f32 + 0.5) * PLOT.1)
}
pub fn grave_spot(g: &towns::Plot, k: usize) -> DVec2 {
    on_plot(g, grave_at(g, k))
}
pub fn stone_spot(g: &towns::Plot, k: usize) -> DVec2 {
    on_plot(g, grave_at(g, k) + Vec2::new(0.0, 1.05))
}
fn on_plot(g: &towns::Plot, q: Vec2) -> DVec2 {
    g.at + (g.along * q.x + Vec2::new(-g.along.y, g.along.x) * q.y).as_dvec2()
}
// Where people stand round a grave, so many of them, the nearest first, and where whoever digs it does. Not on the other graves, nor in the wall
pub fn round_grave(g: &towns::Plot, own: &Grave, all: &[Grave], n: usize) -> (Vec<(DVec2, f32)>, (DVec2, f32)) {
    let (q, back) = (grave_at(g, own.row), Vec2::new(-g.along.y, g.along.x));
    let abs = |p: Vec2| g.at + (g.along * p.x + back * p.y).as_dvec2();
    let face = |p: Vec2| { let d = q - p; let d = g.along * d.x + back * d.y; d.x.atan2(d.y) };
    // (beside the heap, towards the way through the middle)
    let dig = q + Vec2::new(if q.x > 0.0 { -0.85 } else { 0.85 }, -1.1);
    let mut l: Vec<(f32, Vec2)> = vec![];
    for (i, j) in (-14..=14).flat_map(|i| (-14..=14).map(move |j| (i, j))) {
        let p = q + Vec2::new(i as f32, j as f32) * 0.4;
        let d = (p - q).abs();
        if (p - dig).length() < 0.8 {
            continue;
        }
        if (g.half - 1.0 - p.abs()).min_element() < 0.0 || d.x < 0.85 && d.y < 1.4 || (p - q - Vec2::new(0.0, -1.75)).length() < 1.0 {
            continue;
        }
        // stones stand at the head, and nobody treads on fresh earth
        if all.iter().any(|o| { let c = p - grave_at(g, o.row); (c - Vec2::new(0.0, 1.05)).abs().cmplt(Vec2::new(0.65, 0.4)).all() || o.days >= -1 && o.days < 200 && c.abs().cmplt(Vec2::new(0.65, 1.2)).all() }) {
            continue;
        }
        l.push(((p - q).length() + if p.y > q.y + 1.0 { 1.5 } else { 0.0 }, p));
    }
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut o: Vec<Vec2> = vec![];
    for (_, p) in l {
        if o.len() < n && o.iter().all(|r| r.distance(p) > 0.78) {
            o.push(p);
        }
    }
    (o.into_iter().map(|p| (abs(p), face(p))).collect(), (abs(dig), face(dig)))
}
// hour: of a day somebody is buried
pub fn graves(g: &towns::Plot, dead: &[Grave], rock: u8, hour: f32, key: u64) -> Group {
    let own = flat(g.at, g.along, g.half);
    let mut y = yard(&own, f32::MAX, key as u32 ^ 0x6a4e, &[]);
    y.houses.clear();
    let h = g.half;
    let col = stone(if rock == build::GRAVEL { build::LIMESTONE } else { rock });
    let wall = col.map(|c| c * 0.55 + 0.03);
    // ---- a low wall round it, open before the way through
    let run = |y: &mut Yard, a: Vec2, b: Vec2| {
        let d = b - a;
        let n = (d.length() / 1.9).ceil() as i32;
        for k in 0..n {
            let m = a + d * ((k as f32 + 0.5) / n as f32);
            let turn = d.y.atan2(d.x);
            y.put(true, BOX, m.x, -0.3, m.y, [d.length() / n as f32 * 0.5 + 0.01, 1.05, 0.16], turn, wall, STONE);
            y.put(true, BOX, m.x, 0.74, m.y, [d.length() / n as f32 * 0.5 + 0.02, 0.07, 0.2], turn, wall.map(|c| c * 1.2), PLAIN);
            y.block(m.x, m.y, Vec2::new(d.length() / n as f32 * 0.5, 0.16), turn, 0.8);
        }
    };
    let gate = 1.9;
    for (a, b) in [((-h.x, h.y), (h.x, h.y)), ((-h.x, -h.y), (-h.x, h.y)), ((h.x, -h.y), (h.x, h.y)), ((-h.x, -h.y), (-gate, -h.y)), ((gate, -h.y), (h.x, -h.y))] {
        run(&mut y, a.into(), b.into());
    }
    for s in [-gate, gate] {
        y.put(true, BOX, s, -0.3, -h.y, [0.24, 1.75, 0.24], 0.0, wall.map(|c| c * 1.1), STONE);
        y.put(true, CONE, s, 1.42, -h.y, [0.3, 0.3, 0.3], 0.785, wall, PLAIN);
        y.block(s, -h.y, Vec2::splat(0.24), 0.0, 1.5);
    }
    // ---- the graves
    for d in dead {
        let q = grave_at(g, d.row);
        let mut r = Dice(worldsim::grid::hash(d.who ^ 0x9a4e));
        y.dice = Dice(worldsim::grid::hash(d.who ^ 0x11));
        let head = q.y + 1.05;
        let open = d.days < 0 || d.days == 0 && hour < 12.6;
        if d.days < -1 {
            continue;
        }
        if open {
            // the ground is open, the earth beside it, and on the day itself the coffin stands over it until it is let down
            y.put(true, BOX, q.x, -0.2, q.y, [0.45, 0.225, 1.0], 0.0, [0.010, 0.007, 0.005], PLAIN);
            for (x, z, a, b) in [(0.5f32, 0.0, 0.07, 1.05f32), (-0.5, 0.0, 0.07, 1.05), (0.0, 1.05, 0.5, 0.07), (0.0, -1.05, 0.5, 0.07)] {
                y.put(false, BOX, q.x + x, -0.1, q.y + z, [a, 0.17, b], 0.0, EARTH, SOIL);
            }
            // (it goes back in, spade by spade)
            let left = if d.days == 0 { 1.0 - ((hour - 11.8) / 0.8).clamp(0.0, 1.0) } else { 1.0 };
            let side = if q.x > 0.0 { 1.0 } else { -1.0 };
            y.put(true, BLOB, q.x + side * 0.0, -0.15, q.y - 1.75, [0.75 * left + 0.1, 0.75 * left + 0.1, 0.5 * left + 0.1], 0.0, EARTH, SOIL);
            if d.days == 0 && hour < 11.4 {
                for z in [-0.5f32, 0.5] {
                    y.put(false, BOX, q.x, 0.06, q.y + z, [0.72, 0.08, 0.05], 0.0, NEW_WOOD, BOARDS);
                }
                y.put(true, BOX, q.x, 0.14, q.y, [0.29, 0.36, 0.92], 0.0, WOOD.map(|c| c * 0.9), BOARDS);
                y.put(true, BOX, q.x, 0.5, q.y, [0.31, 0.04, 0.95], 0.0, WOOD.map(|c| c * 1.2), PLAIN);
                for k in 0..7 {
                    let a = k as f32 * 0.9;
                    let c = r.of(&FLOWER);
                    y.put(false, BLOB, q.x + a.cos() * 0.14, 0.53, q.y + 0.2 + a.sin() * 0.2, [0.07, 0.1, 0.07], a, c, PLAIN);
                }
            } else if left < 1.0 {
                y.put(true, BLOB, q.x, -0.25 + 0.1 * (1.0 - left), q.y, [0.5, 0.5 * (1.0 - left) + 0.1, 1.05], 0.0, EARTH, SOIL);
            }
            continue;
        }
        let fresh = d.days < 200;
        if fresh {
            // it settles in the first half year
            let k = 1.0 - d.days as f32 / 200.0;
            y.put(true, BLOB, q.x, -0.3 + 0.08 * k, q.y, [0.5, 0.45 + 0.2 * k, 1.05], 0.0, if d.days < 60 { EARTH } else { EARTH.map(|c| c * 0.6 + 0.02) }, SOIL);
        } else {
            y.put(true, BOX, q.x, -0.2, q.y - 0.05, [0.42, 0.26, 0.95], 0.0, TURF, LEAVES);
        }
        if d.days < 60 {
            // a cross of wood until the stone is cut
            y.put(true, BOX, q.x, -0.2, head, [0.045, 1.25, 0.03], 0.0, NEW_WOOD, BOARDS);
            y.put(true, BOX, q.x, 0.7, head, [0.27, 0.09, 0.03], 0.0, NEW_WOOD, BOARDS);
        } else {
            let old = (d.days as f32 / 365.0 / 40.0).min(1.0);
            let c = col.map(|c| (c * 0.75 + 0.05) * (1.1 - 0.45 * old));
            let (w, high) = (r.in_(0.24, 0.34), r.in_(0.62, 0.98) - 0.12 * old);
            match (r.f() * 4.0) as i32 {
                0 => {
                    y.put(true, BOX, q.x, -0.2, head, [0.075, high + 0.45, 0.06], 0.0, c, PLAIN);
                    y.put(true, BOX, q.x, high - 0.15, head, [0.26, 0.14, 0.06], 0.0, c, PLAIN);
                    y.put(true, BOX, q.x, -0.1, head, [0.2, 0.22, 0.14], 0.0, c, STONE);
                }
                1 => {
                    y.put(true, BOX, q.x, -0.2, head, [w, high + 0.2, 0.07], 0.0, c, PLAIN);
                    y.put(true, GABLE, q.x, high - 0.01, head, [0.07, 0.17, w], 1.5708, c, PLAIN);
                }
                2 => {
                    y.put(true, BOX, q.x, -0.2, head, [w, high * 0.8 + 0.2, 0.07], 0.0, c, PLAIN);
                    y.put(true, BOX, q.x, high * 0.8 - 0.01, head, [w * 0.7, 0.12, 0.07], 0.0, c, PLAIN);
                }
                _ => {
                    y.put(true, BOX, q.x, -0.1, head, [w + 0.06, 0.2, 0.14], 0.0, c, PLAIN);
                    y.put(true, BOX, q.x, 0.08, head, [w, high * 0.85, 0.06], 0.0, c, PLAIN);
                }
            }
            y.block(q.x, head, Vec2::new(w, 0.1), 0.0, high);
        }
        if d.loved || d.days < 40 {
            let n = if d.days < 40 { 14 } else { 5 };
            for _ in 0..n {
                let (a, b) = (r.in_(-0.3, 0.3), if d.days < 40 { r.in_(-0.7, 0.8) } else { r.in_(0.55, 0.85) });
                let c = r.of(&FLOWER);
                y.put(false, BLOB, q.x + a, if fresh { 0.22 } else { 0.05 }, q.y + b, [0.06, 0.12, 0.06], a, c, PLAIN);
                y.put(false, BLOB, q.x + a + 0.05, if fresh { 0.16 } else { 0.02 }, q.y + b, [0.08, 0.1, 0.08], b, LEAF[1], LEAVES);
            }
        }
    }
    y.group(key, step_of_graves(dead, hour))
}
// what is seen of them changes when this does
pub fn step_of_graves(dead: &[Grave], hour: f32) -> u32 {
    let today = dead.iter().any(|d| d.days == 0);
    dead.iter().fold(if today { 1 + (hour >= 11.4) as u32 + ((hour - 11.8) * 12.0).clamp(0.0, 10.0) as u32 } else { 0 }, |a, d| a.wrapping_mul(31).wrapping_add(d.who ^ (d.days.clamp(-2, 400) as u32) << 20))
}

// ---------------------------------------------------------------- a wedding
// On a green: where the arch stands, and where the two stand under it and so many before them, in rows, each row between those in front
pub fn before_arch(g: &towns::Plot, guests: usize) -> (DVec2, Vec<(DVec2, f32)>) {
    let face = |d: Vec2| { let d = g.along * d.x + Vec2::new(-g.along.y, g.along.x) * d.y; d.x.atan2(d.y) };
    let two = Vec2::new(0.0, 2.1);
    let mut l = vec![(on_plot(g, two - Vec2::X * 0.42), face(Vec2::X)), (on_plot(g, two + Vec2::X * 0.42), face(-Vec2::X))];
    for i in 0..guests {
        let (row, n) = (i / 6, (guests - i / 6 * 6).min(6));
        let u = ((i % 6) as f32 - (n - 1) as f32 * 0.5) * 0.98 + if row % 2 == 1 && n == 6 { 0.3 } else { 0.0 };
        let q = Vec2::new(u, 0.35 - row as f32 * 1.05 + 0.05 * u * u);
        l.push((on_plot(g, q), face(two - q)));
    }
    (on_plot(g, Vec2::new(0.0, 2.3)), l)
}
// an arch of green and flowers to stand under, and benches for the old
pub fn arch(at: DVec2, along: Vec2, key: u64) -> Group {
    let own = flat(at, along, Vec2::new(1.0, 0.4));
    let mut y = yard(&own, f32::MAX, key as u32 ^ 0xa4c4, &[]);
    for s in [-1.0f32, 1.0] {
        y.put(true, BOX, s * 1.05, -0.2, 0.0, [0.05, 2.45, 0.05], 0.0, WHITE, PLAIN);
        y.block(s * 1.05, 0.0, Vec2::splat(0.1), 0.0, 2.2);
    }
    let n = 26;
    for k in 0..n {
        // up the one post, over, and down the other
        let a = k as f32 / (n - 1) as f32 * 2.0 - 1.0;
        let (u, up) = if a.abs() > 0.45 { (a.signum() * 1.05, 2.3 - (a.abs() - 0.45) / 0.55 * 1.9) } else { (a / 0.45 * 1.05, 2.3 + 0.28 * (1.0 - (a / 0.45).powi(2))) };
        let (r, w) = (y.dice.in_(0.15, 0.24), y.dice.in_(-0.05, 0.05));
        let leaf = y.dice.of(&LEAF);
        y.put(true, BLOB, u, up - r, w, [r, r * 1.8, r], a, leaf, LEAVES);
        for _ in 0..2 {
            let (du, dy, dv) = (y.dice.in_(-0.15, 0.15), y.dice.in_(-0.12, 0.14), if y.dice.f() < 0.5 { -0.15 } else { 0.15 });
            let c = y.dice.of(&[[0.75, 0.72, 0.68], [0.70, 0.35, 0.38], [0.75, 0.72, 0.68], [0.65, 0.45, 0.10]]);
            y.put(false, BLOB, u + du, up + dy, dv, [0.055, 0.1, 0.055], a, c, PLAIN);
        }
    }
    for i in y.big.iter_mut().chain(&mut y.small) {
        i.seed |= HANGS;
    }
    y.group(key, 0)
}

// ---------------------------------------------------------------- a household on the move
// A hand cart with what they own. It is where they are, so it is drawn anew for every picture (`roll`)
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cart {
    pub at: DVec2,
    pub way: Vec2, // where it is pulled to
    pub seed: u32,
    pub load: f32, // 0 empty .. 1 full
}
static CARTS: Mutex<Vec<Cart>> = Mutex::new(vec![]);
pub fn roll(l: Vec<Cart>) {
    *CARTS.lock().unwrap_or_else(|e| e.into_inner()) = l;
}
pub fn rolling() -> Vec<Cart> {
    CARTS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
pub fn cart(c: &Cart) -> Vec<Item> {
    let own = flat(c.at, c.way, Vec2::new(1.0, 0.5));
    let mut y = Yard { own: &own, houses: vec![], ways: &[], centres: vec![], door: f32::MAX, facts: Default::default(), seed: c.seed, year: towns::year(), dice: Dice(c.seed ^ 0xca47), taken: vec![], big: vec![], small: vec![], solid: vec![], lamps: vec![], trees: vec![], stand_in: vec![] };
    let col = y.dice.of(&[WOOD, OLD_WOOD, [0.07, 0.11, 0.10], [0.20, 0.07, 0.04]]);
    y.put(true, BOX, 0.0, 0.5, 0.0, [0.9, 0.07, 0.5], 0.0, col, BOARDS);
    for s in [-1.0f32, 1.0] {
        y.put(true, BOX, 0.0, 0.57, s * 0.5, [0.9, 0.2, 0.03], 0.0, col, BOARDS);
        y.put(true, WHEEL, -0.1, 0.0, s * 0.6, [0.42, 0.84, 0.045], 0.0, WOOD, BOARDS);
        y.put(false, WHEEL, -0.1, 0.33, s * 0.6, [0.09, 0.18, 0.07], 0.0, IRON, DARK);
        y.put(true, BOX, 1.4, 0.62, s * 0.36, [0.55, 0.05, 0.03], 0.0, col, BOARDS);
    }
    y.put(true, BOX, 1.93, 0.62, 0.0, [0.03, 0.05, 0.38], 0.0, col, BOARDS);
    // a chest, bedding, a chair on top, a bundle, a basket, a pot
    let cloth = y.dice.of(&CLOTHES);
    let all: [(u32, f32, f32, f32, [f32; 3], f32, [f32; 3], u32); 8] = [
        (BOX, -0.45, 0.57, 0.0, [0.38, 0.42, 0.40], 0.0, WOOD, BOARDS),
        (BOX, 0.42, 0.57, 0.1, [0.42, 0.26, 0.34], 0.05, WHITE, CLOTH),
        (BLOB, 0.45, 0.80, -0.05, [0.36, 0.42, 0.30], 0.4, cloth, CLOTH),
        (BOX, -0.45, 1.36, 0.05, [0.2, 0.04, 0.2], 0.3, NEW_WOOD, BOARDS),
        (BOX, -0.62, 1.0, 0.05, [0.02, 0.85, 0.18], 0.3, NEW_WOOD, BOARDS),
        (BOX, -0.3, 1.0, -0.1, [0.02, 0.38, 0.02], 0.3, NEW_WOOD, BOARDS),
        (ROUND, 0.75, 0.57, -0.30, [0.15, 0.28, 0.15], 0.0, HAY, STRAW),
        (ROUND, 0.05, 0.57, -0.36, [0.12, 0.22, 0.12], 0.0, IRON, DARK),
    ];
    for (k, (shape, u, up, v, half, turn, col, sort)) in all.into_iter().enumerate() {
        y.some((k as f32) < c.load * 8.0, true, shape, u, up, v, half, turn, col, sort);
    }
    let base = own.foot;
    let mut l = y.big;
    l.extend(y.small);
    // (all of it on the height of its middle: it is one thing)
    for i in &mut l {
        i.at[1] = base + (i.at[1] - land_abs(i.at[0] as f64, i.at[2] as f64).0);
        i.seed |= HANGS;
    }
    l
}
pub(super) const CART: usize = 24; // things a cart is made of, at most

// ---------------------------------------------------------------- a scene made by hand (look.rs)
pub fn made(l: Vec<Group>) {
    lay(l.into_iter().map(Arc::new).collect());
}

#[cfg(test)]
mod tests {
    use super::*;
    fn houses() -> Vec<(Solid, Vec<Opening>)> {
        crate::world::set_world(&crate::params::Params::default());
        [(None, 0), (None, 0), (None, 0), (Some(worldsim::people::trades::BAKER), 5), (Some(worldsim::people::trades::FARM), 9), (None, 0)].iter().enumerate().map(|(i, (trade, most))| {
            let half = [Vec2::new(4.6, 3.4), Vec2::new(3.4, 3.0), Vec2::new(5.5, 4.0), Vec2::new(5.0, 4.4), Vec2::new(8.0, 5.0), Vec2::new(4.0, 3.6)][i];
            towns::planned_by_hand(&towns::Made1 { at: Vec2::new(4000.0 + 60.0 * i as f32, 4000.0), way: 0.4 * i as f32, half, trade: *trade, most: *most, seed: 31 + 7 * i as u32 }, towns::DUE + i as u32)
        }).collect()
    }
    // A house grows a piece at a time: what is there stays as it is, and where, until its time is over. At the end nothing is left of the work, and
    // all of it stands where the house will
    #[test]
    fn a_house_grows() {
        if !std::path::Path::new(&crate::landmap::dir()).join("height.bin").is_file() {
            return println!("SKIPPED: no world in {}", crate::landmap::dir());
        }
        let place = |i: &Item| (i.shape, i.at.map(f32::to_bits), i.way.to_bits());
        for (own, openings) in houses() {
            let (mut before, mut most, mut at_once): (HashMap<_, Item>, usize, usize) = (HashMap::new(), 0, 0);
            for k in 0..=400 {
                let p = k as f32 / 400.0;
                let g = site(&[], &own, &openings, p, 1);
                assert_eq!(g.step, step_of_site(p));
                assert!(g.items.iter().all(|i| i.at.iter().chain(&i.half).all(|x| x.is_finite()) && i.half.iter().all(|h| *h > 0.0)), "at {p}");
                let now: HashMap<_, Item> = g.items.iter().map(|i| (place(i), *i)).collect();
                for (w, i) in &now {
                    if let Some(o) = before.get(w) {
                        assert!(o.colour == i.colour && o.seed == i.seed, "a piece changes its colour at {p}: shape {} at {:?} (floor {}, eave {}, middle {:?}), half {:?} and {:?}, colour {:?} and {:?}, seed {:x} and {:x}", i.shape, i.at, own.floor(), own.eave, own.at, o.half, i.half, o.colour, i.colour, o.seed, i.seed);
                    }
                }
                let new = now.keys().filter(|w| !before.contains_key(*w)).count();
                if k > 0 { at_once = at_once.max(new) }
                most = most.max(g.items.len());
                before = now;
            }
            // (to the last tile: nothing further out than the eaves)
            let end = site(&[], &own, &openings, 1.0, 1);
            for i in &end.items {
                let q = own.mine(DVec2::new(i.at[0] as f64, i.at[2] as f64)).abs() - own.half;
                assert!(q.max_element() < OUT + 0.1, "something is left {q}");
                assert!(i.at[1] < own.ridge + 2.0 + (own.ridge - own.eave) && i.at[1] >= own.foot - 0.5);
            }
            println!("RESULT {:.0} by {:.0} m: {most} pieces at most, {} at the end, {at_once} new ones at once at most (of 400 steps)", own.half.x * 2.0, own.half.y * 2.0, end.items.len());
            assert!(most < 2600 && at_once < most / 6);
        }
    }
    // everybody has a place of their own at a wedding and at a grave, and nobody stands on one
    #[test]
    fn places_to_stand() {
        crate::world::set_world(&crate::params::Params::default());
        for half in [Vec2::new(9.4, 7.6), Vec2::new(6.2, 5.4)] {
            let g = towns::Plot { at: DVec2::new(4000.0, 4100.0), along: Vec2::from_angle(0.7), half };
            let n = room_for(&g);
            assert!(n >= 12, "{n}");
            let mut least = usize::MAX;
            for today in 0..n {
                let dead: Vec<Grave> = (0..n).map(|k| Grave { who: k as u32, row: k, days: ((today + n - k) % n) as i32 * 9, loved: false }).collect();
                let (l, dig) = round_grave(&g, &dead[today], &dead, 19);
                least = least.min(l.len());
                assert!(l.iter().chain([&dig]).enumerate().all(|(i, a)| l[..i.min(l.len())].iter().all(|b| off(a.0, b.0).length() > 0.6)));
                for (p, _) in &l {
                    assert!(dead.iter().all(|d| off(grave_spot(&g, d.row), *p).length() > 0.6 || d.days > 200) && off(stone_spot(&g, today), *p).length() > 0.4);
                }
                // stones and graves lie within the wall
                let q = off(g.at, stone_spot(&g, today));
                assert!(q.dot(g.along).abs() < half.x - 0.3 && q.dot(g.along.perp()).abs() < half.y - 0.05);
            }
            println!("RESULT {n} graves, room for {least} or more round each");
            assert!(least >= 19);
            let l = before_arch(&g, 18).1;
            assert!(l.len() == 20 && l.iter().enumerate().all(|(i, a)| l[..i].iter().all(|b| off(a.0, b.0).length() > 0.7)));
        }
    }
}
