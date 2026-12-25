// What makes a room somebody's own, on top of the furniture of houses.rs: curtains, rugs, cloths, what hangs on the walls and lies about. It follows
// from how rich the household is (build::Facts), who is in it and what they do. All of it comes after the furniture and moves nothing that can hold
// things, so that what a saved game keeps in a cupboard is still in that cupboard. What is made of CLOTH here is only looked at: nobody bumps into it.
use super::*;
use super::{CLOTH, STONE};
use worldsim::people::trades::*;

// how well off, as far as one sees it in a room. finish.wgsl has the same steps for the walls
pub const POOR: u8 = 0;
pub const PLAIN: u8 = 1;
pub const COMFORTABLE: u8 = 2;
pub const RICH: u8 = 3;
pub fn tier(wealth: f32) -> u8 {
    match wealth {
        w if w < 0.30 => POOR,
        w if w < 0.45 => PLAIN,
        w if w < 0.62 => COMFORTABLE,
        _ => RICH,
    }
}
// the colours of cloth and small things: finish.wgsl has them in the same order
pub const SACKING: u8 = 0;
pub const LINEN: u8 = 1;
pub const WHITE: u8 = 2;
pub const BLUE: u8 = 3;
pub const MADDER: u8 = 4;
pub const OCHRE: u8 = 5;
pub const SAGE: u8 = 6;
pub const GREEN: u8 = 7;
pub const WINE: u8 = 8;
pub const NAVY: u8 = 9;
pub const CHECK: u8 = 10; // red and white squares
pub const RAGS: u8 = 11;  // the stripes of a rag rug
pub const IRON: u8 = 12;
pub const WOOD: u8 = 13;
pub const GILT: u8 = 14;
pub const SEPIA: u8 = 15; // a photograph
pub const BROWN: u8 = 16;
pub const GREY: u8 = 17;
pub const STRAW: u8 = 18;
pub const CARPET: u8 = 19; // a woven pattern
pub const TONES: u8 = 20;

const INNER_OFF: f32 = 0.045; // clear of the sills

// ---- by the hour. When each thing of Plan::timed is there
pub const UNMADE: u8 = 0; // a bed, from getting up until somebody makes it
pub const LAID: u8 = 1;   // a table at a meal: the hours the chimney smokes for one (lamps::cooking)
pub const LEFT: u8 = 2;   // and between meals, while somebody is up
// which of them are so at this hour, a bit each. At night, with all abed, none
pub fn now(k: u32, who: (u32, u8), h: f32) -> u8 {
    let (seed, trade) = who;
    let inn = trade as usize == INN;
    let rise = if inn { 7.0 } else { crate::lamps::rises(seed) };
    let made = rise + 2.5 + 2.0 * (worldsim::grid::hash(seed ^ 0x6d_ade) >> 8) as f32 / 16_777_216.0;
    // (an empty house lays no table: by the plan of the day where its people are followed)
    let meal = crate::lamps::cooking(k, seed, HOME, h);
    let up = crate::lamps::up(k, seed, trade, h);
    ((h >= rise && h < made) as u8) << UNMADE | (meal as u8) << LAID | ((up && !meal) as u8) << LEFT
}

impl Maker<'_> {
    fn cloth(&mut self, lo: Vec3, hi: Vec3, tone: u8, storey: usize) {
        let (a, b) = (lo.min(hi), lo.max(hi));
        if (b - a).min_element() > 0.004 {
            self.p.parts.push(Part { lo: a, hi: b, stuff: CLOTH, storey: storey as u8, room: 0, tone });
        }
    }
    // a box on the inner face of the outer wall `f`: from a0 to a1 along it, from `near` to `far` out from it
    fn on_wall(&mut self, f: u8, a: (f32, f32), y: (f32, f32), off: (f32, f32), tone: u8, st: usize) {
        let (x, z) = (self.i.half.x - THICK, self.i.half.y - THICK);
        let (lo, hi) = match f {
            0 => (Vec3::new(a.0, y.0, -z + off.0), Vec3::new(a.1, y.1, -z + off.1)),
            1 => (Vec3::new(a.0, y.0, z - off.1), Vec3::new(a.1, y.1, z - off.0)),
            2 => (Vec3::new(x - off.1, y.0, a.0), Vec3::new(x - off.0, y.1, a.1)),
            _ => (Vec3::new(-x + off.0, y.0, a.0), Vec3::new(-x + off.1, y.1, a.1)),
        };
        self.cloth(lo, hi, tone, st);
    }
    // the same on a wall of a room, told by the way it looks into it (way_of) and places along it
    fn on_side(&mut self, r: &Room, turn: u8, a: (f32, f32), y: (f32, f32), off: (f32, f32), tone: u8) {
        let st = r.storey as usize;
        let base = r.storey as f32 * self.i.high;
        let (y0, y1) = (base + y.0, base + y.1);
        let (lo, hi) = match turn & 3 {
            2 => (Vec3::new(a.0, y0, r.lo.y + off.0), Vec3::new(a.1, y1, r.lo.y + off.1)),
            0 => (Vec3::new(a.0, y0, r.hi.y - off.1), Vec3::new(a.1, y1, r.hi.y - off.0)),
            3 => (Vec3::new(r.hi.x - off.1, y0, a.0), Vec3::new(r.hi.x - off.0, y1, a.1)),
            _ => (Vec3::new(r.lo.x + off.0, y0, a.0), Vec3::new(r.lo.x + off.1, y1, a.1)),
        };
        self.cloth(lo, hi, tone, st);
    }
    // a free length `wide` on a wall of the room, between y0 and y1: no window, door or furniture there. The wall (as way_of) and its middle
    fn bare_wall(&mut self, room: usize, wide: f32, y: (f32, f32)) -> Option<(u8, f32)> {
        let r = self.p.rooms[room];
        let base = r.storey as f32 * self.i.high;
        for _ in 0..40 {
            let turn = (self.d.next() * 4.0) as u8 & 3;
            let along_x = turn & 1 == 0;
            let (a, b) = if along_x { (r.lo.x, r.hi.x) } else { (r.lo.y, r.hi.y) };
            if b - a < wide + 0.2 {
                continue;
            }
            let c = self.d.of(a + wide * 0.5 + 0.1, b - wide * 0.5 - 0.1);
            let wall = match turn { 2 => r.lo.y, 0 => r.hi.y, 3 => r.hi.x, _ => r.lo.x };
            // the strip of floor before it
            let into = if turn == 2 || turn == 1 { (wall, wall + 0.3) } else { (wall - 0.3, wall) };
            let (lo, hi) = if along_x { (Vec2::new(c - wide * 0.5, into.0), Vec2::new(c + wide * 0.5, into.1)) } else { (Vec2::new(into.0, c - wide * 0.5), Vec2::new(into.1, c + wide * 0.5)) };
            let meets = |a: Vec2, b: Vec2| lo.x < b.x && hi.x > a.x && lo.y < b.y && hi.y > a.y;
            if self.dirty[..self.ways].iter().any(|d| d.0 == r.storey && meets(d.1, d.2)) {
                continue;
            }
            let tall = |p: &Put| {
                let m = &crate::things::all()[p.what as usize];
                let h = half_of(m.size, p.turn);
                let at = Vec2::new(p.at.x, p.at.z);
                p.storey == r.storey && p.at.y - base + m.size.y > y.0 - 0.02 && p.at.y - base < y.1 && meets(at - h, at + h)
            };
            // (no window in it, and nothing hung there yet)
            let used = self.p.parts.iter().any(|q| matches!(q.stuff, TRIM | CLOTH | STAIR) && q.storey == r.storey && q.hi.y - base > y.0 && q.lo.y - base < y.1 && meets(Vec2::new(q.lo.x, q.lo.z), Vec2::new(q.hi.x, q.hi.z)));
            if !used && !self.p.puts.iter().any(tall) {
                return Some((turn, c));
            }
        }
        None
    }
    // a free place on the floor, against a wall if `by_wall`
    fn floor_spot(&mut self, room: usize, half: Vec2, by_wall: bool) -> Option<Vec2> {
        let r = self.p.rooms[room];
        let (a, b) = (r.lo + half + 0.04, r.hi - half - 0.04);
        if a.x >= b.x || a.y >= b.y {
            return None;
        }
        for _ in 0..50 {
            let mut at = Vec2::new(self.d.of(a.x, b.x), self.d.of(a.y, b.y));
            if by_wall {
                match (self.d.next() * 4.0) as u8 & 3 { 0 => at.x = a.x, 1 => at.x = b.x, 2 => at.y = a.y, _ => at.y = b.y }
            }
            if self.free(r.storey, at - half, at + half) {
                self.dirty.push((r.storey, at - half, at + half));
                return Some(at);
            }
        }
        None
    }
    // a box standing on the floor of a room at `at`
    fn lies(&mut self, room: usize, at: Vec2, half: Vec2, y: (f32, f32), tone: u8) {
        let r = self.p.rooms[room];
        let base = r.storey as f32 * self.i.high;
        self.cloth(Vec3::new(at.x - half.x, base + y.0, at.y - half.y), Vec3::new(at.x + half.x, base + y.1, at.y + half.y), tone, r.storey as usize);
    }

    // ---------------------------------------------------------------- the things that tell
    // a poor household has no soft chairs, carpet, pictures or clock
    fn take_away(&mut self, names: &[&str]) {
        let all = crate::things::all();
        let gone: Vec<usize> = (0..self.p.puts.len()).filter(|k| names.contains(&all[self.p.puts[*k].what as usize].id.as_str())).collect();
        for k in gone.into_iter().rev() {
            let p = self.p.puts.remove(k);
            self.p.solid.retain(|s| !((s.0.x + s.1.x) * 0.5 - p.at.x).abs().lt(&0.001) || !((s.0.z + s.1.z) * 0.5 - p.at.z).abs().lt(&0.001) || (s.0.y - p.at.y).abs() > 0.001);
        }
    }
    fn curtains(&mut self, t: u8, tone: u8, kitchen_tone: u8) {
        let i = *self.i;
        let open = self.panes.clone().unwrap_or_else(|| build::openings(&i));
        for o in open.iter().filter(|o| o.kind == build::WINDOW) {
            let st = o.storey as usize;
            let (hw, lo, hi) = (o.half.x, o.y - o.half.y, o.y + o.half.y);
            let in_room = |r: &Room| {
                let inside = Vec2::new(i.half.x, i.half.y) - THICK - 0.3;
                let p = match o.face { 0 => Vec2::new(o.at, -inside.y), 1 => Vec2::new(o.at, inside.y), 2 => Vec2::new(inside.x, o.at), _ => Vec2::new(-inside.x, o.at) };
                r.storey == o.storey && p.cmpge(r.lo).all() && p.cmple(r.hi).all()
            };
            let what = self.p.rooms.iter().find(|r| in_room(r)).map(|r| r.what);
            let tone = if what == Some(Use::Kitchen) { kitchen_tone } else { tone };
            let off = (INNER_OFF, INNER_OFF + 0.03);
            match t {
                // a sack nailed over the lower half, and not at every window
                POOR => {
                    if self.d.next() < 0.6 {
                        let slant = self.d.of(-0.08, 0.08);
                        self.on_wall(o.face, (o.at - hw - 0.04, o.at + slant), (lo - 0.04, o.y + 0.10), off, SACKING, st);
                        self.on_wall(o.face, (o.at + slant, o.at + hw + 0.04), (lo - 0.04, o.y - 0.02), off, SACKING, st);
                    }
                }
                // two short ones on a rod
                PLAIN => {
                    self.on_wall(o.face, (o.at - hw - 0.12, o.at + hw + 0.12), (hi + 0.03, hi + 0.06), off, WOOD, st);
                    for s in [-1.0f32, 1.0] {
                        let (a, b) = (o.at + s * (hw - 0.14), o.at + s * (hw + 0.10));
                        self.on_wall(o.face, (a.min(b), a.max(b)), (lo - 0.06, hi + 0.03), off, tone, st);
                    }
                }
                _ => {
                    let down = if t == RICH { (lo - 0.55).max(st as f32 * i.high + 0.12) } else { lo - 0.22 };
                    let wide = if t == RICH { 0.24 } else { 0.18 };
                    // a pelmet over them
                    self.on_wall(o.face, (o.at - hw - wide, o.at + hw + wide), (hi + 0.02, hi + if t == RICH { 0.20 } else { 0.11 }), (INNER_OFF, INNER_OFF + 0.08), tone, st);
                    for s in [-1.0f32, 1.0] {
                        // in folds: deeper and flatter by turns
                        for k in 0..3 {
                            let a = o.at + s * (hw + wide - 0.02 - (k as f32 + 1.0) * wide * 0.55);
                            let b = a + s * wide * 0.55;
                            let deep = if k % 2 == 0 { 0.07 } else { 0.04 };
                            self.on_wall(o.face, (a.min(b), a.max(b)), (down, hi + 0.02), (INNER_OFF, INNER_OFF + deep), tone, st);
                        }
                    }
                }
            }
        }
    }
    // a rug: a border round a field, or stripes. In the middle of the room, or where the stairs leave room for it
    fn rug_of(&mut self, room: usize, share: f32, border: u8, field: u8) {
        let r = self.p.rooms[room];
        let size = r.hi - r.lo;
        let full = (size * share * 0.5).min(Vec2::new(2.2, 1.6));
        let mid = (r.lo + r.hi) * 0.5;
        for shrink in [1.0f32, 0.75, 0.55] {
            let half = full * shrink;
            if half.min_element() < 0.35 {
                return;
            }
            let free = (size * 0.5 - half - 0.15).max(Vec2::ZERO);
            for way in [Vec2::ZERO, -Vec2::X, Vec2::X, -Vec2::Y, Vec2::Y] {
                let at = mid + way * free;
                // (not over a stair or the hole of one)
                if self.p.parts.iter().any(|p| p.stuff == STAIR && (p.storey == r.storey || p.storey + 1 == r.storey) && at.x - half.x < p.hi.x && at.x + half.x > p.lo.x && at.y - half.y < p.hi.z && at.y + half.y > p.lo.z) {
                    continue;
                }
                // (in the place of the one rug of the furniture, if there is one)
                let all = crate::things::all();
                self.p.puts.retain(|p| p.room as usize != room || all[p.what as usize].id != "rug");
                self.lies(room, at, half, (0.0, 0.008), border);
                if border != field {
                    self.lies(room, at, half - 0.16, (0.0, 0.0135), field);
                }
                return;
            }
        }
    }
    // over every table
    fn tablecloths(&mut self, tone: u8) {
        let all = crate::things::all();
        let tables: Vec<Put> = self.p.puts.iter().filter(|p| all[p.what as usize].id == "table").copied().collect();
        for p in tables {
            let size = all[p.what as usize].size;
            let h = half_of(size, p.turn);
            let top = p.at.y + size.y;
            let at = Vec2::new(p.at.x, p.at.z);
            let mut slab = |lo: Vec2, hi: Vec2, y0: f32, y1: f32| self.cloth(Vec3::new(lo.x, y0, lo.y), Vec3::new(hi.x, y1, hi.y), tone, p.storey as usize);
            slab(at - h - 0.02, at + h + 0.02, top - 0.004, top + 0.006);
            for s in [-1.0f32, 1.0] {
                let e = at.y + s * (h.y + 0.02);
                slab(Vec2::new(at.x - h.x - 0.02, e - 0.006), Vec2::new(at.x + h.x + 0.02, e + 0.006), top - 0.17, top);
                let e = at.x + s * (h.x + 0.02);
                slab(Vec2::new(e - 0.006, at.y - h.y - 0.02), Vec2::new(e + 0.006, at.y + h.y + 0.02), top - 0.17, top);
            }
        }
    }
    // an open fire under a chimney of stone, a beam over it with what one wants at hand
    pub fn hearth(&mut self, room: usize) -> bool {
        let r = self.p.rooms[room];
        let top = self.i.high - 0.22;
        let Some((turn, c)) = self.bare_wall(room, 1.75, (0.0, top)) else { return false };
        let (st, base) = (r.storey as usize, r.storey as f32 * self.i.high);
        let at = |a: (f32, f32), y: (f32, f32), off: (f32, f32)| {
            let (a, y) = ((c + a.0, c + a.1), (base + y.0, base + y.1));
            match turn & 3 {
                2 => (Vec3::new(a.0, y.0, r.lo.y + off.0), Vec3::new(a.1, y.1, r.lo.y + off.1)),
                0 => (Vec3::new(a.0, y.0, r.hi.y - off.1), Vec3::new(a.1, y.1, r.hi.y - off.0)),
                3 => (Vec3::new(r.hi.x - off.1, y.0, a.0), Vec3::new(r.hi.x - off.0, y.1, a.1)),
                _ => (Vec3::new(r.lo.x + off.0, y.0, a.0), Vec3::new(r.lo.x + off.1, y.1, a.1)),
            }
        };
        for (a, y, off) in [((-0.80, -0.54), (0.0, 1.14), (0.0, 0.50)), ((0.54, 0.80), (0.0, 1.14), (0.0, 0.50)), ((-0.64, 0.64), (1.30, top), (0.0, 0.42)), ((-0.84, 0.84), (0.0, 0.035), (0.0, 0.78))] {
            let (lo, hi) = at(a, y, off);
            self.part(lo, hi, STONE, st, Use::Living);
        }
        let (lo, hi) = at((-0.88, 0.88), (1.14, 1.30), (0.0, 0.57));
        self.part(lo, hi, STAIR, st, Use::Living);
        // soot, two irons, what burns, a pot on its hook, two jugs on the beam
        for (a, y, off, tone) in [((-0.54, 0.54), (0.035, 1.14), (0.0, 0.03), IRON), ((-0.26, -0.23), (0.035, 0.24), (0.10, 0.42), IRON), ((0.23, 0.26), (0.035, 0.24), (0.10, 0.42), IRON), ((-0.36, 0.34), (0.14, 0.23), (0.14, 0.23), BROWN), ((-0.30, 0.38), (0.14, 0.22), (0.27, 0.35), WOOD),
            ((-0.24, 0.27), (0.23, 0.30), (0.20, 0.27), IRON), ((-0.006, 0.006), (0.66, 1.14), (0.22, 0.232), IRON), ((-0.13, 0.13), (0.44, 0.66), (0.10, 0.36), IRON), ((-0.62, -0.50), (1.30, 1.48), (0.43, 0.54), OCHRE), ((-0.40, -0.31), (1.30, 1.42), (0.44, 0.53), WHITE)] {
            let (lo, hi) = at(a, y, off);
            self.cloth(lo, hi, tone, st);
        }
        let (lo, hi) = at((-0.88, 0.88), (0.0, 1.0), (0.0, 1.05));
        self.dirty.push((r.storey, Vec2::new(lo.x, lo.z), Vec2::new(hi.x, hi.z)));
        true
    }
    // what a shop of the city sells: shelves with goods along the walls, a counter with the till and jars on it, sacks and boxes before it
    fn wares(&mut self, room: usize) {
        let (r, now) = (self.p.rooms[room], self.now);
        // (each shop has its few colours: tins, bolts of cloth, books, bottles)
        let goods = [[OCHRE, MADDER, LINEN], [GREEN, BROWN, SEPIA], [WINE, NAVY, LINEN], [WHITE, BLUE, STRAW], [SAGE, BROWN, OCHRE]][(self.d.next() * 5.0) as usize % 5];
        let wood = if now < 1950 { if self.d.next() < 0.5 { WOOD } else { BROWN } } else { self.d.one(&[WHITE, WOOD, GREY]) };
        let has = |s: &Self, id: &str| s.p.puts.iter().find(|p| p.room as usize == room && crate::things::all()[p.what as usize].id == id).copied();
        let size = r.hi - r.lo;
        let long = size.x > size.y;
        let len = (size.max_element() * 0.42).clamp(1.2, 3.2) * 0.5;
        let top = match has(self, "counter") {
            Some(p) => Some((Vec2::new(p.at.x, p.at.z), half_of(crate::things::all()[p.what as usize].size, p.turn), crate::things::all()[p.what as usize].size.y)),
            None => {
                let half = if long { Vec2::new(len, 0.29) } else { Vec2::new(0.29, len) };
                // (with room to stand behind it)
                (0..60).find_map(|_| {
                    let (a, b) = (r.lo + half + 0.95, r.hi - half - 0.95);
                    let at = Vec2::new(self.d.of(a.x.min(b.x), a.x.max(b.x)), self.d.of(a.y.min(b.y), a.y.max(b.y)));
                    (a.cmple(b).all() && self.free(r.storey, at - half - 0.55, at + half + 0.55)).then_some(at)
                }).map(|at| {
                    self.dirty.push((r.storey, at - half - 0.55, at + half + 0.55));
                    self.lies(room, at, half - 0.03, (0.0, 0.90), wood);
                    self.lies(room, at, half, (0.90, 0.95), if wood == WOOD { BROWN } else { WOOD });
                    // (one bumps into it)
                    let base = r.storey as f32 * self.i.high;
                    self.p.solid.push((Vec3::new(at.x - half.x, base, at.y - half.y), Vec3::new(at.x + half.x, base + 0.95, at.y + half.y)));
                    (at, half, 0.95)
                })
            }
        };
        if let Some((at, half, y)) = top {
            let along = if half.x > half.y { Vec2::X } else { Vec2::Y };
            let l = half.max_element();
            // the till: a drawer with keys over it, of brass while they were made so, and scales while things were weighed at the counter
            let t = at + along * l * 0.55;
            let case = if now < 1880 { WOOD } else if now < 1950 { GILT } else { GREY };
            self.lies(room, t, Vec2::splat(0.17), (y, y + 0.13), case);
            if now >= 1880 {
                self.lies(room, t + Vec2::new(along.y, along.x) * 0.05, Vec2::splat(0.10), (y + 0.13, y + 0.34), case);
            }
            if now < 1975 {
                let s = at - along * l * 0.1;
                self.lies(room, s, Vec2::splat(0.05), (y, y + 0.24), GILT);
                for k in [-0.15, 0.15] {
                    self.lies(room, s + along * k, Vec2::splat(0.07), (y + 0.10, y + 0.115), GILT);
                }
                self.lies(room, s, along * 0.15 + Vec2::splat(0.01), (y + 0.24, y + 0.26), GILT);
            }
            for k in 0..3 {
                let h = self.d.of(0.14, 0.24);
                self.lies(room, at - along * (l * 0.9 - k as f32 * 0.16), Vec2::splat(0.055), (y, y + h), goods[k]);
            }
        }
        // shelves: boards between two sides, and on each what there is of one kind side by side
        let high = (self.i.high - 0.45).min(2.15);
        for _ in 0..((size.x + size.y) * 0.45) as usize {
            let wide = 1.5;
            let Some((turn, c)) = self.bare_wall(room, wide, (0.05, high)) else { break };
            let (a, b) = (c - wide * 0.5 + 0.02, c + wide * 0.5 - 0.02);
            for x in [a, b - 0.03] {
                self.on_side(&r, turn, (x, x + 0.03), (0.0, high), (0.0, 0.30), wood);
            }
            let n = 5;
            for k in 0..=n {
                let y = 0.08 + (high - 0.11) * k as f32 / n as f32;
                self.on_side(&r, turn, (a + 0.03, b - 0.03), (y, y + 0.025), (0.0, 0.29), wood);
                if k == n {
                    break;
                }
                let mut x = a + 0.07;
                while x < b - 0.2 {
                    let (tone, w, h, of) = (self.d.one(&goods), self.d.of(0.07, 0.17), self.d.of(0.12, 0.28), 1 + (self.d.next() * 3.0) as usize);
                    for _ in 0..of {
                        if x + w > b - 0.06 {
                            break;
                        }
                        self.on_side(&r, turn, (x, x + w), (y + 0.025, y + 0.025 + h), (0.05, 0.24), tone);
                        x += w + 0.012;
                    }
                    x += self.d.of(0.0, 0.10);
                }
            }
        }
        for _ in 0..2 {
            if let Some(at) = self.floor_spot(room, Vec2::splat(0.22), true) {
                self.lies(room, at, Vec2::splat(0.21), (0.0, 0.42), if now < 1950 { SACKING } else { goods[0] });
                self.lies(room, at, Vec2::splat(0.18), (0.42, 0.47), goods[1]);
            }
        }
    }
    // small framed photographs in a row, or one large picture in a gilt frame
    fn frames(&mut self, room: usize, many: usize, large: bool) {
        let (w, h) = if large { (0.62, 0.46) } else { (0.18, 0.23) };
        let span = many as f32 * (w + 0.09);
        let Some((turn, c)) = self.bare_wall(room, span, (1.35, 1.95)) else { return };
        let r = self.p.rooms[room];
        for k in 0..many {
            let a = c - span * 0.5 + k as f32 * (w + 0.09) + 0.045;
            let y = 1.45 + if k % 2 == 1 { 0.08 } else { 0.0 };
            self.on_side(&r, turn, (a, a + w), (y, y + h), (0.0, 0.02), if large { GILT } else { WOOD });
            self.on_side(&r, turn, (a + 0.03, a + w - 0.03), (y + 0.03, y + h - 0.03), (0.0, 0.026), if large { GREEN } else { SEPIA });
        }
    }
    // coats on their hooks, one for everybody in the house, and small ones for the children
    fn coats(&mut self, room: usize, grown: usize, small: usize) {
        let n = (grown + small).min(6);
        if n == 0 {
            return;
        }
        let span = n as f32 * 0.30;
        let Some((turn, c)) = self.bare_wall(room, span, (0.7, 1.68)) else { return };
        let r = self.p.rooms[room];
        self.on_side(&r, turn, (c - span * 0.5, c + span * 0.5), (1.56, 1.66), (0.0, 0.025), WOOD);
        for k in 0..n {
            let a = c - span * 0.5 + k as f32 * 0.30;
            let child = k >= grown.min(6);
            let (long, wide) = if child { (0.45, 0.19) } else { (self.d.of(0.72, 0.90), 0.25) };
            let tone = self.d.one(&[BROWN, GREY, NAVY, BROWN, GREEN, MADDER]);
            self.on_side(&r, turn, (a + 0.15 - wide * 0.5, a + 0.15 + wide * 0.5), (1.55 - long, 1.55), (0.02, 0.09), tone);
            self.on_side(&r, turn, (a + 0.12, a + 0.18), (1.55, 1.62), (0.02, 0.07), tone);
        }
    }
    // washing on a line under the ceiling
    fn washing(&mut self, room: usize, small: bool) {
        let r = self.p.rooms[room];
        let size = r.hi - r.lo;
        let x = size.x >= size.y;
        let (a, b) = if x { (r.lo.x, r.hi.x) } else { (r.lo.y, r.hi.y) };
        // (a line, not a curtain across the house)
        let b = b.min(a + 2.6);
        let c = if x { r.lo.y + 0.55 } else { r.lo.x + 0.55 };
        let top = (self.i.high - 0.45).min(2.15);
        let base = r.storey as f32 * self.i.high;
        let bx = |m: &mut Self, a0: f32, a1: f32, y0: f32, y1: f32, deep: f32, tone: u8| {
            let (lo, hi) = if x { (Vec3::new(a0, base + y0, c - deep), Vec3::new(a1, base + y1, c + deep)) } else { (Vec3::new(c - deep, base + y0, a0), Vec3::new(c + deep, base + y1, a1)) };
            m.cloth(lo, hi, tone, r.storey as usize);
        };
        bx(self, a, b, top, top + 0.012, 0.006, IRON);
        let mut at = a + 0.25;
        while at < b - 0.4 {
            let w = if small { self.d.of(0.18, 0.32) } else { self.d.of(0.3, 0.55) };
            let tone = self.d.one(&[WHITE, WHITE, LINEN, BLUE, MADDER, GREY]);
            let long = self.d.of(0.22, 0.42);
            bx(self, at, (at + w).min(b - 0.15), top - long, top + 0.01, 0.012, tone);
            at += w + self.d.of(0.06, 0.2);
        }
    }
    // bits of a child's play on the floor
    fn toys(&mut self, room: usize, many: usize) {
        for _ in 0..many {
            let h = Vec2::splat(self.d.of(0.045, 0.085));
            if let Some(at) = self.floor_spot(room, h, false) {
                let tone = self.d.one(&[MADDER, BLUE, OCHRE, GREEN, WOOD]);
                self.lies(room, at, h, (0.0, h.x * 1.7), tone);
            }
        }
    }
    // what the work brings home
    fn trade_things(&mut self, work: usize, room: usize) {
        let r = self.p.rooms[room];
        match work {
            // herbs and onions hung up to dry
            FARM | HERDS => {
                let y = (self.i.high - 0.12).min(2.6);
                for k in 0..5 {
                    let a = r.lo.x + 0.3 + k as f32 * 0.24;
                    if a + 0.12 > r.hi.x {
                        break;
                    }
                    let long = self.d.of(0.25, 0.45);
                    let tone = self.d.one(&[STRAW, SAGE, STRAW, OCHRE]);
                    self.lies(room, Vec2::new(a, r.hi.y - 0.35), Vec2::splat(0.06), (y - long, y), tone);
                }
                for _ in 0..2 {
                    if let Some(at) = self.floor_spot(room, Vec2::splat(0.2), true) {
                        self.lies(room, at, Vec2::splat(0.19), (0.0, 0.48), SACKING);
                        self.lies(room, at, Vec2::splat(0.09), (0.48, 0.58), SACKING);
                    }
                }
            }
            // a net over the wall
            BOATS => {
                if let Some((turn, c)) = self.bare_wall(room, 1.4, (0.9, 1.9)) {
                    for k in 0..=7 {
                        let a = c - 0.7 + k as f32 * 0.2;
                        self.on_side(&r, turn, (a - 0.006, a + 0.006), (0.95, 1.85), (0.0, 0.012), STRAW);
                    }
                    for k in 0..=4 {
                        let y = 0.95 + k as f32 * 0.22;
                        self.on_side(&r, turn, (c - 0.7, c + 0.7), (y, y + 0.012), (0.0, 0.014), STRAW);
                    }
                }
            }
            // wood stacked by the wall
            WOODS | CARTER => {
                if let Some(at) = self.floor_spot(room, Vec2::new(0.4, 0.2), true) {
                    for (row, n) in [(0, 5), (1, 4), (2, 3)] {
                        for k in 0..n {
                            let x = (k as f32 - (n as f32 - 1.0) * 0.5) * 0.15;
                            self.lies(room, at + Vec2::new(x, 0.0), Vec2::new(0.065, 0.19), (row as f32 * 0.13, row as f32 * 0.13 + 0.12), if (k + row) % 2 == 0 { BROWN } else { WOOD });
                        }
                    }
                }
            }
            // tools on a board
            SMITH | JOINER | BUILDER | ENGINES | GARAGE | PLANT | QUARRY => {
                if let Some((turn, c)) = self.bare_wall(room, 1.1, (1.1, 1.85)) {
                    self.on_side(&r, turn, (c - 0.55, c + 0.55), (1.15, 1.80), (0.0, 0.02), WOOD);
                    for k in 0..5 {
                        let a = c - 0.45 + k as f32 * 0.21;
                        let long = self.d.of(0.26, 0.48);
                        self.on_side(&r, turn, (a, a + 0.035), (1.72 - long, 1.72), (0.02, 0.045), BROWN);
                        self.on_side(&r, turn, (a - 0.035, a + 0.07), (1.68, 1.75), (0.02, 0.055), IRON);
                    }
                }
            }
            // the tin bath by the fire and the lamp of the pit
            MINE | COLLIERY => {
                self.against("bath_tub", room, 0.2);
                self.against("bucket", room, 0.0);
            }
            // bolts of cloth
            WEAVER => {
                if let Some(at) = self.floor_spot(room, Vec2::new(0.45, 0.22), true) {
                    for k in 0..6 {
                        let tone = self.d.one(&[WHITE, BLUE, MADDER, OCHRE, SAGE, NAVY]);
                        self.lies(room, at + Vec2::new((k % 3) as f32 * 0.28 - 0.28, 0.0), Vec2::new(0.11, 0.2), ((k / 3) as f32 * 0.14, (k / 3) as f32 * 0.14 + 0.13), tone);
                    }
                }
            }
            // books, heaped
            TEACHER | DOCTOR | CHEMIST | HALL | OFFICE | HOSPITAL => {
                self.against("bookcase", room, 0.4);
                for _ in 0..3 {
                    if let Some(at) = self.floor_spot(room, Vec2::new(0.13, 0.1), true) {
                        for k in 0..(2 + (self.d.next() * 4.0) as usize) {
                            let tone = self.d.one(&[WINE, NAVY, GREEN, BROWN, LINEN]);
                            let j = Vec2::new(self.d.of(-0.02, 0.02), self.d.of(-0.02, 0.02));
                            self.lies(room, at + j, Vec2::new(0.11, 0.08), (k as f32 * 0.045, k as f32 * 0.045 + 0.042), tone);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    // ---------------------------------------------------------------- what the hour brings
    fn at_hour(&mut self, when: u8, a: Vec3, b: Vec3, tone: u8, storey: u8) {
        self.p.timed.push((when, Part { lo: a.min(b), hi: a.max(b), stuff: CLOTH, storey, room: 0, tone }));
    }
    // the bedclothes thrown back: `p` is the bed, its head to the wall
    fn unmade(&mut self, p: Put, t: u8) {
        let m = &crate::things::all()[p.what as usize];
        let (wide, long) = (m.size.x, m.size.z);
        // (as high as one lies on it: folk::spots)
        let high = p.at.y + m.slots.first().map_or(0.45, |s| s.y);
        let feet = way_of(p.turn);
        let side = feet.perp();
        let at = Vec2::new(p.at.x, p.at.z);
        // across the bed, along it towards the feet, up
        let bx = |s: &mut Self, a: (f32, f32), b: (f32, f32), y: (f32, f32), tone: u8| {
            let (p0, p1) = (at + side * a.0 + feet * b.0, at + side * a.1 + feet * b.1);
            s.at_hour(UNMADE, Vec3::new(p0.x, high + y.0, p0.y), Vec3::new(p1.x, high + y.1, p1.y), tone, p.storey);
        };
        let sheet = if t == POOR { LINEN } else { WHITE };
        let cover = match t {
            POOR => self.d.one(&[SACKING, GREY, BROWN]),
            PLAIN => self.d.one(&[GREY, BLUE, OCHRE, BROWN]),
            COMFORTABLE => self.d.one(&[MADDER, BLUE, SAGE, OCHRE]),
            _ => self.d.one(&[WINE, NAVY, GREEN, WHITE]),
        };
        let half = wide * 0.5;
        bx(self, (-half + 0.05, half - 0.05), (-long * 0.18, long * 0.34), (-0.10, 0.012), sheet);
        // the pillows, pushed about and dented in the middle
        for k in 0..if wide > 1.2 { 2 } else { 1 } {
            let mid = if wide > 1.2 { (k as f32 - 0.5) * half } else { 0.0 } + self.d.of(-0.07, 0.07);
            let b = -long * 0.5 + self.d.of(0.16, 0.30);
            bx(self, (mid - 0.24, mid - 0.05), (b, b + 0.28), (-0.10, 0.11), sheet);
            bx(self, (mid - 0.06, mid + 0.06), (b + 0.02, b + 0.26), (-0.10, 0.065), sheet);
            bx(self, (mid + 0.05, mid + 0.24), (b - 0.03, b + 0.25), (-0.10, 0.095), sheet);
        }
        // the cover in a heap towards the feet, more to one side
        let s = if self.d.next() < 0.5 { -1.0 } else { 1.0 };
        for k in 0..4 {
            let a = s * (half - 0.14 - k as f32 * wide * 0.17) + self.d.of(-0.05, 0.05);
            let b = long * 0.5 - 0.34 - self.d.of(0.0, 0.30);
            let up = self.d.of(0.07, 0.17) - k as f32 * 0.018;
            bx(self, (a - 0.13, a + 0.13), (b - 0.22, b + 0.24), (-0.09, up), cover);
        }
        // and a corner of it over the edge
        let b = long * self.d.of(0.02, 0.22);
        bx(self, (s * (half - 0.02), s * (half + 0.03)), (b - 0.28, b + 0.20), (-0.32, 0.05), cover);
    }
    // on a table: at a meal a place for everybody with food in the middle, else one or two things left out
    fn set_table(&mut self, p: Put, t: u8, places: usize, meal: bool) {
        let all = crate::things::all();
        let size = all[p.what as usize].size;
        let h = half_of(size, p.turn);
        let top = p.at.y + size.y + 0.007; // on the cloth, where there is one
        let at = Vec2::new(p.at.x, p.at.z);
        let x = h.x >= h.y;
        let (along, over) = if x { (Vec2::X, Vec2::Y) } else { (Vec2::Y, Vec2::X) };
        let (long, deep) = (h.x.max(h.y), h.x.min(h.y));
        // (a lamp or a candle may stand in the middle already)
        let taken = self.p.puts.iter().any(|q| q.what != p.what && q.storey == p.storey && (q.at.y - p.at.y - size.y).abs() < 0.08 && (Vec2::new(q.at.x, q.at.z) - at).length() < 0.3);
        let bx = |s: &mut Self, when: u8, c: Vec2, half: Vec2, y: (f32, f32), tone: u8| {
            s.at_hour(when, Vec3::new(c.x - half.x, top + y.0, c.y - half.y), Vec3::new(c.x + half.x, top + y.1, c.y + half.y), tone, p.storey);
        };
        let plate = if t == POOR { WOOD } else { WHITE };
        let cup = match t { POOR => BROWN, PLAIN => GREY, COMFORTABLE => BLUE, _ => WHITE };
        if meal {
            let a_side = ((long * 2.0 / 0.42) as usize).max(1);
            for k in 0..places.min(a_side * 2) {
                let (row, col) = (k % 2, k / 2);
                let in_row = places.min(a_side * 2).saturating_sub(row).div_ceil(2);
                let a = (col as f32 - (in_row as f32 - 1.0) * 0.5) * (long * 2.0 / a_side as f32);
                let c = at + along * a + over * if row == 0 { -(deep - 0.15) } else { deep - 0.15 };
                // (round enough from two boxes across each other)
                bx(self, LAID, c, Vec2::new(0.11, 0.075), (0.0, 0.014), plate);
                bx(self, LAID, c, Vec2::new(0.075, 0.11), (0.0, 0.0155), plate);
                let food = self.d.one(&[OCHRE, BROWN, SAGE]);
                bx(self, LAID, c, Vec2::splat(0.05), (0.014, 0.034), food);
                bx(self, LAID, c + along * 0.15, Vec2::splat(0.033), (0.0, 0.09), cup);
            }
            if !taken {
                if t >= COMFORTABLE {
                    // a tureen with its lid
                    bx(self, LAID, at, Vec2::splat(0.11), (0.0, 0.11), WHITE);
                    bx(self, LAID, at, Vec2::splat(0.075), (0.11, 0.145), WHITE);
                    bx(self, LAID, at, Vec2::splat(0.022), (0.145, 0.18), cup);
                } else {
                    // the pot from the stove, on a board
                    bx(self, LAID, at, Vec2::splat(0.14), (0.0, 0.018), WOOD);
                    bx(self, LAID, at, Vec2::splat(0.105), (0.018, 0.17), IRON);
                }
                bx(self, LAID, at + along * 0.27, Vec2::new(0.10, 0.065), (0.0, 0.075), BROWN);
            }
        } else {
            let c = at + along * self.d.of(-0.5, 0.5) * long + over * self.d.of(-0.4, 0.4) * deep;
            bx(self, LEFT, c, Vec2::splat(0.033), (0.0, 0.09), cup);
            let c = at - along * self.d.of(0.25, 0.6) * long + over * self.d.of(-0.3, 0.3) * deep;
            match (self.d.next() * 3.0) as u8 {
                // a jug
                0 => {
                    bx(self, LEFT, c, Vec2::splat(0.06), (0.0, 0.15), plate);
                    bx(self, LEFT, c, Vec2::splat(0.038), (0.15, 0.21), plate);
                    bx(self, LEFT, c + along * 0.08, Vec2::splat(0.014), (0.05, 0.16), plate);
                }
                // mending, or the washed linen folded
                1 => {
                    let tone = self.d.one(&[LINEN, BLUE, MADDER, GREY]);
                    bx(self, LEFT, c, Vec2::new(0.15, 0.11), (0.0, 0.035), tone);
                    bx(self, LEFT, c + over * 0.04, Vec2::new(0.11, 0.08), (0.035, 0.065), LINEN);
                }
                // a paper and a letter
                _ => {
                    bx(self, LEFT, c, Vec2::new(0.16, 0.12), (0.0, 0.006), LINEN);
                    bx(self, LEFT, c + along * 0.05 + over * 0.07, Vec2::new(0.07, 0.05), (0.006, 0.011), WHITE);
                }
            }
        }
    }
    // after everything else: it has its own dice and moves nothing
    pub(super) fn by_the_hour(&mut self) {
        let i = *self.i;
        self.p.who = (i.seed, i.trade);
        let home = i.trade == HOME;
        if !home && i.trade as usize != INN {
            return;
        }
        self.d = Dice(i.seed ^ 0x70_0b5);
        let t = tier(i.facts.wealth).max(if home { POOR } else { PLAIN });
        let all = crate::things::all();
        let puts = self.p.puts.clone();
        let is = |p: &Put, id: &str| all[p.what as usize].id == id;
        for p in puts.iter().filter(|p| is(p, "bed_single") || is(p, "bed_double")) {
            // (one or another was made at once)
            if self.d.next() < 0.85 {
                self.unmade(*p, t);
            }
        }
        // the family eats at one table: the kitchen's, else the living room's. An inn serves at all of them
        let tables: Vec<Put> = puts.iter().filter(|p| is(p, "table")).copied().collect();
        let what = |p: &Put| self.p.rooms[p.room as usize].what;
        let eats = tables.iter().position(|p| what(p) == Use::Kitchen).or_else(|| tables.iter().position(|p| what(p) == Use::Living)).unwrap_or(0);
        let who = i.facts.home;
        for (k, p) in tables.iter().enumerate() {
            if !home {
                let guests = 1 + (self.d.next() * 4.0) as usize;
                self.set_table(*p, t, guests, true);
                self.set_table(*p, t, guests, false);
                continue;
            }
            if k == eats {
                self.set_table(*p, t, (who.heads.saturating_sub(who.babies) as usize).clamp(1, 8), true);
            }
            self.set_table(*p, t, 0, false);
        }
    }

    // ---------------------------------------------------------------- all of it, by the household
    pub(super) fn homely(&mut self) {
        let i = *self.i;
        let who = i.facts.home;
        let home = i.trade == HOME;
        if self.panes.is_some() && !home {
            self.d = Dice(i.seed ^ 0x5_4095);
            for k in (0..self.p.rooms.len()).filter(|k| self.p.rooms[*k].what == Use::Shop).collect::<Vec<_>>() {
                self.wares(k);
            }
        }
        if !home && i.trade as usize != INN {
            return;
        }
        self.d = Dice(i.seed ^ 0x40_3e11);
        let t = tier(i.facts.wealth).max(if home { POOR } else { PLAIN });
        if t == POOR {
            self.take_away(&["rug", "sofa", "armchair", "picture_wall", "clock_wall", "lamp_table"]);
        }
        let tone = match t {
            PLAIN => self.d.one(&[BLUE, LINEN, OCHRE, SAGE]),
            COMFORTABLE => self.d.one(&[MADDER, SAGE, OCHRE, BLUE]),
            _ => self.d.one(&[WINE, GREEN, NAVY]),
        };
        let kitchen = if t >= COMFORTABLE { CHECK } else { tone };
        self.curtains(t, tone, kitchen);
        let large = |s: &Self, what: Use| (0..s.p.rooms.len()).filter(|k| s.p.rooms[*k].what == what).collect::<Vec<_>>();
        let living: Vec<usize> = large(self, if home { Use::Living } else { Use::Bar });
        let kitchens = large(self, Use::Kitchen);
        // (where there is no living room, one lives in the kitchen)
        let living = if living.is_empty() { kitchens.clone() } else { living };
        let beds = large(self, Use::Bed);
        match t {
            POOR => {}
            PLAIN => {
                let tone = if self.d.next() < 0.5 { CHECK } else { LINEN };
                self.tablecloths(tone)
            }
            COMFORTABLE => self.tablecloths(CHECK),
            _ => self.tablecloths(WHITE),
        }
        for &k in &living {
            match t {
                POOR => {}
                PLAIN => self.rug_of(k, 0.34, RAGS, RAGS),
                COMFORTABLE => self.rug_of(k, 0.52, tone, LINEN),
                _ => self.rug_of(k, 0.72, tone, CARPET),
            }
        }
        for &k in &beds {
            match t {
                POOR => {}
                PLAIN => self.rug_of(k, 0.3, RAGS, RAGS),
                _ => self.rug_of(k, 0.45, tone, if t == RICH { CARPET } else { LINEN }),
            }
        }
        if !home {
            return;
        }
        // as many beds as there are to sleep in them, as far as they go in
        let all = crate::things::all();
        let sleeping = |s: &Self| s.p.puts.iter().map(|p| match all[p.what as usize].id.as_str() { "bed_double" => 2, "bed_single" => 1, _ => 0 }).sum::<usize>();
        let need = who.heads.saturating_sub(who.babies) as usize;
        for &k in beds.iter().chain(beds.iter()).chain(living.iter().filter(|_| t == POOR)) {
            if sleeping(self) >= need {
                break;
            }
            self.against("bed_single", k, 0.25);
        }
        if who.babies > 0 {
            if let Some(&k) = beds.first().or(living.first()) {
                self.against("cradle", k, 0.2);
            }
        }
        let Some(&front) = living.first() else { return };
        self.coats(front, who.heads.saturating_sub(who.children + who.babies) as usize, who.children as usize);
        if who.work != build::NO_WORK {
            self.trade_things(who.work as usize, front);
        }
        if who.children > 0 {
            self.toys(front, 3 + 2 * who.children as usize);
            if let Some(&k) = beds.first() {
                self.toys(k, 3);
            }
        }
        if let Some(&k) = kitchens.first() {
            if who.babies + who.children > 0 || t == POOR {
                self.washing(k, who.babies > 0);
            }
        }
        if who.old > 0 {
            // a chair to sit by the stove, and the faces of those who are gone or away
            if let Some(&k) = kitchens.first() {
                self.against("armchair", k, 0.2);
            }
            self.frames(front, 5, false);
        }
        match t {
            RICH => {
                self.frames(front, 1, true);
                self.frames(front, 3, false);
                if let Some(&k) = beds.first() {
                    self.frames(k, 1, true);
                }
                self.hang("clock_wall", front);
                self.hang("picture_wall", front);
            }
            COMFORTABLE => self.frames(front, 2, false),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_walls_go_by_the_same_steps() {
        assert!(include_str!("finish.wgsl").contains("select(select(select(3u, 2u, w < 0.62), 1u, w < 0.45), 0u, w < 0.30)"));
        for (w, t) in [(0.29, POOR), (0.30, PLAIN), (0.45, COMFORTABLE), (0.62, RICH)] {
            assert_eq!(tier(w), t);
        }
    }
}
