// The traffic and those who play in one town, without a picture
use super::*;
use crate::cars::Struck;
use crate::drive::{Road, Under};
use crate::steer::{AtWheel, Hands};
use glam::DVec2;

const DT: f32 = 1.0 / 60.0;
// the small city, and if there are any the real plans of those years
fn cities(years: std::ops::Range<u16>) -> Vec<City> {
    let mut c = City::sample();
    c.year = years.start;
    let mut o = vec![c];
    if let Ok(dir) = std::env::var("CITIES") {
        let mut l: Vec<City> = std::fs::read_dir(dir).unwrap().flatten().filter_map(|e| City::read(&e.path()).ok()).filter(|c| years.contains(&c.year)).collect();
        l.sort_by_key(|c| c.lots.len());
        o.extend(l.pop());
    }
    o
}
fn middle(c: &City) -> Vec2 {
    let mid = c.nodes.iter().map(|n| Vec2::from(n.at)).sum::<Vec2>() / c.nodes.len() as f32;
    // before the door of a house there
    let l = c.lots.iter().min_by(|a, b| Vec2::from(a.at).distance(mid).total_cmp(&Vec2::from(b.at).distance(mid))).unwrap();
    l.front().into()
}
struct Play {
    r: Roads,
    f: Fleet,
    clock: f64,
}
impl Play {
    fn new(c: &City, hour: f64) -> Play {
        let mut p = Play { r: Roads::new(c.clone(), 7, 24.0 + hour, middle(c)), f: Fleet::default(), clock: 24.0 + hour };
        p.go(&[middle(c)], &[], &[], DT);
        p
    }
    fn go(&mut self, eyes: &[Vec2], held: &[(u32, Vec2)], people: &[(u32, Vec2, f32)], secs: f32) -> Vec<Hit> {
        let setts = |_: DVec2| Under { y: 0.0, what: Road::Setts };
        let mut hits = vec![];
        for _ in 0..(secs / DT).round() as usize {
            self.clock += DT as f64 / HOUR as f64;
            hits.extend(self.r.step(&mut self.f, &Moves { eyes, held, people, floor: &|_| 0.0, round: &Around { ground: &setts, wet: 0.0, frost: false }, stands: &|_, _| vec![] }, self.clock, DT));
        }
        hits
    }
    // by how much one of them lies in any other
    fn deep(&self, id: u32) -> f32 {
        let s = *self.f.find(id).unwrap();
        self.f.near(flat(s.at), 12.0).filter(|o| o.id != id).flat_map(|o| fleet::boxes(o).collect::<Vec<_>>()).flat_map(|b| fleet::boxes(&s).filter_map(move |a| cars::overlap(b.at - a.at, a.way, a.half, b.way, b.half))).map(|o| o.1).fold(0.0, f32::max)
    }
}

// the time of the first game: a cart stands before the door and nothing stands in it. One takes it and leaves it at the kerb, or in the road
#[test]
fn one_before_the_door() {
    for c in cities(1890..1901) {
        let mut p = Play::new(&c, 9.0);
        let door = middle(&c);
        let s = *p.f.find(FAMILY).expect("no cart");
        println!("{} vehicles; the cart stands {:.0} m from the door, {} are to be seen", p.r.many(), flat(s.at).distance(door), p.f.seen().count());
        assert!(s.make == Make::Cart && flat(s.at).distance(door) < 120.0 && p.deep(FAMILY) == 0.0);
        assert!(p.r.open(FAMILY) == Some(true) && p.f.get(FAMILY).is_none());
        // on, and down again where it stood
        assert_eq!(p.r.takes(&mut p.f, FAMILY).unwrap().at, s.at);
        assert!(p.f.get(FAMILY).is_some() && p.r.open(FAMILY).is_none());
        p.go(&[door], &[(FAMILY, Vec2::ZERO)], &[], 1.0);
        p.r.leaves(&mut p.f, FAMILY);
        assert!(p.f.get(FAMILY).is_none(), "the traffic has not got it back");
        p.go(&[door], &[], &[], 1.0);
        assert!(p.f.find(FAMILY).unwrap().at.distance(s.at) < 0.01);
        // left across a lane, and nobody looks any more: it is not there for ever
        p.r.takes(&mut p.f, FAMILY).unwrap();
        let (l, _) = (0..p.r.x.net.lanes.len() as u32).map(|l| (l, Vec2::from(p.r.x.net.lane_at(l, p.r.x.net.lanes[l as usize].long * 0.5).0).distance(door))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        let (q, d) = p.r.x.net.lane_at(l, p.r.x.net.lanes[l as usize].long * 0.5);
        p.f.put(Shown { at: Vec3::new(q.0, 0.0, q.1), turn: cars::towards(left(Vec2::from(d) + Vec2::from(d).perp() * 0.3)), ..s });
        p.r.leaves(&mut p.f, FAMILY);
        p.go(&[door], &[], &[], 20.0);
        assert!(p.f.get(FAMILY).is_some_and(|s| flat(s.at) == Vec2::from(q)), "it is gone while somebody looks");
        p.go(&[door + Vec2::new(UNSEEN + 80.0, 0.0)], &[], &[], 3.0);
        assert!(p.f.get(FAMILY).is_none() && p.r.open(FAMILY) == Some(true), "nobody has put it to the kerb");
    }
}
// on through the town in the morning, among all others, by the rules of the reins alone: 10 minutes, and nothing drives into the cart nor the cart into anything
#[test]
fn through_the_town() {
    for c in cities(1890..1901) {
        let mut p = Play::new(&c, 8.0);
        let mut w = AtWheel::new(&p.r.takes(&mut p.f, FAMILY).unwrap(), true, c.year as i16).unwrap();
        let net = p.r.x.net.clone();
        let net = &*net;
        let setts = |_: DVec2| Under { y: 0.0, what: Road::Setts };
        let round = Around { ground: &setts, wet: 0.0, frost: false };
        let at = |w: &AtWheel| flat(w.shown().at);
        // which lane, and always the first turn there is out of it
        let mut l = p.r.lane(at(&w), Some(w.shown().way()), 15.0).or(p.r.lane(at(&w), None, 15.0)).unwrap();
        let mut next: Option<u32> = None;
        let (mut gone, mut was, mut hits, mut waits, mut met, mut deep) = (0.0f32, at(&w), vec![], 0.0f32, std::collections::HashSet::new(), 0.0f32);
        let mut gas = 0.0;
        for k in 0..(600.0 / DT) as usize {
            let s = w.shown();
            let me = at(&w);
            // where to: a point ahead on the lane, or on the turn behind it
            let on = net.lane_by(l, me.into());
            let long = net.lanes[l as usize].long;
            let turn = *next.get_or_insert_with(|| {
                let out = |l: u32| (0..net.turns.len() as u32).filter(move |t| net.turns[*t as usize].from == l && net.turns[*t as usize].way != worldsim::lanes::Way::Back);
                let on = |t: u32| net.turns[t as usize].to;
                // (not into a street that ends)
                out(l).find(|t| out(on(*t)).any(|t| out(on(t)).next().is_some())).or(out(l).next()).unwrap_or(u32::MAX)
            });
            if turn == u32::MAX { break }
            let to = net.turns[turn as usize].to;
            let (mut goal, far) = (Vec2::from(net.lane_at(l, (on + 6.0).min(long)).0), on + 6.0 - long);
            if far > 0.0 {
                let t = &net.turns[turn as usize];
                let on = net.turn_by(turn, me.into()).max(0.0);
                goal = if on + 6.0 < t.long { net.turn_at(turn, (on + 6.0).max(far.min(6.0))).0 } else { net.lane_at(to, on + 6.0 - t.long).0 }.into();
                if on > t.long - 1.0 || Vec2::from(net.lane_at(to, 0.0).0).distance(me) < 2.0 { (l, next) = (to, None) }
            }
            let ahead = s.way();
            let d = goal - me;
            let wheel = (d.dot(-left(ahead)) / d.length().max(1.0) * 1.6).clamp(-1.0, 1.0);
            // what is in front of it, on its own height or about to be
            let reach = 4.0 + w.speed() * 1.5;
            let nose = me + ahead * (s.make.sort().size.z * 0.5 + reach * 0.5);
            let stop = p.f.near(me, 30.0).filter(|o| o.id != FAMILY && p.r.open(o.id).is_none()).any(|o| fleet::boxes(o).any(|b| cars::overlap(b.at - nose, left(ahead), Vec2::new(1.0, reach * 0.5), b.way, b.half).is_some()));
            // (one press for each gait)
            let want = if stop { 0.0 } else { 1.5 };
            gas = if gas == 0.0 && w.speed() < want * 0.5 && k % 30 == 0 { 1.0 } else { 0.0 };
            let hands = Hands { wheel, gas, hand: stop };
            let (f, r) = (&mut p.f, &mut p.r);
            f.take(FAMILY);
            for h in w.step(&hands, &round, &|q, r| f.near(q, r + 6.0).flat_map(|s| fleet::boxes(s).map(|b| steer::block(&b, s))).collect(), DT) {
                if h.speed > 0.3 { hits.push((k as f32 * DT, h)) }
                r.struck(f, &h, w.make().sort().kg);
            }
            f.put(w.shown());
            let v = w.vel();
            p.go(&[me], &[(FAMILY, Vec2::new(v.x, v.z))], &[], DT);
            deep = deep.max(p.deep(FAMILY));
            met.extend(p.f.near(me, 15.0).filter(|o| o.speed.abs() > 0.5 && o.id != FAMILY).map(|o| o.id));
            gone += at(&w).distance(was);
            was = at(&w);
            if w.speed() < 0.1 { waits += DT }
        }
        println!("{} {}: {gone:.0} m in 10 minutes, {waits:.0} s of them it stood; {} others went by close; run into {} times {:?}, at most {deep:.2} m in one another", c.year, p.r.many(), met.len(), hits.len(), hits.iter().take(4).map(|h| (h.0, h.1.speed, h.1.what)).collect::<Vec<_>>());
        assert!(gone > 300.0 && hits.len() < 3 && deep < 0.25);
    }
}
// Run into at 30 km/h: it is thrown aside, and somebody drives it home within two minutes. A cart too, and a bicycle lies in the road
#[test]
fn what_is_hit_comes_back() {
    for (c, year) in cities(1890..1901).into_iter().map(|c| (c, 1900)).chain(cities(2026..2027).into_iter().map(|c| (c, 2026))) {
        let mut p = Play::new(&c, 8.5);
        let eye = middle(&c);
        p.go(&[eye], &[], &[], 20.0);
        let (mut back, mut still, mut most, mut had) = (0, 0, 0.0f32, vec![]);
        for k in 0..12 {
            let Some(s) = p.f.seen().filter(|s| s.speed > 1.0 && !had.contains(&s.id)).min_by(|a, b| flat(a.at).distance(eye).total_cmp(&flat(b.at).distance(eye))).copied() else { break };
            had.push(s.id);
            // (from behind, from the side, from the front)
            let way = [s.way(), left(s.way()), -s.way()][k % 3];
            let half = s.make.sort().size * 0.5;
            let at = s.at - Vec3::new(way.x, 0.0, way.y) * if k % 3 == 1 { half.x } else { half.z } + Vec3::new(0.0, 0.6, 0.0);
            p.r.struck(&mut p.f, &Hit { vehicle: 1, what: Struck::Vehicle(s.id), speed: 8.3, at, way, broke: false }, 1300.0);
            let is = p.f.get(s.id).copied().expect("the traffic still has it");
            let mut secs = 0.0;
            while p.f.get(s.id).is_some() && secs < 120.0 {
                p.go(&[eye], &[], &[], 0.5);
                secs += 0.5;
                if let Some(n) = p.f.get(s.id) { most = most.max(n.at.distance(is.at)) }
            }
            if k < 6 { println!("  {} at {:.1} m/s: hurt {:.2?}, {secs:.0} s, {}", s.make.sort().name, s.speed, p.f.find(s.id).map(|s| s.hurt.sides), p.f.get(s.id).is_none()) }
            match p.f.get(s.id) {
                None => back += 1,
                Some(n) => { assert!(n.speed.abs() < 0.2, "{n:?}"); still += 1 }
            }
            if s.make == Make::Bicycle {
                assert!(p.f.get(s.id).is_some_and(|n| (n.turn * Vec3::Y).y < 0.3), "it still rides");
            }
        }
        println!("{year} {}: {} run into, {back} are on their way again, {still} stand there, at most {most:.1} m away", p.r.many(), back + still);
        assert!(back * 2 >= had.len() && most < 80.0);
    }
}
// somebody steps out before a cart: it stops
#[test]
fn they_stop_for_whoever_stands_there() {
    let c = cities(1900..1901).pop().unwrap();
    let mut p = Play::new(&c, 8.5);
    let eye = middle(&c);
    p.go(&[eye], &[], &[], 5.0);
    let s = *p.f.seen().filter(|s| s.speed > 1.5 && s.make.drawn_by_horses()).min_by(|a, b| flat(a.at).distance(eye).total_cmp(&flat(b.at).distance(eye))).expect("nobody is on the road");
    let there = flat(s.at) + s.way() * 14.0;
    let hits = p.go(&[eye], &[], &[(5, there, 0.0)], 20.0);
    let d = flat(p.f.find(s.id).unwrap().at).distance(there);
    println!("14 m before a {}: it stands {d:.1} m away, {} hits", s.make.sort().name, hits.len());
    assert!(hits.is_empty() && d > 1.5);
}
