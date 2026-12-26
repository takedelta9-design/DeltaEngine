// The rooms of the houses of a city (within.rs), as houses.rs has those of a village: so everything that knows rooms knows these too, who lives and works in them,
// doors and hands, what lies in cupboards, lamps and steps. Each home and each business is a place of its own in the list of towns.rs, though they lie over and beside
// one another; what belongs to nobody, stairs and passages, is one more for each house. A house of one household is one as it is anywhere else.
//   Here a place counts as in houses.rs: its front looks to -z, so it is that of within.rs turned half round.
use super::*;
use crate::downtown::Town;
use crate::facades::What;
use crate::within::{self, Room as Space, Steps, Use as R, ALL, OUT, STREET};
use worldsim::city::{Build, Unit, NONE};

// a place in the list, and where in the city it is
#[derive(Clone, Copy, Debug)]
pub struct Flat {
    pub lot: u32,
    pub from: u8, // its storeys
    pub to: u8,
    pub of: u8,   // whose rooms on them: `Unit::slot`; ALL: nobody's
    pub whole: bool, // all there are
    pub home: u32, // who has it, or NONE
    pub firm: u32,
    pub mid: Vec2, // from the middle of the house, as within.rs counts
    pub half: Vec2,
}
impl Flat {
    fn has(&self, r: &Space) -> bool {
        // (shops with a front are places of their own: shops.rs)
        if r.shop().is_some() {
            return false;
        }
        let common = r.of == ALL || r.what == R::Stair;
        self.whole || if self.of == ALL { common } else { !common && r.of == self.of }
    }
}
// How a house is shared out. here: its units
pub fn flats(t: &Town, lot: u32, here: &[&Unit]) -> Vec<(Flat, Vec<Opening>)> {
    let l = &t.city.lots[lot as usize];
    if !within::has_rooms(l.build) {
        return vec![];
    }
    let plans: Vec<within::Plan> = (0..l.storeys as u32).map(|j| within::plan(&t.shape(lot, j))).collect();
    let mut o: Vec<(Flat, Vec<Opening>)> = vec![];
    let mut put = |f: Flat| {
        let rooms = plans[f.from as usize..f.to as usize].iter().flat_map(|p| p.rooms.iter().filter(|r| f.has(r)));
        let (lo, hi) = rooms.fold((Vec2::MAX, Vec2::MIN), |a, r| (a.0.min(r.lo), a.1.max(r.hi)));
        if lo.x < hi.x {
            let f = Flat { mid: (lo + hi) * 0.5, half: (hi - lo) * 0.5 + THICK, ..f };
            o.push((f, panes(&f, &plans[f.from as usize..f.to as usize])));
        }
    };
    let first = Flat { lot, from: 0, to: l.storeys, of: 0, whole: true, home: NONE, firm: NONE, mid: Vec2::ZERO, half: Vec2::ZERO };
    let one = here.iter().map(|u| (u.home, u.firm)).min().unwrap_or((NONE, NONE));
    if matches!(l.build, Build::Terrace | Build::Villa) || here.iter().all(|u| (u.home, u.firm) == one && u.home == NONE) {
        put(Flat { home: one.0, firm: one.1, ..first });
        return o;
    }
    put(Flat { of: ALL, whole: false, ..first });
    for u in here {
        put(Flat { from: u.storey, to: u.storey + 1, of: u.slot, whole: false, home: u.home, firm: u.firm, ..first });
    }
    // (and what is there though nobody ever counted it)
    for (j, p) in plans.iter().enumerate() {
        let mut of: Vec<u8> = p.rooms.iter().filter(|r| r.of < within::FRONT && r.what != R::Stair).map(|r| r.of).filter(|k| !here.iter().any(|u| (u.storey as usize, u.slot) == (j, *k))).collect();
        of.sort_unstable();
        of.dedup();
        of.into_iter().for_each(|k| put(Flat { from: j as u8, to: j as u8 + 1, of: k, whole: false, ..first }));
    }
    o
}
// the windows of its rooms, as rooms.wgsl and the curtains want them
fn panes(f: &Flat, plans: &[within::Plan]) -> Vec<Opening> {
    let mut o = vec![];
    for (st, p) in plans.iter().enumerate() {
        for w in p.windows.iter().filter(|w| f.has(&p.rooms[w.room as usize]) && w.what != What::Gate) {
            let at = if w.face < 2 { f.mid.x } else { f.mid.y } - w.at;
            o.push(Opening { face: [0, 1, 3, 2][w.face as usize], kind: build::WINDOW, storey: st as u8, at, y: st as f32 * p.high + (w.lo + w.hi) * 0.5, half: Vec2::new(w.half, (w.hi - w.lo) * 0.5), style: 0 });
        }
    }
    // (in the order of the walls: build::per_face)
    o.sort_by_key(|o| o.face);
    o
}
fn use_of(r: &Space, home: bool) -> Use {
    match r.what {
        R::Way | R::Stair | R::Lift | R::Hall | R::Lobby => Use::Passage,
        R::One | R::Kitchen => Use::Kitchen,
        R::Living => Use::Living,
        R::Bed => Use::Bed,
        R::Bath => Use::Bath,
        R::Store => Use::Store,
        R::Shop => Use::Shop,
        R::Office => if home { Use::Study } else { Use::Office },
        R::Class => Use::School,
        R::Ward => Use::Ward,
        R::Work => Use::Work,
        R::Nave => Use::Landing,
    }
}
impl Town {
    pub fn shape(&self, lot: u32, j: u32) -> within::Shape {
        let (w, n) = (&self.walls, lot as usize);
        let h = &w.houses[n];
        within::shape(&self.city.lots[n], h, &w.main[w.of[n][0].start as usize..w.of[n][0].end as usize], w.floors[(h.id[1] + j) as usize] & 255, w.fronts(lot).len() as u32, j, self.city.year)
    }
}

// where to stand in a room of the city, and what to look at from there, both in the world: for the look scenes
pub const ROOMS: [&str; 5] = ["poor", "stairs", "flat", "office", "bed"];
pub fn corner(view: &str) -> Option<(Vec3, Vec3)> {
    let (t, c) = (crate::towns::get()?, crate::downtown::get()?);
    let (what, least) = match view { "poor" => (R::One, 0), "stairs" => (R::Stair, 1), "flat" => (R::Living, 2), "office" => (R::Office, 1), "bed" => (R::Bed, 1), _ => return None };
    let free = |n: u32, j: u32| -> Option<(Vec3, Vec3)> {
        let p = within::plan(&c.shape(n, j));
        let r = p.rooms.iter().find(|r| r.what == what)?;
        let h = &c.walls.houses[n as usize];
        let place = |q: Vec2, y: f32| { let p = c.org + (Vec2::new(h.at[0], h.at[2]) + Vec2::from_angle(h.at[3]).rotate(q)).as_dvec2(); Vec3::new(p.x as f32, h.at[1] + j as f32 * h.half[2] + y, p.y as f32) };
        // (in a corner where nothing stands)
        let l = t.storey(n, j as u8);
        let stands: Vec<Vec2> = l.iter().filter_map(|k| Some((*k, crate::inside::make(*k)?))).flat_map(|(k, m)| { let s = &t.solids[k as usize]; m.plan.puts.iter().filter(move |p| p.storey as u32 + t.flat(k).map_or(0, |f| f.from as u32) == j).map(move |p| (s.at + s.turn(Vec2::new(p.at.x, p.at.z)).as_dvec2()).as_vec2()) }).collect();
        let at = |a: f32, b: f32| r.lo + r.size() * Vec2::new(a, b);
        let e = [0.42 / r.size().x, 0.42 / r.size().y];
        [(e[0], e[1]), (1.0 - e[0], e[1]), (e[0], 1.0 - e[1]), (1.0 - e[0], 1.0 - e[1])].into_iter().map(|(x, z)| (place(at(x, z), 1.62), place(at(1.0 - x, 1.0 - z) * 0.55 + at(0.5, 0.5) * 0.45, 0.85)))
            .find(|(a, _)| stands.iter().all(|s| s.distance(Vec2::new(a.x, a.z)) > 0.75))
    };
    (0..c.city.lots.len() as u32).filter(|n| within::has_rooms(c.city.lots[*n as usize].build)).flat_map(|n| (least..c.city.lots[n as usize].storeys as u32).map(move |j| (n, j))).take(6000).find_map(|(n, j)| free(n, j))
}

// i: what towns.rs has of it; panes: its windows (`flats`); year, ground: as for `plan`
pub fn flat_plan(t: &Town, f: &Flat, i: &Inside, panes: Vec<Opening>, year: u16, ground: &dyn Fn(f32, f32) -> f32) -> Plan {
    let plans: Vec<within::Plan> = (f.from as u32..f.to as u32).map(|j| within::plan(&t.shape(f.lot, j))).collect();
    let mut m = Maker { i, p: Plan { year, ..Default::default() }, d: Dice(i.seed ^ 0x51_7e55), dirty: vec![], spots: vec![], ways: 0, panes: Some(panes), year, ones: vec![] };
    m.p.who = (i.seed, i.trade);
    let home = f.home != NONE;
    for (st, p) in plans.iter().enumerate() {
        let base = st as f32 * i.high;
        let turned = |lo: Vec3, hi: Vec3| (Vec3::new(f.mid.x - hi.x, lo.y + base, f.mid.y - hi.z), Vec3::new(f.mid.x - lo.x, hi.y + base, f.mid.y - lo.z));
        // (what lies flat ends at the front as well: outside is what facades.rs draws)
        let flat = |a: (Vec2, Vec2), y: (f32, f32)| {
            let edge = Vec3::new(i.half.x, f32::MAX, i.half.y);
            let (lo, hi) = turned(Vec3::new(a.0.x, y.0, a.0.y), Vec3::new(a.1.x, y.1, a.1.y));
            (lo.max(-edge), hi.min(edge))
        };
        // (which place of m.p.rooms each has)
        let mut place = vec![None; p.rooms.len()];
        for (k, r) in p.rooms.iter().enumerate().filter(|r| f.has(r.1)) {
            let what = use_of(r, home);
            place[k] = Some(m.p.rooms.len());
            if r.what == R::One {
                m.ones.push(m.p.rooms.len());
            }
            m.p.rooms.push(Room { lo: f.mid - r.hi, hi: f.mid - r.lo, storey: st as u8, what });
            if r.what == R::Lift {
                m.p.lift = Some((f.mid - r.hi, f.mid - r.lo));
            }
            // ---- the floor, and the ceiling under the next one: open where stairs or a lift go through
            for a in within::floors(p, k) {
                let (lo, hi) = flat(a, (-0.09, 0.0));
                m.part(lo, hi, BOARDS, st, what);
            }
            let up = r.what == R::Stair || r.what == R::Lift;
            let over = match plans.get(st + 1) {
                Some(n) if up => n.rooms.iter().position(|q| q.what == r.what).map_or(vec![], |q| within::floors(n, q)),
                _ => vec![(r.lo - within::T * 0.5, r.hi + within::T * 0.5)],
            };
            for a in over {
                let (lo, hi) = flat(a, (i.high - within::SLAB, i.high - 0.10));
                m.part(lo, hi, BOARDS, st, what);
            }
            if up && st + 1 < plans.len() {
                for (a, b) in [(r.lo - 0.06, Vec2::new(r.hi.x + 0.06, r.lo.y)), (Vec2::new(r.lo.x - 0.06, r.hi.y), r.hi + 0.06), (Vec2::new(r.lo.x - 0.06, r.lo.y), Vec2::new(r.lo.x, r.hi.y)), (Vec2::new(r.hi.x, r.lo.y), Vec2::new(r.hi.x + 0.06, r.hi.y))] {
                    let (lo, hi) = flat((a, b), (i.high - within::SLAB, i.high));
                    m.part(lo, hi, INNER, st, what);
                }
            }
            // ---- its walls: they end behind the front, which facades.rs draws
            for w in within::walls(p, k) {
                let (lo, hi) = turned(w.lo, w.hi);
                let edge = Vec3::new(i.half.x, f32::MAX, i.half.y);
                let (lo, hi) = (lo.max(-edge), hi.min(edge));
                match w.door {
                    within::NO => m.part(lo, hi, INNER, st, what),
                    within::PANE => m.p.solid.push((lo, hi)),
                    _ => {}
                }
            }
            // what is round doors and windows
            for s in (0..4u8).map(|n| (n, within::side(p, k, n))) {
                let (n, s) = s;
                let bar = |m: &mut Maker, u: (f32, f32), y: (f32, f32), off: (f32, f32), stuff: u8, tone: u8| {
                    let (a, b) = (s.at + s.to * off.0, s.at + s.to * off.1);
                    let (a, b) = (a.min(b), a.max(b));
                    let (lo, hi) = if n < 2 { turned(Vec3::new(u.0, y.0, a), Vec3::new(u.1, y.1, b)) } else { turned(Vec3::new(a, y.0, u.0), Vec3::new(b, y.1, u.1)) };
                    let was = m.p.parts.len();
                    m.part(lo, hi, stuff, st, what);
                    if m.p.parts.len() > was {
                        m.p.parts[was].tone = tone;
                    }
                };
                for h in &s.holes {
                    if h.door != within::NO {
                        if p.doors[h.door as usize].leaf {
                            for (a, b) in [(h.u0 - 0.075, h.u0), (h.u1, h.u1 + 0.075)] {
                                bar(&mut m, (a.max(s.from), b.min(s.till)), (0.0, h.y1 + 0.075), (-0.016, 0.0), TRIM, 0);
                            }
                            bar(&mut m, (h.u0, h.u1), (h.y1, h.y1 + 0.075), (-0.016, 0.0), TRIM, 0);
                        }
                        continue;
                    }
                    let w = &p.windows[h.window as usize];
                    let (u, y) = ((h.u0, h.u1), (h.y0, h.y1));
                    if w.what == What::Gate {
                        bar(&mut m, u, y, (0.12, 0.17), LEAF, 0);
                        continue;
                    }
                    for (a, b) in [((u.0, u.0 + 0.05), y), ((u.1 - 0.05, u.1), y), (u, (y.0, y.0 + 0.05)), (u, (y.1 - 0.05, y.1))] {
                        bar(&mut m, a, b, (0.13, 0.17), TRIM, 1);
                    }
                    let mid = (u.0 + u.1) * 0.5;
                    if u.1 - u.0 > 0.84 && matches!(w.what, What::Window | What::Balcony) {
                        bar(&mut m, (mid - 0.035, mid + 0.035), y, (0.125, 0.175), TRIM, 1);
                    }
                    if y.0 > 0.2 {
                        bar(&mut m, (u.0 - 0.05, u.1 + 0.05), (y.0 - 0.035, y.0 + 0.004), (-0.05, 0.13), TRIM, 0);
                    }
                }
            }
        }
        // ---- doors: that of a home to the passage is its own
        for d in &p.doors {
            let (a, b) = (place[d.a as usize], place.get(d.b as usize).copied().flatten());
            let mine = |k: u8| k != STREET && place[k as usize].is_some();
            // (the leaf of one to a shop is the shop's, but one has to get to it from here as well)
            let sold = |k: u8| k != STREET && p.rooms[k as usize].shop().is_some();
            if let Some(room) = if mine(d.a) && sold(d.b) { a } else if mine(d.b) && sold(d.a) { b } else { None } {
                let at = f.mid - d.at;
                let r = m.p.rooms[room];
                let into = if d.over { Vec2::X * ((r.lo.x + r.hi.x) * 0.5 - at.x).signum() } else { Vec2::Y * ((r.lo.y + r.hi.y) * 0.5 - at.y).signum() };
                m.dirty.push((st as u8, at - 0.62, at + 0.62));
                m.spots.push((room, at + into * 0.45));
                continue;
            }
            let common = |k: u8| k == STREET || { let r = &p.rooms[k as usize]; r.of == ALL || r.what == R::Stair };
            if !(mine(d.a) && (mine(d.b) || common(d.b)) || mine(d.b) && common(d.a)) {
                continue;
            }
            let both = mine(d.a) && mine(d.b);
            let at = f.mid - d.at;
            if !d.leaf {
                // (nothing may stand in the way)
                let h = if d.over { Vec2::new(0.6, d.half) } else { Vec2::new(d.half, 0.6) };
                m.dirty.push((st as u8, at - h, at + h));
                continue;
            }
            // it opens into the room, not into the passage
            let Some(to) = (if mine(d.b) && !(both && common(d.b)) { b } else { a }) else { continue };
            let r = m.p.rooms[to];
            let to = if d.over { ((r.lo.x + r.hi.x) * 0.5 - at.x).signum() } else { ((r.lo.y + r.hi.y) * 0.5 - at.y).signum() };
            let l = Line { x: !d.over, at: if d.over { at.x } else { at.y }, from: 0.0, to: 0.0 };
            m.gate(l, if d.over { at.y } else { at.x }, st, !both, to);
            // (where the street falls away from it)
            let front = -i.half.y - (OUT - THICK);
            if d.b == STREET && ground(at.x, front - 0.4) < -0.14 {
                m.steps_down(at.x, front, 2.5, ground);
            }
        }
        // ---- stairs
        let Some(k) = p.rooms.iter().position(|r| r.what == R::Stair).filter(|k| place[*k].is_some()) else { continue };
        for s in within::steps(p).0 {
            let (lo, hi) = turned(s.lo, s.hi);
            m.part(lo, hi, STAIR, st, Use::Passage);
        }
        m.rails(p, &p.rooms[k], st, &turned);
    }
    if f.of == ALL && !f.whole || (f.home, f.firm) == (NONE, NONE) {
        return m.p;
    }
    m.furnish();
    m.homely();
    m.by_the_hour();
    m.p
}
const RAIL_HIGH: f32 = 0.90;
impl Maker<'_> {
    // a hand rail from step to step, with its bars, and one round the hole over the stairs
    fn rails(&mut self, p: &within::Plan, r: &Space, st: usize, turned: &dyn Fn(Vec3, Vec3) -> (Vec3, Vec3)) {
        // u: across; from z0, where the lowest step is y0 high, along z, `n` steps
        let flight = |m: &mut Self, x: f32, z0: f32, tread: f32, y0: f32, rise: f32, n: u32| {
            for k in 0..n {
                let (z, y) = (z0 + (k as f32 + 0.5) * tread, y0 + k as f32 * rise);
                let (lo, hi) = turned(Vec3::new(x - 0.011, y, z - 0.011), Vec3::new(x + 0.011, y + RAIL_HIGH + 0.01, z + 0.011));
                m.part(lo, hi, TRIM, st, Use::Passage);
            }
            let (a, b) = (z0, z0 + n as f32 * tread);
            let (lo, hi) = turned(Vec3::new(x - 0.028, y0 - rise * 0.5 + RAIL_HIGH, a.min(b)), Vec3::new(x + 0.028, y0 + (n as f32 - 0.5) * rise + RAIL_HIGH + RAIL_THICK, a.max(b)));
            // (turned round, what climbs to -z climbs to +z)
            m.p.parts.push(Part { lo, hi, stuff: RAIL, storey: st as u8, room: 0, tone: (tread > 0.0) as u8 });
        };
        let level = |m: &mut Self, a: Vec2, b: Vec2| {
            let (lo, hi) = (a.min(b) - 0.028, a.max(b) + 0.028);
            let (l, h) = turned(Vec3::new(lo.x, RAIL_HIGH, lo.y), Vec3::new(hi.x, RAIL_HIGH + RAIL_THICK, hi.y));
            m.part(l, h, TRIM, st, Use::Passage);
            let n = (a.distance(b) / 0.13).ceil().max(1.0);
            for j in 0..=n as u32 {
                let q = a.lerp(b, j as f32 / n);
                let (l, h) = turned(Vec3::new(q.x - 0.011, 0.0, q.y - 0.011), Vec3::new(q.x + 0.011, RAIL_HIGH, q.y + 0.011));
                m.part(l, h, TRIM, st, Use::Passage);
            }
        };
        let below = !p.first;
        if p.steps == Steps::Round {
            let (n, h, tread) = within::rise(p.high, false);
            let first = n.div_ceil(2);
            let (mid, z1) = ((r.lo.x + r.hi.x) * 0.5, r.hi.y - 1.18);
            let half = z1 - (first - 1) as f32 * tread;
            if p.up {
                flight(self, mid + 0.025, z1, -tread, h, h, first - 1);
                flight(self, mid - 0.025, half, tread, (first + 1) as f32 * h, h, n - first - 1);
                let foot = self.foot(Vec2::new((mid + r.hi.x) * 0.5, z1), turned);
                self.p.flights.push(Flight { foot, up: Vec2::Y, run: (first - 1) as f32 * tread, storey: st as u8, back: (r.hi.x - r.lo.x) * 0.5 });
            } else if below {
                level(self, Vec2::new(mid, z1), Vec2::new(r.hi.x, z1));
            }
        } else if p.steps == Steps::Straight {
            let (n, _, tread) = within::rise(p.high, true);
            let run = ((n - 1) as f32 * tread).min(r.size().y - 1.1);
            let (tread, h) = (run / (n - 1) as f32, p.high / n as f32);
            let left = within::straight_left(p, r);
            let edge = if left { r.lo.x + 0.80 } else { r.hi.x - 0.80 };
            let z1 = r.hi.y - within::FOOT;
            let mid = if left { r.lo.x + 0.40 } else { r.hi.x - 0.40 };
            if p.up {
                flight(self, if left { edge - 0.03 } else { edge + 0.03 }, z1, -tread, h, h, n - 1);
                let foot = self.foot(Vec2::new(mid, z1), turned);
                self.p.flights.push(Flight { foot, up: Vec2::Y, run, storey: st as u8, back: 0.0 });
                let (lo, hi) = (Vec2::new(foot.x - 0.42, foot.y - 0.75), Vec2::new(foot.x + 0.42, foot.y + run));
                self.dirty.push((st as u8, lo, hi));
                self.dirty.push((st as u8 + 1, lo + Vec2::Y * 0.8, hi + Vec2::Y * 0.8));
            }
            if below {
                let x = if left { edge + 0.03 } else { edge - 0.03 };
                level(self, Vec2::new(x, z1 - run + 0.05), Vec2::new(x, z1 - 2.0 * tread));
                level(self, Vec2::new(if left { r.lo.x } else { r.hi.x }, z1 - 2.0 * tread + 0.03), Vec2::new(x, z1 - 2.0 * tread + 0.03));
            }
        }
    }
    fn foot(&self, p: Vec2, turned: &dyn Fn(Vec3, Vec3) -> (Vec3, Vec3)) -> Vec2 {
        let q = Vec3::new(p.x, 0.0, p.y);
        let a = turned(q, q).0;
        Vec2::new(a.x, a.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inside::Made;
    use crate::towns::Towns;
    fn sold(f: u32) -> Option<crate::facades::Wares> {
        Some(crate::facades::wares_of(crate::towns::made_trade(f)))
    }
    // everything somebody bumps into and stands on round one house whose storeys are all open
    struct Feet<'a> {
        c: &'a Town,
        t: &'a Towns,
        made: Vec<(u32, Made)>,
        car: f32, // how high that of the lift stands over the ground floor
    }
    impl Feet<'_> {
        fn of<'a>(c: &'a Town, t: &'a Towns, lot: u32) -> Feet<'a> {
            let n = c.city.lots[lot as usize].storeys;
            let mut l: Vec<u32> = (0..n).flat_map(|j| t.storey(lot, j)).collect();
            l.sort_unstable();
            l.dedup();
            (0..n).for_each(|j| c.open(lot, j));
            let made = l.into_iter().map(|k| (k, Made::new(flat_plan(c, t.flat(k).unwrap(), &t.solids[k as usize].inner.unwrap(), t.panes(k), 2026, &|_, _| 0.0)))).collect();
            Feet { c, t, made, car: 0.0 }
        }
        // where one stands there, coming from a height, if there is room for shoulders and a head
        fn stand(&self, p: glam::DVec2, y: f32) -> Option<f32> {
            let step = 0.48;
            let near = || self.made.iter().map(|(k, m)| (&self.t.solids[*k as usize], m));
            let top = near().filter_map(|(s, m)| m.top(s.mine(p), y + step - s.floor()).map(|h| h + s.floor())).chain(self.c.top(self.c.mine(p), y + step)).chain(self.shaft(p, 0.0).filter(|h| *h <= y + step)).max_by(f32::total_cmp)?;
            // (the door of the shaft is shut while the car is elsewhere: inside::shaft_out)
            if self.shaft(p, 0.24).is_some_and(|h| (h - top).abs() > 0.4) {
                return None;
            }
            let free = self.c.out(self.c.mine(p), top, 0.24, 1.5, step).length() < 0.01 && near().all(|(s, m)| m.out(s.mine(p), top - s.floor(), 0.24, 1.5, step).length() < 0.01);
            (free && top > y - 0.6).then_some(top)
        }
        // how high the car is, for somebody in its shaft or so near to it
        fn shaft(&self, p: glam::DVec2, r: f32) -> Option<f32> {
            self.made.iter().find_map(|(k, m)| {
                let ((lo, hi), s) = (m.plan.lift?, &self.t.solids[*k as usize]);
                let q = s.mine(p) - (lo + hi) * 0.5;
                ((q.abs() - (hi - lo) * 0.5).max_element() < r).then_some(s.floor() + self.car)
            })
        }
        // everywhere one gets on foot from there. Doors are open
        fn walk(&self, from: glam::DVec2, y: f32) -> Vec<(glam::DVec2, f32)> {
            const STEP: f64 = 0.12;
            let mut been = std::collections::HashSet::new();
            let mut todo = vec![((0i32, 0i32), y)];
            let mut o = vec![];
            while let Some((c, y)) = todo.pop() {
                let p = from + glam::DVec2::new(c.0 as f64, c.1 as f64) * STEP;
                let Some(h) = self.stand(p, y).filter(|_| p.distance(from) < 45.0) else { continue };
                if been.insert((c, (h * 3.0).round() as i32)) {
                    o.push((p, h));
                    todo.extend([(1, 0), (-1, 0), (0, 1), (0, -1)].map(|d| ((c.0 + d.0, c.1 + d.1), h)));
                }
            }
            o
        }
    }
    // From the street through the front door and up all the stairs into the homes on the ninth floor, with the feet of the game
    #[test]
    fn from_the_street_to_the_ninth_floor() {
        if !crate::look::by_hand("houses::indoors::tests::from_the_street_to_the_ninth_floor") { return; }
        // (the flats of the sample end with the eighth floor: two more, let as those are)
        let mut city = worldsim::city::City::sample();
        let lot = city.lots.iter().position(|l| l.build == Build::Flats).expect("a house of flats") as u32;
        let (top, high) = (city.lots[lot as usize].storeys, city.lots[lot as usize].storeys.max(10));
        let more: Vec<Unit> = city.units.iter().filter(|u| u.lot == lot && u.storey + 1 == top).flat_map(|u| (top..high).map(|j| Unit { storey: j, home: u.home + (j + 1 - top) as u32 * 8, ..*u })).collect();
        city.lots[lot as usize].storeys = high;
        let end = city.units.iter().rposition(|u| u.lot == lot).unwrap() + 1;
        city.units.splice(end..end, more);
        let c = Town::new(city, glam::DVec2::new(1000.0, 1000.0), &sold);
        let t = Towns::only_city(&c);
        let mut feet = Feet::of(&c, &t, lot);
        let (h, l) = (&c.walls.houses[lot as usize], &c.city.lots[lot as usize]);
        let street = c.org + Vec2::from(l.front()).as_dvec2() + Vec2::from_angle(l.way).rotate(Vec2::Y * 1.2).as_dvec2();
        let y = c.floor(c.mine(street)).expect("a pavement");
        let been = feet.walk(street, y);
        println!("house {lot}: {} storeys, {} places, {} parts; {} spots reached, the highest {:.1} m over the street", l.storeys, feet.made.len(), feet.made.iter().map(|m| m.1.plan.parts.len()).sum::<usize>(), been.len(), been.iter().map(|p| p.1).fold(0.0, f32::max) - y);
        // into how many rooms of each storey
        let mut missed = 0;
        for j in 0..l.storeys as u32 {
            let p = within::plan(&c.shape(lot, j));
            let floor = h.at[1] + j as f32 * h.half[2];
            let way = Vec2::from_angle(h.at[3]);
            let into = p.rooms.iter().filter(|r| r.what != R::Lift && !(r.what == R::Store && r.of == ALL)).map(|r| been.iter().any(|(q, y)| { let q = Vec2::new(way.x, -way.y).rotate(c.mine(*q) - Vec2::new(h.at[0], h.at[2])); (y - floor).abs() < 0.1 && q.cmpgt(r.lo).all() && q.cmplt(r.hi).all() })).collect::<Vec<_>>();
            let n = into.iter().filter(|i| !**i).count();
            println!("  storey {j}: into {} of {} rooms", into.len() - n, into.len());
            missed += n;
        }
        assert!(been.iter().any(|p| p.1 > h.at[1] + 8.0 * h.half[2] - 0.1), "nobody gets to the ninth floor");
        assert_eq!(missed, 0);
        // and with the lift: into its car on the ground floor, and out of it into a home on the ninth, without a step of the stairs
        let car = been.iter().find(|(p, y)| (y - h.at[1]).abs() < 0.05 && feet.shaft(*p, -0.3).is_some()).expect("nobody gets into the lift").0;
        assert!(!been.iter().any(|(p, y)| *y > h.at[1] + 1.0 && feet.shaft(*p, -0.1).is_some()), "somebody walks in a shaft without a car");
        feet.car = 8.0 * h.half[2];
        let up = feet.walk(car, h.at[1] + feet.car);
        let homes = t.storey(lot, 8).into_iter().filter(|k| t.flat(*k).is_some_and(|f| f.of != ALL)).map(|k| &t.solids[k as usize]).collect::<Vec<_>>();
        let seen = homes.iter().filter(|s| up.iter().any(|(p, y)| (y - s.floor()).abs() < 0.1 && { let q = s.mine(*p).abs(); q.x < s.half.x - 0.5 && q.y < s.half.y - 0.5 })).count();
        println!("  the lift: {} spots on the ninth floor, into {seen} of {} homes", up.len(), homes.len());
        assert!(!homes.is_empty() && seen == homes.len());
    }
    // Every room is somebody's, or everybody's, and only once; every home of the city has its rooms; nothing of them reaches out of the walls
    #[test]
    fn rooms_for_everybody() {
        if !crate::look::by_hand("houses::indoors::tests::rooms_for_everybody") { return; }
        for year in [1890, 2026] {
            let c = Town::new(if year == 2026 { worldsim::city::City::sample() } else { crate::plans::town_of(year) }, glam::DVec2::new(1000.0, 1000.0), &sold);
            let t = Towns::only_city(&c);
            let (mut rooms, mut parts, mut puts, mut none, mut out) = (0, 0, 0, 0, 0);
            let mut places = 0;
            for n in (0..c.city.lots.len() as u32).step_by(7) {
                let l = &c.city.lots[n as usize];
                let mut l: Vec<u32> = (0..l.storeys).flat_map(|j| t.storey(n, j)).collect();
                l.sort_unstable();
                l.dedup();
                let want: usize = if within::has_rooms(c.city.lots[n as usize].build) { (0..c.city.lots[n as usize].storeys as u32).map(|j| within::plan(&c.shape(n, j)).rooms.iter().filter(|r| r.shop().is_none()).count()).sum() } else { 0 };
                let mut have = 0;
                for k in l {
                    let (s, f) = (&t.solids[k as usize], t.flat(k).unwrap());
                    let p = flat_plan(&c, f, &s.inner.unwrap(), t.panes(k), 2026, &|_, _| 0.0);
                    places += 1;
                    have += p.rooms.len();
                    parts += p.parts.len();
                    puts += p.puts.len();
                    none += (f.home != NONE && p.gates.is_empty()) as u32;
                    let edge = Vec3::new(s.half.x + 0.01, f32::MAX, s.half.y + 0.01);
                    out += p.parts.iter().filter(|b| b.stuff != STONE && b.stuff != TRIM && (b.hi.cmpgt(edge).any() || b.lo.cmplt(-edge).any())).count();
                }
                assert_eq!(have, want, "{year}: rooms of house {n}, a {:?}", c.city.lots[n as usize].build);
                rooms += have;
            }
            println!("{year}: {places} places with {rooms} rooms, {:.0} parts and {:.1} things each; {none} homes without a door, {out} parts outside", parts as f32 / places as f32, puts as f32 / places as f32);
            assert_eq!((none, out), (0, 0));
        }
    }
    // TRY: `look` out of the program of the tests
    #[test]
    #[ignore]
    fn picture() {
        let a: Vec<String> = std::env::var("LOOK").unwrap().split(' ').map(String::from).collect();
        crate::look::run(&a);
    }
}
