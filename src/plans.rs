// Towns of other years for the pictures of `look` and for tests, as long as there is no world to take one from: a few crooked streets with a row of houses along
// each, of the kinds, sizes and years the world maker gives them (worldsim makes the real ones). And from where to look at a town, whoever made it.
use crate::stands::Dice;
use glam::Vec2;
use worldsim::city::{Area, Build, City, Class, District, Ground, Lot, Node, Street, Unit, Zone, NONE};

fn v2(p: (f32, f32)) -> Vec2 {
    Vec2::new(p.0, p.1)
}
// how far a place is from a line
fn away(p: Vec2, l: &[(f32, f32)]) -> f32 {
    l.windows(2).map(|w| { let (a, b) = (v2(w[0]), v2(w[1])); let d = b - a; (p - a - d * ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0)).length() }).fold(f32::MAX, f32::min)
}
// do two houses stand in one another
fn meet(a: &Lot, b: &Lot) -> bool {
    if v2(a.at).distance(v2(b.at)) > Vec2::new(a.half.0, a.half.1).length() + Vec2::new(b.half.0, b.half.1).length() {
        return false;
    }
    [a, b].iter().all(|l| {
        let u = Vec2::from_angle(l.way);
        [u, u.perp()].iter().all(|n| {
            let along = |l: &Lot| l.corners().iter().map(|p| v2(*p).dot(*n)).fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v)));
            let (x, y) = (along(a), along(b));
            x.1.min(y.1) - x.0.max(y.0) > 0.03
        })
    })
}
pub fn inside(l: &Lot, p: Vec2, by: f32) -> bool {
    let q = Vec2::from_angle(-l.way).rotate(p - v2(l.at));
    q.x.abs() < l.half.0 + by && q.y.abs() < l.half.1 + by
}
const COLS: usize = 6;
const ROWS: usize = 5;
// (three sorts of town: crooked and old, of the 19th century, of the 20th)
pub fn town_of(year: u16) -> City {
    let age = if year < 1850 { 0 } else if year < 1930 { 1 } else { 2 };
    let mut d = Dice(year as u32 ^ 0x70_3141);
    let step = [Vec2::new(66.0, 56.0), Vec2::new(92.0, 74.0), Vec2::new(104.0, 84.0)][age];
    let crooked = [8.0, 2.5, 0.0][age];
    let mut c = City { year, ..Default::default() };
    let name = |c: &mut City, s: String| { c.names.push(s); c.names.len() as u32 - 1 };
    c.name = name(&mut c, "Oldham Cross".into());
    c.districts.push(District { zone: Zone::OldTown, name: 0, at: (0.0, 0.0) });
    let id = |i: usize, j: usize| j * COLS + i;
    for j in 0..ROWS {
        for i in 0..COLS {
            let off = Vec2::new(d.of(-1.0, 1.0), d.of(-1.0, 1.0)) * crooked;
            let p = (Vec2::new(i as f32, j as f32) - Vec2::new(COLS as f32 - 1.0, ROWS as f32 - 1.0) * 0.5) * step + off;
            c.nodes.push(Node { at: p.into(), lights: age == 2 && j == ROWS / 2 && (1..COLS - 1).contains(&i) });
        }
    }
    // the main road runs through the middle, a wide one crosses it, lanes lie between
    let rows = ["Tanner Lane", "Church Street", "High Street", "Mill Lane", "Wall Street"];
    let cols = ["West Gate", "Baker Row", "Bridge Street", "Market Street", "Well Lane", "East Gate"];
    let (rows, cols): (Vec<u32>, Vec<u32>) = (rows.iter().map(|s| name(&mut c, s.to_string())).collect(), cols.iter().map(|s| name(&mut c, s.to_string())).collect());
    let mut join = |c: &mut City, a: usize, b: usize, class: Class, name: u32| {
        let (p, q) = (v2(c.nodes[a].at), v2(c.nodes[b].at));
        let bend = (p + q) * 0.5 + (q - p).perp().normalize() * d.of(-1.0, 1.0) * crooked * 0.4;
        let (half, pave, lanes) = match class { Class::Avenue => (if age == 0 { 6.6 } else { 8.6 }, 3.8, [2, 2]), Class::Street => (5.3, 2.6, [1, 1]), _ => (2.3, 1.2, [1, 1]) }; // lanes both ways: one-way they would lead out of the town and not back
        c.streets.push(Street { class, name, from: a as u32, to: b as u32, lanes, parks: age == 2 && class == Class::Street, half, pave, line: vec![p.into(), bend.into(), q.into()] });
    };
    for j in 0..ROWS {
        for i in 0..COLS - 1 {
            join(&mut c, id(i, j), id(i + 1, j), if j == ROWS / 2 { Class::Avenue } else if age == 0 { Class::Lane } else { Class::Street }, rows[j]);
        }
    }
    for i in 0..COLS {
        for j in 0..ROWS - 1 {
            join(&mut c, id(i, j), id(i, j + 1), if i == 3 || age > 0 && i % 2 == 1 { Class::Street } else { Class::Lane }, cols[i]);
        }
    }
    // a square with the church on it, north of the main road; later a park beside it
    let cell = |c: &City, i: usize, j: usize, from: f32| {
        let p = [id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1)].map(|k| v2(c.nodes[k].at));
        let mid = p.iter().sum::<Vec2>() * 0.25;
        // (as wide as the streets round it leave it)
        let clear = |q: Vec2| c.streets.iter().all(|s| away(q, &s.line) > s.half + s.pave + 0.1);
        let edge = |k: usize| (1..80).map(|t| p[k].lerp(mid, t as f32 / 80.0)).find(|q| clear(*q)).unwrap_or(mid);
        let e = [0, 1, 2, 3].map(edge);
        [e[0].lerp(e[3], from), e[1].lerp(e[2], from), e[2], e[3]]
    };
    let square = cell(&c, 2, 1, 0.0);
    let (mid, wide) = ((square[0] + square[1]) * 0.5, square[0].distance(square[1]));
    let deep = square[0].distance(square[3]);
    let mut lots: Vec<Lot> = vec![];
    let near = |c: &City, p: Vec2| (0..c.streets.len()).min_by(|a, b| away(p, &c.streets[*a].line).total_cmp(&away(p, &c.streets[*b].line))).unwrap() as u32;
    let church = Vec2::new(8.4f32.min(wide * 0.3), 15.0f32.min(deep * 0.36));
    let south = ((square[3] + square[2]) * 0.5 - mid).normalize();
    let way = (-south.x).atan2(south.y);
    // (streets are crooked: it stands as far back as it must)
    let clear = |at: Vec2| (0..64).all(|k| { let t = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 64.0); let e = t / t.abs().max_element(); let p = at + Vec2::from_angle(way).rotate(e * church); c.streets.iter().all(|s| away(p, &s.line) > s.half + s.pave + 0.1) });
    let at = (0..40).map(|k| mid + south * (church.y + 0.6 + k as f32 * 0.25)).find(|p| clear(*p)).unwrap_or(mid + south * (church.y + 4.0));
    let key = |k: usize| (k as u32 + 7).wrapping_mul(0x9e37_79b9) ^ year as u32;
    lots.push(Lot { build: Build::Worship, district: 0, street: near(&c, at), number: 1, at: at.into(), way, half: church.into(), yard: church.into(), storeys: 1, high: 11.0, year: 1748, key: key(0) });
    let cut = ((church.y * 2.0 + 1.6) / deep).min(0.7);
    c.areas.push(Area { ground: Ground::Square, name: c.streets[near(&c, mid) as usize].name, edge: cell(&c, 2, 1, cut).map(|p| p.into()).into() });
    if age > 0 {
        c.areas.push(Area { ground: Ground::Park, name: rows[1], edge: cell(&c, 1, 1, 0.0).map(|p| p.into()).into() });
    }
    let kept: Vec<Vec<Vec2>> = [cell(&c, 2, 1, 0.0)].iter().chain(if age > 0 { Some(cell(&c, 1, 1, 0.0)) } else { None }.iter()).map(|q| q.to_vec()).collect();
    let in_kept = |p: Vec2| kept.iter().any(|q| (0..4).all(|k| (q[(k + 1) % 4] - q[k]).perp_dot(p - q[k]) > 0.0));
    // rows of houses
    let mut single = [false; 6];
    for k in 0..c.streets.len() {
        let s = &c.streets[k];
        let long: f32 = s.line.windows(2).map(|w| v2(w[0]).distance(v2(w[1]))).sum();
        for x in [1.0f32, -1.0] {
            let mut t = 2.0;
            while t < long - 4.0 {
                use Build::*;
                let main = s.class == Class::Avenue;
                let r = d.next();
                let once = |k: usize, b: Build| (!single[k]).then_some(b);
                let build = match (age, s.class) {
                    (_, Class::Avenue) if t > long * 0.2 && r > 0.72 => once(0, Hotel).or(once(1, Civic)).unwrap_or(Mixed),
                    (0, Class::Avenue) => if r < 0.55 { Mixed } else if r < 0.8 { Shop } else { Terrace },
                    (0, _) if r > 0.94 => once(2, School).unwrap_or(Works),
                    (0, _) => if r < 0.60 { Terrace } else if r < 0.78 { Works } else if r < 0.90 { Shop } else { Mixed },
                    (1, Class::Avenue) => if r < 0.75 { Mixed } else if r < 0.84 { Office } else { Flats },
                    (1, _) if r > 0.94 => once(2, School).unwrap_or(Works),
                    (1, _) => if r < 0.42 { Terrace } else if r < 0.66 { Flats } else if r < 0.86 { Mixed } else if r < 0.94 { Works } else { Shop },
                    (_, Class::Avenue) => if r < 0.45 { Mixed } else if r < 0.72 { Office } else if r < 0.80 { once(3, Leisure).unwrap_or(Shop) } else { Flats },
                    (_, _) => if r < 0.30 { Terrace } else if r < 0.60 { Flats } else if r < 0.80 { Mixed } else if r < 0.86 { Shop } else if r < 0.94 { Works } else { once(4, School).unwrap_or(Villa) },
                };
                // of which years: what stands today is what was not pulled down
                let q = d.next();
                let built = match (age, build) {
                    (0, _) => 1727 + (q * 72.0) as u16,
                    (1, _) if d.next() < 0.3 => 1735 + (q * 105.0) as u16,
                    (1, _) => 1852 + (q * 47.0) as u16,
                    (_, Leisure) => 1934,
                    (_, Terrace) => 1865 + (q * 70.0) as u16,
                    (_, Mixed) if d.next() < 0.2 => 1750 + (q * 90.0) as u16,
                    (_, Mixed) => 1870 + (q * 88.0) as u16,
                    _ => 1924 + (q * 35.0) as u16,
                };
                let old = built < 1850;
                let (w, deep, storeys, high) = match build {
                    Mixed if old => (d.of(8.0, 11.0), d.of(10.5, 12.5), 3.0 + d.next() * 1.4, 3.0),
                    Mixed => (d.of(13.0, 20.0), d.of(11.5, 14.0), 4.0 + d.next() * 1.9, 3.3),
                    Shop if old => (d.of(7.0, 9.5), d.of(9.0, 10.5), 2.0, 3.2),
                    Shop => (d.of(8.0, 14.0), d.of(9.0, 13.0), 1.0 + d.next() * 1.9, 3.8),
                    Terrace if old => (d.of(5.8, 9.5), d.of(7.6, 9.5), 2.0 + (d.next() < 0.2) as u8 as f32, 2.7),
                    Terrace => (d.of(5.2, 6.4), d.of(8.6, 10.0), 2.0 + (d.next() < 0.6) as u8 as f32, 2.9),
                    Works if old => (d.of(11.0, 17.0), d.of(9.0, 12.0), if d.next() < 0.12 { 4.0 } else { 1.0 }, 4.3),
                    Works => (d.of(16.0, 26.0), d.of(13.0, 17.0), 1.0 + (d.next() < 0.3) as u8 as f32 * 2.0, 4.4),
                    Flats if built > 1945 => (d.of(24.0, 40.0), 12.0, 6.0 + d.next() * 4.0, 2.9),
                    Flats => (d.of(15.0, 21.0), 13.0, 4.0 + d.next() * 1.9, 3.2),
                    Office => (d.of(18.0, 28.0), 15.0, if built > 1945 { 8.0 + d.next() * 5.0 } else { 6.0 }, 3.7),
                    Villa => (11.0, 9.5, 2.0, 3.0),
                    School => (34.0, 13.0, 2.0, 4.0),
                    Hotel => (20.0, 14.0, if old { 3.0 } else { 5.0 }, 3.2),
                    Civic => (20.0, 14.0, 3.0, 4.2),
                    Leisure => (28.0, 24.0, 2.0, 6.0),
                    _ => (14.0, 12.0, 2.0, 3.4),
                };
                let back = match build { Terrace | Works | Flats if !main => 0.4, School | Villa => 4.0, _ => 0.0 };
                // it fits where it stands on no street and in no other house
                let fits = |w: f32| -> Option<Lot> {
                    let mut left = t + w * 0.5;
                    let mut e = 0;
                    while e + 2 < s.line.len() && left > v2(s.line[e]).distance(v2(s.line[e + 1])) {
                        left -= v2(s.line[e]).distance(v2(s.line[e + 1]));
                        e += 1;
                    }
                    let (a, b) = (v2(s.line[e]), v2(s.line[e + 1]));
                    let u = (b - a).normalize();
                    let out = u.perp() * x;
                    let at = a + u * left + out * (s.half + s.pave + 0.02 + back + deep * 0.5);
                    let l = Lot { build, district: 0, street: k as u32, number: 0, at: at.into(), way: out.x.atan2(-out.y), half: (w * 0.5, deep * 0.5), yard: (w * 0.5, deep * 0.5 + back), storeys: storeys as u8, high, year: built, key: key(lots.len()) };
                    let ground = Lot { half: l.yard, ..l.clone() };
                    let edge = ground.corners();
                    let free = (0..4).all(|k| {
                        let (p, q) = (v2(edge[k]), v2(edge[(k + 1) % 4]));
                        let n = (p.distance(q) * 1.0).ceil();
                        (0..=n as u32).all(|i| { let r = p.lerp(q, i as f32 / n); !in_kept(r) && c.streets.iter().all(|s| away(r, &s.line) > s.half + s.pave) })
                    });
                    (free && !lots.iter().any(|o| meet(&ground, &Lot { half: o.yard, ..o.clone() }))).then_some(l)
                };
                let Some(l) = fits(w).or_else(|| fits(w * 0.72)) else { t += 0.7; continue };
                t += l.half.0 * 2.0 + if d.next() < 0.10 && !main { d.of(1.0, 3.5) } else { 0.02 };
                single = [Hotel, Civic, School, Leisure, School, Station].iter().zip(single).map(|(b, s)| s || *b == l.build).collect::<Vec<_>>().try_into().unwrap();
                lots.push(l);
            }
        }
    }
    // numbers, homes and shops
    for (k, l) in lots.iter_mut().enumerate() {
        l.number = k as u16 + 1;
        let homes = matches!(l.build, Build::Flats | Build::Mixed | Build::Terrace | Build::Villa);
        let one = matches!(l.build, Build::Terrace | Build::Villa | Build::Works | Build::Worship | Build::Leisure);
        for storey in 0..if one { 1 } else { l.storeys } {
            let shop = !homes || l.build == Build::Mixed && storey == 0;
            let of = if one { 1 } else if l.half.0 > 9.0 { 4 } else { 2 };
            c.units.extend((0..of).map(|slot| { let n = k as u32 * 256 + storey as u32 * 8 + slot as u32; Unit { lot: k as u32, storey, slot, of, home: if shop { NONE } else { n }, firm: if shop { n } else { NONE } } }));
        }
    }
    c.lots = lots;
    c
}

// ---- from where to look at it: from, how high, what at, how high that is, how wide the picture is in degrees
pub const SPOTS: [&str; 7] = ["street", "lane", "square", "shop", "house", "work", "above"];
pub type Spot = ((f32, f32), f32, (f32, f32), f32, f32);
pub fn spot(c: &City, view: &str) -> Spot {
    // round the oldest houses it is most itself
    let old: Vec<Vec2> = { let first = c.lots.iter().map(|l| l.year).min().unwrap_or(0) + 60; c.lots.iter().filter(|l| l.year < first).map(|l| v2(l.at)).collect() };
    let mid = old.iter().sum::<Vec2>() / old.len().max(1) as f32;
    let free = |p: Vec2| !c.lots.iter().any(|l| inside(l, p, 0.4));
    let clear = |a: Vec2, b: Vec2| (0..=40).all(|i| free(a.lerp(b, i as f32 / 41.0)));
    // along a street, from one of its pavements
    let along = |ok: &dyn Fn(&Street) -> bool, x: f32| {
        let best = c.streets.iter().filter(|s| ok(s)).max_by(|a, b| {
            let v = |s: &Street| { let (a, b) = (v2(s.line[0]), v2(s.line[s.line.len() - 1])); a.distance(b).min(110.0) - 0.45 * ((a + b) * 0.5).distance(mid) };
            v(a).total_cmp(&v(b))
        })?;
        let (a, b) = (v2(best.line[0]), v2(best.line[best.line.len() - 1]));
        let (u, a1) = ((b - a).normalize(), v2(best.line[1]));
        let u0 = (a1 - a).normalize();
        let from = a + u0 * 9.0 + u0.perp() * (x * (best.half + best.pave * 0.55));
        Some((from.into(), 1.65, (a + u * a.distance(b) * 0.9 - u.perp() * x * best.half * 0.2).into(), 3.0, 64.0))
    };
    // a house from the other side of its street, a little from the side
    let before = |ok: &dyn Fn(&Lot) -> bool, off: f32, up: f32| {
        let mut l: Vec<&Lot> = c.lots.iter().filter(|l| ok(l)).collect();
        l.sort_by(|a, b| v2(a.at).distance(mid).total_cmp(&v2(b.at).distance(mid)));
        l.iter().find_map(|l| {
            let f = v2(l.front());
            let out = (f - v2(l.at)).normalize();
            [0.55f32, -0.55, 0.25, -0.25, 0.9, -0.9].iter().map(|t| f + (out + out.perp() * *t).normalize() * off).find(|p| clear(*p, f + out * 0.6)).map(|p| (p.into(), 1.65, f.into(), up, 66.0))
        })
    };
    let over = ((mid + Vec2::new(-70.0, 84.0)).into(), 54.0, (mid + Vec2::new(8.0, -10.0)).into(), 0.0, 50.0);
    match view {
        "street" => along(&|s| matches!(s.class, Class::Avenue | Class::Street) && s.pave > 1.0, 1.0),
        "lane" => along(&|s| s.class == Class::Lane, -1.0),
        "square" => before(&|l| l.build == Build::Worship, 34.0, 7.0).or_else(|| before(&|l| l.build == Build::Civic, 26.0, 6.0)),
        "shop" => before(&|l| matches!(l.build, Build::Shop | Build::Mixed), 8.5, 2.8),
        "house" => before(&|l| l.build == Build::Terrace, 7.0, 2.6),
        "work" => before(&|l| l.build == Build::Works, 12.0, 3.0),
        _ => None,
    }.unwrap_or(over)
}

#[cfg(test)]
mod tests {
    use super::*;
    // nothing stands in anything else, and there is a town at all, with its church, its shops and a place to look at each from
    #[test]
    fn made_up_towns_fit_together() {
        for year in [1800, 1900, 1960] {
            let c = town_of(year);
            assert_eq!(c.faults(), Vec::<String>::new(), "{year}");
            let count = |b: Build| c.lots.iter().filter(|l| l.build == b).count();
            println!("{year}: {} buildings, {} streets, {} homes and shops: {:?}", c.lots.len(), c.streets.len(), c.units.len(), Build::ALL.iter().map(|b| (*b, count(*b))).filter(|b| b.1 > 0).collect::<Vec<_>>());
            assert!(c.lots.len() > 100 && count(Build::Terrace) > 10 && count(Build::Worship) == 1 && count(Build::Mixed) + count(Build::Shop) > 20);
            assert!(c.lots.iter().all(|l| l.year <= year));
            for v in SPOTS {
                let s = spot(&c, v);
                assert!(v == "above" || s.1 < 2.0 && !c.lots.iter().any(|l| inside(l, v2(s.0), 0.2)), "{year}: no place to look at the {v} from");
            }
            // every front door looks at a street
            for (k, l) in c.lots.iter().enumerate().filter(|l| l.1.build != Build::Worship) {
                let s = &c.streets[l.street as usize];
                assert!(away(v2(l.front()), &s.line) < away(v2(l.at), &s.line), "{year}: building {k} has its back to the street");
            }
        }
    }
}
