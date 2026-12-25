// What changes in a city that stands already. Ground in the middle becomes dear: the low house of 1790 goes for the shops and flats of 1890, and
// those for the desks of 1975. And what belongs to nobody in particular: churches, the station, a market hall, places to leave a car.
use super::build::*;
use super::grown::*;
use super::net::*;
use super::Zone;
use crate::beasts::Dice;
use crate::people::{Land, FIRST};

// something is to stand there, and what has to go for it
pub struct Plan { pub site: Site, pub form: u8, pub wide: P, pub storeys: u8, pub gone: Vec<u32>, pub why: Why }

impl Town {
    // What would be pulled down and built this year. `rich`: how well the city does, 1 in its best times
    pub fn plans(&self, land: &Land, year: i32, rich: f32) -> Vec<Plan> {
        let ad = year + FIRST - 1;
        let mut d = self.dice_of(0x900, year);
        let mut o: Vec<Plan> = vec![];
        let mut add = |t: &Town, form: u8, why: Why, d: &mut Dice| {
            if let Some((site, wide, storeys, gone)) = t.makes_way(land, form, year, d) {
                if !gone.is_empty() && !o.iter().any(|p: &Plan| p.site.piece == site.piece) {
                    o.push(Plan { site, form, wide, storeys, gone, why });
                }
            }
        };
        // whoever looks for desks looks in the middle first
        let (all, free) = self.empty_desks();
        let wanted = all * 0.09 + if ad < 1955 { 400.0 } else { 2_200.0 };
        if ad >= 1872 && free < wanted {
            let form = match ad { ..=1954 => OFFICE, 1955..=1967 => OFFICES, _ => if d.f() < 0.72 { TOWER } else { OFFICES } };
            for _ in 0..1 + (all / 90_000.0) as usize {
                add(self, form, Why::Offices, &mut d);
            }
        }
        // and where flats bring more than a cottage does
        let old = self.standing().filter(|h| h.1.storeys < 4 && matches!(h.1.form, COTTAGE | TOWN | ROW | SHOP | WORKSHOP) && long(h.1.at) < 1000.0).count() as f32;
        let pace = if ad < 1845 { 0.0 } else if ad < 1915 { 0.011 } else if ad < 1946 { 0.004 } else if ad < 1980 { 0.012 } else { 0.006 };
        let many = old * pace * rich.clamp(0.3, 1.2) * (1.5 - self.spare / 0.06).clamp(0.0, 1.0) / 2.0;
        for _ in 0..(many + d.f()) as usize {
            let form = match ad { ..=1945 => CORNER, 1946..=1978 => if d.f() < 0.5 { CORNER } else { STORE }, _ => MODERN_SHOPS };
            add(self, form, if d.f() < 0.3 { Why::Worn } else { Why::Denser }, &mut d);
        }
        let parks = self.standing().filter(|h| h.1.form == CAR_PARK).count();
        if ad >= 1961 && parks < 1 + self.houses.len() / 1400 && d.f() < 0.4 {
            add(self, CAR_PARK, Why::Lasting, &mut d);
        }
        o
    }
    // has anything gone up since on the ground this is to stand on
    pub fn built_on(&self, p: &Plan, day: i32) -> bool {
        let z = size(p.form, day / 365 + FIRST);
        let g = Rect { at: p.site.at, u: p.site.u, half: (p.wide.0 * 0.5 + z.side * 0.5, p.wide.1 * 0.5 + z.front) };
        self.pieces[p.site.piece].houses.iter().map(|h| &self.houses[*h as usize]).any(|h| h.from == day && h.ground().meets(&g, 0.0))
    }
    pub fn replace(&mut self, p: &Plan, day: i32) -> u32 {
        let ad = day / 365 + FIRST;
        p.gone.iter().for_each(|h| self.pulled_down(*h, day));
        let z = size(p.form, ad);
        let n = self.stand(&p.site, p.form, &z, p.wide, z.side * 0.5, p.storeys, day, p.why);
        // what the largest of them was
        let f = |h: u32| { let h = &self.houses[h as usize]; h.half.0 * h.half.1 * h.storeys as f32 };
        self.houses[n as usize].after = p.gone.iter().copied().max_by(|a, b| f(*a).total_cmp(&f(*b)).then(b.cmp(a))).unwrap_or(NONE);
        n
    }
    // What a city of that size has
    pub fn for_all(&mut self, land: &Land, day: i32, year: i32, pop: usize) -> Vec<u32> {
        let ad = year + FIRST - 1;
        let mut has = [0usize; FORMS];
        self.standing().for_each(|h| has[h.1.form as usize] += 1);
        let mut o = vec![];
        let mut need = |form: u8, n: usize| if has[form as usize] < n { o.push(form) };
        need(CHURCH, if pop < 150 { 0 } else if ad < 1965 { 1 + pop / 3_800 } else { 0 });
        need(MARKET, (ad >= 1866 && pop > 5_000) as usize);
        need(LEISURE, if ad < 1911 { 0 } else { pop / 5_200 });
        o.into_iter().flat_map(|f| self.put_up(land, f, day, year, 0.0, Why::Lasting)).collect()
    }
    // Works and shops that nobody has wanted for years come down, and where that goes on for long the quarter becomes another one. A block nobody
    // ever built on is a green one day; and when the city is large enough it keeps fields near the middle as a park for everybody
    pub fn fades(&mut self, day: i32, year: i32, pop: usize) {
        let ad = year + FIRST - 1;
        let old = day - 9 * 365;
        let empty = |t: &Town, h: &House| h.rooms.iter().all(|r| { let r = &t.rooms[*r as usize]; r.who == NONE && r.free < old });
        let mut left = vec![(0.0f32, 0.0f32); self.quarters.len()];
        let mut down = vec![];
        for (i, h) in self.standing().filter(|h| matches!(h.1.form, WORKSHOP | MILL | WORKS | UNITS | STORAGE | SHOP)) {
            let l = &mut left[self.pieces[h.piece as usize].quarter as usize];
            let floor = h.half.0 * h.half.1;
            l.0 += floor;
            l.1 += h.rooms.iter().map(|r| &self.rooms[*r as usize]).filter(|r| r.who == NONE).map(|r| floor / h.storeys as f32 / r.of as f32).sum::<f32>();
            if h.from < day - 25 * 365 && empty(self, h) {
                down.push(i as u32);
            }
        }
        down.into_iter().for_each(|h| self.pulled_down(h, day));
        for q in 0..self.quarters.len() {
            let mut d = self.dice_of(0x9100 + q as u64, year);
            let (x, l) = (&self.quarters[q], left[q]);
            if ad >= 1971 && x.opened > 0 && x.opened < year - 45 && matches!(x.zone, Zone::Works | Zone::Harbour) && x.far < 1250.0 && l.1 > l.0 * 0.22 && d.f() < 0.12 {
                self.quarters[q].zone = Zone::Flats;
                self.pieces.iter_mut().filter(|p| p.quarter == q as u32).for_each(|p| p.full = 0);
            }
        }
        // land that was laid out for something nobody builds any more is for what they build now
        if year % 5 == 0 {
            let mut use_ = vec![(0, 0); self.quarters.len()];
            for p in self.pieces.iter().filter(|p| p.is == Use::Block && p.quarter != NONE) {
                let u = &mut use_[p.quarter as usize];
                *u = (u.0 + 1, u.1 + p.houses.is_empty() as u32);
            }
            for (q, (all, none)) in use_.into_iter().enumerate() {
                let x = &self.quarters[q];
                if none * 3 > all && x.opened > 0 && x.opened < year - 16 && !matches!(x.zone, Zone::Flats | Zone::Green) {
                    self.quarters[q].zone = Zone::Flats;
                    self.pieces.iter_mut().filter(|p| p.quarter == q as u32).for_each(|p| p.full = 0);
                }
            }
            let l: Vec<usize> = (0..self.pieces.len()).filter(|f| { let p = &self.pieces[*f]; p.is == Use::Block && p.houses.is_empty() && p.quarter != NONE && self.quarters[p.quarter as usize].opened > 0 && self.quarters[p.quarter as usize].opened < year - 45 && self.enclosed(*f) > 0.8 }).collect();
            for f in l {
                let q = self.pieces[f].quarter;
                if self.pieces.iter().any(|p| p.quarter == q && matches!(p.is, Use::Park | Use::Sport)) {
                    self.pieces[f].full = 0;
                } else {
                    self.pieces[f].is = Use::Park;
                }
            }
        }
        self.villages(year, pop);
        let has = self.quarters.iter().filter(|q| q.zone == Zone::Green && q.opened > 0).count();
        if ad >= 1846 && pop > 8_000 + has * 26_000 {
            // by the water, or where it is steep: nobody else wants to build there
            let s = |q: &Quarter| (q.by & 3 != 0) as u32 as f32 * 1.4 + q.tilt * 6.0 - (q.far - 650.0).abs() / 260.0 - (q.by & 12 != 0) as u32 as f32 * 1.5;
            let best = (0..self.quarters.len()).filter(|q| { let q = &self.quarters[*q]; q.opened == 0 && (380.0..1500.0).contains(&q.far) && q.near.iter().any(|n| self.quarters[*n as usize].opened > 0) }).max_by(|a, b| s(&self.quarters[*a]).total_cmp(&s(&self.quarters[*b])).then(b.cmp(a)));
            if let Some(q) = best {
                self.open_quarter(q, Zone::Green, year);
            }
        }
    }
    // The railway has come: a station where the tracks pass the old town, beside a road that leads in
    pub fn rail_comes(&mut self, land: &Land, day: i32, year: i32) -> Option<u32> {
        let ad = year + FIRST - 1;
        let mut l: Vec<(f32, usize, usize)> = vec![];
        for (f, r) in self.net.rings.iter().enumerate().filter(|f| matches!(self.pieces[f.0].is, Use::Field | Use::Block)) {
            for i in 0..r.len() {
                let (a, b) = (r[i], r[(i + 1) % r.len()]);
                if self.net.edge(a, b).way == Way::Rail {
                    let (p, q) = (self.net.at[a as usize], self.net.at[b as usize]);
                    let m = plus(p, sub(q, p), 0.5);
                    // on the side of the market
                    let v = { let u = unit(sub(q, p)); (-u.1, u.0) };
                    let road = self.net.next_to(a).iter().chain(self.net.next_to(b)).any(|j| [a, b].iter().any(|x| self.net.next_to(*x).contains(j) && self.net.edge(*x, *j).way == Way::Avenue));
                    l.push((long(m) / 100.0 + if dot(v, m) < 0.0 { 0.0 } else { 6.0 } + if road { 0.0 } else { 1.5 } - (off(p, q) / 40.0).min(2.5), f, i));
                }
            }
        }
        l.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, f, _) in l.into_iter().take(30) {
            let q = self.pieces[f].quarter;
            if q == NONE {
                continue;
            }
            if self.quarters[q as usize].opened == 0 {
                self.open_quarter(q as usize, Zone::Shops, year);
            }
            // (it was cut: the piece that has the tracks now)
            let l: Vec<usize> = (0..self.pieces.len()).filter(|g| self.pieces[*g].quarter == q && { let r = &self.net.rings[*g]; (0..r.len()).any(|i| self.net.edge(r[i], r[(i + 1) % r.len()]).way == Way::Rail) }).collect();
            for g in l {
                self.pieces[g].is = Use::Block;
                let z = size(STATION, ad);
                let mut d = self.dice_of(0x901, year);
                let o = self.put_in(land, g, STATION, &z, day, 0.0, Why::Lasting, &mut d, &[]);
                if let Some(h) = o.first() {
                    self.station = self.houses[*h as usize].at;
                    return Some(*h);
                }
            }
        }
        None
    }
    pub fn motorway_comes(&mut self, year: i32) {
        for (a, b) in self.net.all().into_iter().filter(|e| e.1.way == Way::Motorway).map(|e| e.0) {
            self.net.edge_mut(a, b).since = year;
        }
    }
    // a quick town by rough numbers, without the people: to look at the plan
    pub fn rough(land: &Land, at: P, seed: u32, until: i32) -> Town {
        let mut t = Town::found(land, at, seed, "Trial");
        t.fame = ["Alden", "Berg", "Corin", "Dahl", "Ebner", "Falk", "Grau", "Hahn", "Imre", "Jansen", "Keller", "Lorenz"].map(String::from).to_vec();
        let curve = [(1, 40.0), (50, 900.0), (100, 2300.0), (150, 7000.0), (200, 17000.0), (250, 36000.0), (300, 45500.0)];
        let mix: [[f32; 14]; 3] = [[8.0, 6.0, 0.0, 0.3, 1.0, 1.0, 0.0, 2.0, 1.0, 16.0, 6.0, 4.0, 5.0, 0.0], [9.0, 4.0, 2.0, 2.0, 5.0, 3.0, 2.0, 6.0, 3.0, 8.0, 6.0, 9.0, 5.0, 1.0], [12.0, 8.0, 6.0, 4.0, 7.0, 4.0, 4.0, 15.0, 3.0, 1.3, 2.0, 8.0, 5.0, 2.5]];
        use crate::people::trades as k;
        let kinds = [k::SHOP, k::INN, k::DOCTOR, k::HOSPITAL, k::TEACHER, k::HALL, k::CHEMIST, k::OFFICE, k::BAKER, k::WEAVER, k::SMITH, k::ENGINES, k::BUILDER, k::PLANT];
        let mut firms: Vec<(u32, usize, f32)> = vec![];
        let mut next = 0;
        for year in 1..=until {
            let ad = year + FIRST - 1;
            let day = (year - 1) * 365 + 100;
            let mut d = t.dice_of(0xaaa, year);
            let i = curve.partition_point(|c| c.0 <= year).clamp(1, curve.len() - 1);
            let (a, b) = (curve[i - 1], curve[i]);
            let pop: f32 = a.1 * (b.1 / a.1 as f32).powf((year - a.0) as f32 / (b.0 - a.0) as f32);
            if ad == 1848 { t.rail_comes(land, day, year); }
            if ad == 1968 { t.motorway_comes(year); }
            t.for_all(land, day, year, pop as usize);
            t.fades(day, year, pop as usize);
            let empty = { let (mut all, mut free) = (1.0, 0.0); for (_, h) in t.standing() { for r in &h.rooms { let r = &t.rooms[*r as usize]; if r.home { all += 1.0; free += (r.who == NONE) as u32 as f32; } } } (all, free) };
            t.spare = empty.1 / empty.0;
            for p in t.plans(land, year, 1.0) {
                let who: Vec<u32> = p.gone.iter().flat_map(|h| t.houses[*h as usize].rooms.iter()).map(|r| &t.rooms[*r as usize]).filter(|r| !r.home && r.who != NONE).map(|r| r.who).collect();
                who.iter().for_each(|f| t.moves_out(*f, day));
                firms.retain(|f| !who.contains(&f.0));
                t.replace(&p, day);
            }
            // homes
            let need = pop / (5.2 - 2.9 * (year as f32 / 300.0));
            let mut has = 0.0;
            let mut free: Vec<u32> = vec![];
            for (_, h) in t.standing() { for r in &h.rooms { let q = &t.rooms[*r as usize]; if q.home { if q.who == NONE { free.push(*r) } else { has += 1.0 } } } }
            let leave = need * 0.04;
            while has < need {
                if free.len() as f32 > leave {
                    let r = free.swap_remove(d.below(free.len()));
                    t.rooms[r as usize].who = 1;
                    has += 1.0;
                    continue;
                }
                let (rich, many) = (1.0 + d.f() * 4.0, 1 + d.below(5));
                let l = t.new_homes(land, day, year, pop as usize, rich, many, &mut d);
                if l.is_empty() { println!("{ad}: no room for anybody"); break; }
                for h in l { let new: Vec<u32> = t.houses[h as usize].rooms.iter().copied().filter(|k| { let r = &t.rooms[*k as usize]; r.home && r.who == NONE && !free.contains(k) }).collect(); free.extend(new); }
            }
            // work
            let k = (ad as f32 - 1827.0) / 100.0;
            let share = |j: usize| { let (a, b, f) = if k < 1.0 { (0, 1, k.max(0.0)) } else { (1, 2, k - 1.0) }; mix[a][j] + (mix[b][j] - mix[a][j]) * f.min(1.0) };
            let all: f32 = (0..14).map(share).sum::<f32>();
            firms.retain(|f| { let stay = d.f() > 0.022; if !stay { t.moves_out(f.0, day) } stay });
            for j in 0..14 {
                let want = pop * 0.42 * share(j) / all;
                let kind = kinds[j];
                let mut has: f32 = firms.iter().filter(|f| f.1 == kind).map(|f| f.2).sum();
                while has < want - 1.0 {
                    let mut one = |a: f32, b: f32| a * (b / a).powf(d.f() * d.f());
                    let staff = match kind { k::HOSPITAL => 160.0, k::TEACHER => 26.0, k::HALL => 60.0, k::PLANT => 70.0, k::OFFICE => one(3.0, if year > 200 { 380.0 } else { 40.0 }), k::SHOP => one(2.0, if year > 200 { 90.0 } else { 20.0 }), k::INN => one(3.0, 30.0), k::BAKER | k::CHEMIST | k::DOCTOR => one(2.0, 12.0), _ => one(3.0, 60.0 + year as f32) }.min(want - has + 2.0);
                    let study = kind == k::TEACHER && ad > 1880 && next % 9 == 0;
                    if t.moves_in(land, next, kind, study, staff, day, year).is_empty() && !t.firms.contains_key(&next) { println!("{ad}: no rooms for {kind} {staff}"); }
                    firms.push((next, kind, staff));
                    next += 1;
                    has += staff;
                }
            }
        }
        t
    }
    // where the main roads leave the land the city can grow on
    pub fn gates(&self) -> Vec<u32> {
        let l = self.net.all();
        let rim: std::collections::BTreeSet<u32> = l.iter().filter(|e| matches!(e.1.way, Way::Field | Way::Shore)).flat_map(|e| [e.0.0, e.0.1]).collect();
        let main: std::collections::BTreeSet<u32> = l.iter().filter(|e| e.1.way == Way::Avenue).flat_map(|e| [e.0.0, e.0.1]).collect();
        rim.into_iter().filter(|i| main.contains(i) && long(self.net.at[*i as usize]) > 600.0).collect()
    }
}
