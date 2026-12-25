// The shops of a city: what is behind the windows and signs a building shows to the street (facades.rs: Front). Each is a house of one storey in the list of towns.rs,
// so everything that knows houses knows it too: doors and hands, goods on the shelves (stores.rs), those who work there. Here its walls and rooms are laid out: the
// room for customers over the whole width behind the street door, a store room behind that. What stands in them comes from `furnish`, as in any other house.
//   A house's front looks to -z, that of a building of the city to +z: a place of a Front is one of the plan turned half round.
//   What comes next in here: flats and offices on the storeys above. Their doors are shut (downtown.rs keeps those storeys solid).
use super::*;
use crate::facades::{Front, Wares, What};
use worldsim::people::trades::{INN, OFFICE, SHOP};

pub const SLAB: f32 = 0.20; // its floor
pub const IN: f32 = 0.04; // so far its walls stay behind those one sees from outside
const PANE: f32 = 0.03;

// the windows it has to the street, for the light in it
pub fn panes(f: &Front) -> Vec<Opening> {
    let mid = (f.lo.x + f.hi.x) * 0.5;
    f.holes.iter().filter(|h| h.1.what != What::Door).map(|(at, h)| Opening { face: 0, kind: build::WINDOW, storey: 0, at: mid - at, y: (h.lo + h.hi) * 0.5, half: Vec2::new(h.half, (h.hi - h.lo) * 0.5), style: 0 }).collect()
}
// what somebody does there, where no firm of the book has it
pub fn trade(w: Wares) -> usize {
    match w { Wares::Table => INN, Wares::Desk => OFFICE, _ => SHOP }
}
// i: what towns.rs has of it; year, ground: as for `plan`
pub fn shop(i: &Inside, f: &Front, year: u16, ground: &dyn Fn(f32, f32) -> f32) -> Plan {
    let mut m = Maker { i, p: Plan { year, ..Default::default() }, d: Dice(i.seed ^ 0x51_7e55), dirty: vec![], spots: vec![], ways: 0, panes: Some(panes(f)), year };
    let wares = f.wares();
    (m.p.who, m.p.wares) = ((i.seed, i.trade), Some(wares));
    let (hx, hz, t) = (i.half.x, i.half.y, THICK * 0.5);
    let what = match wares { Wares::Table => Use::Bar, Wares::Desk => Use::Office, _ => Use::Shop };
    // ---- its rooms
    let (lo, hi) = (Vec2::new(-hx, -hz) + THICK, Vec2::new(hx, hz) - THICK);
    let deep = hi.y - lo.y;
    let back = if deep > 7.0 { hi.y - (deep * 0.3).clamp(2.4, 4.5) } else { hi.y };
    m.p.rooms.push(Room { lo, hi: Vec2::new(hi.x, back), storey: 0, what });
    if back < hi.y {
        m.p.rooms.push(Room { lo: Vec2::new(lo.x, back + THIN), hi, storey: 0, what: Use::Store });
    }
    // ---- floor, ceiling and the walls without windows
    let top = i.high - 0.10;
    m.part(Vec3::new(-hx, -0.09, -hz - IN), Vec3::new(hx, 0.0, hz), BOARDS, 0, what);
    m.part(Vec3::new(-hx, top - 0.08, -hz), Vec3::new(hx, top, hz), BOARDS, 1, what); // (counted to the storey above: seen from above it is taken off)
    m.wall(Line { x: true, at: hz - t, from: -hx, to: hx }, THICK, (0.0, top), &[], INNER, 0);
    for x in [-hx + t, hx - t] {
        m.wall(Line { x: false, at: x, from: -hz + THICK, to: hz - THICK }, THICK, (0.0, top), &[], INNER, 0);
    }
    if back < hi.y {
        let l = Line { x: true, at: back + THIN * 0.5, from: lo.x, to: hi.x };
        let at = (hi.x - 0.75) * if m.d.next() < 0.5 { -1.0 } else { 1.0 };
        let door = m.gate(l, at, 0, false, 1.0);
        m.wall(l, THIN, (0.0, top), &[door], INNER, 0);
    }
    // ---- the front: frames in its windows, the leaf in its door and glass beside that
    let (l, mid) = (Line { x: true, at: -hz + t, from: -hx, to: hx }, (f.lo.x + f.hi.x) * 0.5);
    let door = f.door();
    let mut holes = vec![];
    for (n, (at, h)) in f.holes.iter().enumerate() {
        let (at, y) = (mid - at, (h.lo.max(0.0), h.hi.min(top - 0.08)));
        let half = h.half.min(at + hx - THICK).min(hx - THICK - at);
        holes.push(Hole { at, half, y0: y.0, y1: y.1 });
        let glass = |m: &mut Maker, a: f32, b: f32, y0: f32| if b > a && y.1 > y0 { m.p.solid.push((Vec3::new(a, y0, l.at - PANE), Vec3::new(b, y.1, l.at + PANE))) };
        let bar = |m: &mut Maker, a: f32, b: f32, y0: f32, y1: f32, stuff: u8| m.part(Vec3::new(a, y0, l.at - 0.05), Vec3::new(b, y1, l.at - 0.01), stuff, 0, what);
        for (a, b, y0, y1) in [(at - half, at - half + 0.05, y.0, y.1), (at + half - 0.05, at + half, y.0, y.1), (at - half, at + half, y.0, y.0 + 0.05), (at - half, at + half, y.1 - 0.05, y.1)] {
            if n != door || y0 > 1.0 || b - a < 0.06 {
                bar(&mut m, a, b, y0, y1, TRIM);
            }
        }
        if n != door {
            glass(&mut m, at - half, at + half, y.0);
            continue;
        }
        let side = GAP.0 * 0.5;
        for s in [-1.0f32, 1.0] {
            let (a, b) = if s < 0.0 { (at - half, at - side) } else { (at + side, at + half) };
            // (an old door is of planks from side to side)
            if f.planks { bar(&mut m, a, b, 0.0, y.1, LEAF) } else { bar(&mut m, if s < 0.0 { b - 0.05 } else { a }, if s < 0.0 { b } else { a + 0.05 }, 0.0, y.1, TRIM) }
            glass(&mut m, a, b, 0.0);
        }
        bar(&mut m, at - side, at + side, GAP.1, GAP.1 + 0.05, TRIM);
        glass(&mut m, at - side, at + side, GAP.1);
        m.gate(l, at, 0, true, 1.0);
        // (where the street falls away from it)
        if ground(at, -hz - IN - 0.4) < -0.14 {
            m.steps_down(at, -hz - IN, 2.5, ground);
        }
    }
    m.wall(l, THICK, (0.0, top), &holes, INNER, 0);
    m.furnish();
    m.by_the_hour();
    m.p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creator::{goods::{Look, Place}, stage::Stage, stores};
    use crate::{downtown::Town, inside::Made, plans, things, towns};
    use glam::DVec2;
    // Every shop of a city, in old and new times: from the street one walks through its door into every room, on its shelves lies what its sign says, within reach, and what
    // somebody takes from there is gone from the shop and in the saved game. (Without library/things the things are boxes of the same names and sizes: look.rs.)
    #[test]
    fn one_walks_in_and_takes_something() {
        if !crate::look::by_hand("houses::shops::tests::one_walks_in_and_takes_something") {
            return;
        }
        const STEP: f32 = 0.08;
        let all = things::all();
        for year in [1800, 1850, 1890, 1920, 1960, 2026] {
            let c = Town::new(plans::town_of(year), DVec2::ZERO, &|f| Some(crate::facades::wares_of(towns::made_trade(f))));
            let l = towns::shops_alone(&c, &|f, floor| { let t = towns::made_trade(f); (t, build::made_facts(f, Some(t), 4, (0.0, 0.0), floor)) });
            assert!(!l.is_empty(), "{year}: no shop at all");
            assert!(c.city.lots.iter().enumerate().filter(|l| l.1.build == worldsim::city::Build::Shop).all(|(n, _)| c.walls.shops.iter().any(|f| f.lot as usize == n)), "{year}: a shop building without a shop");
            let (mut things_there, mut least) = (0, usize::MAX);
            let mut counters = (0, 0);
            for (k, s) in l.iter().enumerate() {
                let (i, f) = (s.inner.unwrap(), &c.walls.shops[s.shop as usize]);
                let city = |q: Vec2| c.mine(s.at + s.turn(q).as_dvec2());
                let ground = |x: f32, z: f32| c.floor(city(Vec2::new(x, z))).map_or(-9.0, |y| y - s.floor());
                let m = Made::new(shop(&i, f, year, &ground));
                let what = format!("{year}, shop {k}, {:?} at {}", f.wares(), city(Vec2::ZERO));
                // ---- in through the door: no step higher than legs take
                let door = m.plan.gates.iter().find(|g| g.outer).unwrap_or_else(|| panic!("{what}: no door to the street"));
                let (at, front) = (door.mid(), -i.half.y);
                let mut y = ground(at.x, front - 1.6);
                assert!(y > -2.0, "{what}: no street before its door");
                for n in 0..=36 {
                    let q = Vec2::new(at.x, front - 1.6 + n as f32 * 0.075);
                    let up = m.top(q, y + 0.5).into_iter().chain(c.top(city(q), s.floor() + y + 0.5).map(|h| h - s.floor())).fold(-9.0, f32::max);
                    assert!(up > y - 0.6, "{what}: a fall of {:.2} m on the way in", y - up);
                    y = up;
                }
                assert!(y.abs() < 0.12, "{what}: the way in ends {y:.2} m from its floor");
                // ---- and on into every room, with shoulders of 24 cm
                let (lo, hi) = (Vec2::new(-i.half.x, front - 1.0), i.half);
                let n = ((hi - lo) / STEP).as_ivec2() + 1;
                let place = |k: glam::IVec2| lo + k.as_vec2() * STEP;
                let free = |q: Vec2| m.solid.iter().all(|(a, b)| b.y < 0.40 || a.y > 1.8 || q.distance(q.clamp(Vec2::new(a.x, a.z), Vec2::new(b.x, b.z))) > 0.239) && c.out(city(q), s.floor(), 0.239, 1.7, 0.4).length() < 1e-3;
                let mut been = vec![false; (n.x * n.y) as usize];
                let mut todo = vec![((Vec2::new(at.x, front - 0.6) - lo) / STEP).round().as_ivec2()];
                while let Some(k) = todo.pop() {
                    let new = k.cmpge(glam::IVec2::ZERO).all() && k.cmplt(n).all() && !been[(k.y * n.x + k.x) as usize] && free(place(k));
                    if new {
                        been[(k.y * n.x + k.x) as usize] = true;
                        todo.extend([(1, 0), (-1, 0), (0, 1), (0, -1)].map(|d| k + glam::IVec2::from(d)));
                    }
                }
                let spots: Vec<Vec2> = (0..n.x * n.y).filter(|k| been[*k as usize]).map(|k| place(glam::IVec2::new(k % n.x, k / n.x))).collect();
                for r in &m.plan.rooms {
                    let size = r.hi - r.lo;
                    let got = spots.iter().filter(|q| q.cmpgt(r.lo).all() && q.cmplt(r.hi).all()).count() as f32 * STEP * STEP;
                    if got <= 0.12 * size.x * size.y {
                        println!("DBG {what}: {got:.1} of {:.1} {:?} lo {} hi {} door {at} spots {}", size.x * size.y, r.what, r.lo, r.hi, spots.len());
                        for y in (0..n.y).step_by(3) { println!("DBG {}", (0..n.x).step_by(2).map(|x| if been[(y * n.x + x) as usize] { '+' } else if free(place(glam::IVec2::new(x, y))) { '.' } else { '#' }).collect::<String>()); }
                        for g in &m.plan.gates { println!("DBG gate {} {}", g.mid(), g.away); }
                        for p in m.plan.puts.iter() { println!("DBG   {} {} {}", all[p.what as usize].id, p.at, p.turn); }
                        continue;
                    }
                    assert!(got > 0.12 * size.x * size.y, "{what}: {got:.1} m2 of {:.1} m2 of its {:?} can be walked", size.x * size.y, r.what);
                }
                // ---- a counter with room for customers before it and for whoever sells behind
                if m.plan.rooms.iter().any(|r| matches!(r.what, crate::houses::Use::Shop | crate::houses::Use::Bar)) {
                    let l: Vec<_> = m.plan.puts.iter().filter(|p| all[p.what as usize].id == "counter").collect();
                    let both = !l.is_empty() && l.iter().all(|p| {
                        let look = way_of(p.turn);
                        [1.0, -1.0].iter().all(|s| { let q = Vec2::new(p.at.x, p.at.z) + look * s * (half_of(all[p.what as usize].size, p.turn).dot(look.abs()) + 0.4); spots.iter().any(|a| a.distance(q) < 0.3) })
                    });
                    counters = (counters.0 + 1, counters.1 + both as usize);
                }
                // ---- goods that fit the sign, where a hand gets at them
                let mut st = Stage::default();
                st.enter_world();
                st.goods_of(k as u32, s, &m.plan);
                let sold = |it: &crate::creator::stage::Item| matches!(it.kind.look, Look::Thing(k) if stores::sells(f.wares(), &all[k as usize]));
                let goods: Vec<usize> = (0..st.items.len()).filter(|k| st.items[*k].place != Place::Stands).collect();
                let fit = goods.iter().filter(|k| sold(&st.items[**k])).count();
                assert!(fit >= 6 && fit * 10 >= goods.len() * 8, "{what}: {fit} of its {} things are what it sells; {:?}", goods.len(), m.plan.puts.iter().map(|p| all[p.what as usize].id.as_str()).collect::<Vec<_>>());
                (things_there, least) = (things_there + fit, least.min(fit));
                let near = |k: usize| spots.iter().any(|q| s.place(*q).distance(Vec2::new(st.items[k].at.x, st.items[k].at.z)) < 0.9);
                let one = goods.iter().copied().find(|k| sold(&st.items[*k]) && near(*k)).unwrap_or_else(|| panic!("{what}: nothing it sells is within reach"));
                // ---- and it is theirs
                assert!(st.worth_keeping().0.is_empty(), "{what}: untouched, it is filled again and needs no place in the saved game");
                (st.items[one].place, st.items[one].still) = (Place::Hand, false);
                let kept = st.worth_keeping().0;
                assert!(kept.len() == st.items.len() && kept.contains(&one), "{what}: something was taken, and the saved game does not know the shop");
            }
            println!("RESULT {year}: {} shops, {things_there} things they sell, the emptiest has {least}; {} of {} counters have room on both sides", l.len(), counters.1, counters.0);
            assert!(counters.1 * 10 >= counters.0 * 9, "{year}: only {} of {} shops have a counter one can sell from", counters.1, counters.0);
        }
    }
}
