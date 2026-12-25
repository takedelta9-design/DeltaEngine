// Vehicles that stand at the kerbs of a city nobody lives in: for tests and for single pictures. In the game the traffic says what stands where, for it
// knows whose it is.
use crate::cars::{self, Shown, Use};
use crate::stands::Dice;
use crate::streets::{self, along, right, Level, Plan};
use glam::{Vec2, Vec3};
use worldsim::city::City;
use worldsim::grid::hash;

// how many of the places at the kerb are taken in that year
fn full(year: i16) -> f32 {
    match year { ..1900 => 0.05, ..1920 => 0.07, ..1935 => 0.14, ..1950 => 0.22, ..1965 => 0.45, ..1985 => 0.70, _ => 0.80 }
}
pub fn parked(c: &City, p: &Plan, level: &Level) -> Vec<Shown> {
    let year = c.year as i16;
    let mut o: Vec<Shown> = vec![];
    let put = |o: &mut Vec<Shown>, d: &mut Dice, key: u32, what: Use, q: Vec2, y: f32, way: Vec2, room: Vec2| {
        let Some(k) = cars::some(year, what, hash(key ^ 0x3c7)) else { return };
        let size = k.make.sort().size;
        // (long ones find no place at the kerb)
        if size.z > room.y || size.x > room.x {
            return;
        }
        let turn = cars::towards(way) * glam::Quat::from_rotation_y(d.of(-0.018, 0.018));
        let mut s = Shown::new(key | 1, k.make, k.paint, Vec3::new(q.x, y, q.y), turn);
        s.worn = k.worn;
        s.steer = if d.next() < 0.2 && !k.make.drawn_by_horses() { d.of(-0.35, 0.35) } else { 0.0 };
        s.rolled = d.of(0.0, 3.0);
        o.push(s);
    };
    for (n, (s, l)) in c.streets.iter().zip(&p.laid).enumerate() {
        for x in [1.0f32, -1.0] {
            let mut d = Dice(hash(n as u32 * 2 + (x > 0.0) as u32) ^ 0x1ca5);
            if !s.parks {
                continue;
            }
            for i in 1..((l.to - l.from) / 5.9) as usize {
                let v = l.from + i as f32 * 5.9;
                let key = hash(hash((n * 2 + (x > 0.0) as usize) as u32 ^ 0x77) ^ i as u32);
                if v < l.stop(0) + 4.0 + 2.9 || v > l.stop(1) - 4.0 - 2.9 || d.next() > full(year) {
                    continue;
                }
                let (p, way, _) = along(s, v + d.of(-0.32, 0.32));
                let what = match d.next() { t if t < 0.06 => Use::Hire, t if t < if year < 1960 { 0.65 } else { 0.18 } => Use::Trade, _ => Use::Home };
                // the wheels stand a hand's breadth from the kerb
                let half = cars::some(year, what, hash(key ^ 0x3c7)).map_or(0.9, |k| k.make.sort().size.x * 0.5);
                let u = s.half - 0.16 - half - d.of(0.0, 0.16);
                let q = p + right(way) * (u * x);
                let crown = streets::crown(s.half) * (1.0 - (u / s.half) * (u / s.half));
                put(&mut o, &mut d, key, what, q, crown + level.at(q), way * x, Vec2::new(2.3, 5.8));
            }
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cars::Make;
    use crate::fleet::{boxes, Fleet};
    #[test]
    fn a_city_without_people_has_room_for_its_cars() {
        let p = |c: &City| { let l = Level::flat(); parked(c, &streets::plan(c, &l), &l) };
        let mut c = City::sample();
        for year in [1890u16, 1905, 1930, 1960, 1985, 2026] {
            c.year = year;
            let l = p(&c);
            let mut kinds: std::collections::BTreeMap<Make, usize> = Default::default();
            l.iter().for_each(|s| *kinds.entry(s.make).or_default() += 1);
            println!("{year}: {} stand there: {kinds:?}", l.len());
            let f = Fleet::new(l.clone());
            assert_eq!(f.all.len(), l.len(), "two with one number");
            for s in &l {
                for b in boxes(s) {
                    for o in f.near(b.at, 8.0).filter(|o| o.id != s.id) {
                        for a in boxes(o) {
                            let turn = |v: Vec2| Vec2::new(v.dot(b.way), v.dot(b.way.perp()));
                            assert!(cars::overlap(turn(a.at - b.at), Vec2::X, b.half - 0.03, turn(a.way), a.half - 0.03).is_none(), "{:?} and {:?} stand in one another at {}", s.make, o.make, s.at);
                        }
                    }
                }
            }
        }
    }
}
