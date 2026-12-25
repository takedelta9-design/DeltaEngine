// The city as everybody who works on it sees it: streets, crossings, buildings, flats, parks. The world maker writes it (city.bin), the game reads
// it. This is the one agreement between them (docs/MODERN_CITY_PLAN.md): whoever changes it raises MAGIC and says so in the pull request.
//   Metres from the middle of the world, x to the east, z to the south, as in people.bin. Heights are not in here: the land has them.
//   `City::sample` is a small made-up city to work with before there is a real one. `faults` says what does not fit together: nothing may.
use std::io;
use std::path::Path;

pub mod build;
pub mod draw;
pub mod grown;
pub mod lay;
pub mod net;
pub mod quarter;
pub mod renew;
pub mod rooms;
pub mod show;

pub const MAGIC: u32 = 0x4349_5401;
pub const NONE: u32 = u32::MAX;
pub type P = (f32, f32);

macro_rules! kinds {
    ($(#[$m:meta])* $name:ident { $($k:ident),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
        #[repr(u8)]
        pub enum $name { $($k),+ }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$k),+];
            fn read(w: u32) -> io::Result<$name> {
                Self::ALL.get(w as usize).copied().ok_or_else(|| bad(concat!("no such ", stringify!($name))))
            }
        }
    };
}
kinds!(
    /// what a part of the city is mostly for
    Zone { Core, Offices, Shops, OldTown, Flats, Terraces, Villas, Works, Harbour, Campus, Green }
);
kinds!(
    /// Motorway: no pavement, no crossings on the level. Lane: narrow, one car wide. Footway: nobody drives
    Class { Motorway, Avenue, Street, Lane, Footway }
);
kinds!(
    /// Mixed: flats over shops. Works: factories. Storage: warehouses. Leisure: cinema, gym, stadium. Civic: town hall, police, court, library
    Build { Tower, Office, Flats, Mixed, Terrace, Villa, Shop, Market, Mall, Hotel, School, Hospital, Civic, Station, Works, Storage, CarPark, Worship, Leisure }
);
kinds!(Ground { Park, Square, Water, Rail, Sport, Empty });

#[derive(Clone, PartialEq, Debug)]
pub struct District { pub zone: Zone, pub name: u32, pub at: P }
// where streets meet or end
#[derive(Clone, PartialEq, Debug)]
pub struct Node { pub at: P, pub lights: bool }
// from node to node; `line` begins and ends on them
#[derive(Clone, PartialEq, Debug)]
pub struct Street {
    pub class: Class,
    pub name: u32,
    pub from: u32,
    pub to: u32,
    pub lanes: [u8; 2], // along the line and against it: [2, 0] is a one-way street. Traffic keeps to the right
    pub parks: bool,    // along both kerbs there is room to stand, outside the lanes: for carts first, for cars later
    pub half: f32,      // from the middle to the kerb
    pub pave: f32,      // how wide the pavement beside each kerb is
    pub line: Vec<P>,
}
// a building and the ground that belongs to it, both about `at`
#[derive(Clone, PartialEq, Debug)]
pub struct Lot {
    pub build: Build,
    pub district: u32,
    pub street: u32,     // the one its front door is on
    pub number: u16,     // in that street
    pub at: P,
    pub way: f32,        // the direction of its front, in radians from x towards z; the street lies at its right hand
    pub half: P,         // of the building: half as long along the front, half as deep
    pub yard: P,         // the same of its ground
    pub storeys: u8,
    pub high: f32,       // of one storey
    pub year: u16,       // when it was built: how it looks
    pub key: u32,        // its own number for everything that is left to chance
}
// a home or a business inside a building
#[derive(Clone, PartialEq, Debug)]
pub struct Unit {
    pub lot: u32,
    pub storey: u8,
    pub slot: u8, // counted along the storey
    pub of: u8,   // how many there are on it
    pub home: u32, // the number of the home in people.bin, or NONE
    pub firm: u32, // the number of the business, or NONE; both NONE: it stands empty
}
#[derive(Clone, PartialEq, Debug)]
pub struct Area { pub ground: Ground, pub name: u32, pub edge: Vec<P> }

#[derive(Clone, PartialEq, Debug, Default)]
pub struct City {
    pub name: u32,
    pub year: u16, // today
    pub names: Vec<String>,
    pub districts: Vec<District>,
    pub nodes: Vec<Node>,
    pub streets: Vec<Street>,
    pub lots: Vec<Lot>,
    pub units: Vec<Unit>,
    pub areas: Vec<Area>,
}

fn bad(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("city.bin: {why}"))
}
// everything is a word of four bytes
struct Out(Vec<u32>);
impl Out {
    fn f(&mut self, v: f32) {
        self.0.push(v.to_bits());
    }
    fn p(&mut self, v: P) {
        self.f(v.0);
        self.f(v.1);
    }
    fn line(&mut self, l: &[P]) {
        self.0.push(l.len() as u32);
        l.iter().for_each(|p| self.p(*p));
    }
}
struct In<'a>(&'a [u8]);
impl In<'_> {
    fn w(&mut self) -> io::Result<u32> {
        let (a, b) = self.0.split_first_chunk::<4>().ok_or_else(|| bad("it ends too early"))?;
        self.0 = b;
        Ok(u32::from_le_bytes(*a))
    }
    fn f(&mut self) -> io::Result<f32> {
        let v = f32::from_bits(self.w()?);
        if v.is_finite() { Ok(v) } else { Err(bad("a number that is none")) }
    }
    fn p(&mut self) -> io::Result<P> {
        Ok((self.f()?, self.f()?))
    }
    // a list; a wrong length cannot ask for more memory than the file has
    fn list<T>(&mut self, mut one: impl FnMut(&mut Self) -> io::Result<T>) -> io::Result<Vec<T>> {
        let n = self.w()? as usize;
        if n > self.0.len() {
            return Err(bad("a list longer than the file"));
        }
        (0..n).map(|_| one(self)).collect()
    }
}

impl City {
    pub fn write(&self, dir: &Path) -> io::Result<()> {
        let mut o = Out(vec![MAGIC, self.name, self.year as u32, self.names.len() as u32]);
        for s in &self.names {
            o.0.push(s.chars().count() as u32);
            o.0.extend(s.chars().map(|c| c as u32));
        }
        o.0.push(self.districts.len() as u32);
        for d in &self.districts {
            o.0.extend([d.zone as u32, d.name]);
            o.p(d.at);
        }
        o.0.push(self.nodes.len() as u32);
        for n in &self.nodes {
            o.p(n.at);
            o.0.push(n.lights as u32);
        }
        o.0.push(self.streets.len() as u32);
        for s in &self.streets {
            o.0.extend([s.class as u32, s.name, s.from, s.to, s.lanes[0] as u32, s.lanes[1] as u32, s.parks as u32]);
            o.p((s.half, s.pave));
            o.line(&s.line);
        }
        o.0.push(self.lots.len() as u32);
        for l in &self.lots {
            o.0.extend([l.build as u32, l.district, l.street, l.number as u32, l.storeys as u32, l.year as u32, l.key]);
            o.p(l.at);
            o.p(l.half);
            o.p(l.yard);
            o.p((l.way, l.high));
        }
        o.0.push(self.units.len() as u32);
        for u in &self.units {
            o.0.extend([u.lot, u32::from_le_bytes([u.storey, u.slot, u.of, 0]), u.home, u.firm]);
        }
        o.0.push(self.areas.len() as u32);
        for a in &self.areas {
            o.0.extend([a.ground as u32, a.name]);
            o.line(&a.edge);
        }
        std::fs::write(dir.join("city.bin"), o.0.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>())
    }
    pub fn read(dir: &Path) -> io::Result<City> {
        let all = std::fs::read(dir.join("city.bin"))?;
        let mut i = In(&all);
        if i.w()? != MAGIC {
            return Err(bad("written by another version"));
        }
        let (name, year) = (i.w()?, i.w()? as u16);
        let names = i.list(|i| i.list(|i| char::from_u32(i.w()?).ok_or_else(|| bad("no letter"))).map(|l| l.into_iter().collect()))?;
        let districts = i.list(|i| Ok(District { zone: Zone::read(i.w()?)?, name: i.w()?, at: i.p()? }))?;
        let nodes = i.list(|i| Ok(Node { at: i.p()?, lights: i.w()? != 0 }))?;
        let streets = i.list(|i| {
            let (class, name, from, to) = (Class::read(i.w()?)?, i.w()?, i.w()?, i.w()?);
            let (lanes, parks) = ([i.w()? as u8, i.w()? as u8], i.w()? != 0);
            Ok(Street { class, name, from, to, lanes, parks, half: i.f()?, pave: i.f()?, line: i.list(In::p)? })
        })?;
        let lots = i.list(|i| {
            let (build, district, street, number) = (Build::read(i.w()?)?, i.w()?, i.w()?, i.w()? as u16);
            let (storeys, year, key) = (i.w()? as u8, i.w()? as u16, i.w()?);
            let (at, half, yard) = (i.p()?, i.p()?, i.p()?);
            Ok(Lot { build, district, street, number, at, way: i.f()?, half, yard, storeys, high: i.f()?, year, key })
        })?;
        let units = i.list(|i| {
            let (lot, [storey, slot, of, _]) = (i.w()?, i.w()?.to_le_bytes());
            Ok(Unit { lot, storey, slot, of, home: i.w()?, firm: i.w()? })
        })?;
        let areas = i.list(|i| Ok(Area { ground: Ground::read(i.w()?)?, name: i.w()?, edge: i.list(In::p)? }))?;
        let c = City { name, year, names, districts, nodes, streets, lots, units, areas };
        // numbers that point nowhere would only be found out in the middle of the game
        match c.loose() {
            Some(why) => Err(bad(&why)),
            None => Ok(c),
        }
    }
    pub fn called(&self, name: u32) -> &str {
        self.names.get(name as usize).map_or("", |s| s)
    }
    fn loose(&self) -> Option<String> {
        let name = |n: u32| n == NONE || (n as usize) < self.names.len();
        let on = |n: u32| (n as usize) < self.nodes.len();
        let named = name(self.name) && self.districts.iter().all(|d| name(d.name)) && self.streets.iter().all(|s| name(s.name)) && self.areas.iter().all(|a| name(a.name));
        if !named {
            return Some("a name that is not there".into());
        }
        if let Some(k) = self.streets.iter().position(|s| !on(s.from) || !on(s.to) || s.line.len() < 2) {
            return Some(format!("street {k} leads nowhere"));
        }
        if let Some(k) = self.lots.iter().position(|l| l.district as usize >= self.districts.len() || l.street as usize >= self.streets.len()) {
            return Some(format!("building {k} is in no district or on no street"));
        }
        self.units.iter().position(|u| self.lots.get(u.lot as usize).is_none_or(|l| u.storey >= l.storeys) || u.slot >= u.of).map(|k| format!("home or business {k} is in no building"))
    }
    // Everything that does not fit together, in words. A finished city has none
    pub fn faults(&self) -> Vec<String> {
        let mut o: Vec<String> = self.loose().into_iter().collect();
        if !o.is_empty() {
            return o;
        }
        for (k, s) in self.streets.iter().enumerate() {
            for (node, end) in [(s.from, s.line[0]), (s.to, s.line[s.line.len() - 1])] {
                if away(self.nodes[node as usize].at, end) > 0.1 {
                    o.push(format!("street {k} does not end on its crossing"));
                }
            }
            if s.class != Class::Footway && s.lanes == [0, 0] {
                o.push(format!("street {k} has no lane"));
            }
        }
        o.extend(self.crossings());
        o.extend(self.cut_off().iter().map(|k| format!("street {k} cannot be driven to and left again")));
        // buildings: on their own ground, apart from one another and off the streets. By squares of 64 m, or a large city takes minutes
        let square = |p: P| ((p.0 / 64.0).floor() as i32, (p.1 / 64.0).floor() as i32);
        let mut near = std::collections::HashMap::<(i32, i32), Vec<usize>>::new();
        let corners: Vec<[P; 4]> = self.lots.iter().map(Lot::corners).collect();
        for (k, c) in corners.iter().enumerate() {
            let l = &self.lots[k];
            if l.half.0 > l.yard.0 + 0.01 || l.half.1 > l.yard.1 + 0.01 {
                o.push(format!("building {k} is larger than its ground"));
            }
            let (a, b) = span(c);
            let (a, b) = (square(a), square(b));
            (a.0..=b.0).for_each(|i| (a.1..=b.1).for_each(|j| near.entry((i, j)).or_default().push(k)));
        }
        let mut pairs: Vec<(usize, usize)> = near.values().flat_map(|l| l.iter().enumerate().flat_map(|(i, a)| l[i + 1..].iter().map(|b| (*a.min(b), *a.max(b))))).collect();
        pairs.sort_unstable();
        pairs.dedup();
        o.extend(pairs.iter().filter(|(a, b)| meet(&corners[*a], &corners[*b])).map(|(a, b)| format!("buildings {a} and {b} stand in one another")));
        for (k, s) in self.streets.iter().enumerate() {
            for w in s.line.windows(2) {
                let (d, n) = (away(w[0], w[1]).max(1e-3), s.half + s.pave - 0.05);
                let (u, v) = (((w[1].0 - w[0].0) / d), ((w[1].1 - w[0].1) / d));
                let strip = [(w[0].0 - v * n, w[0].1 + u * n), (w[1].0 - v * n, w[1].1 + u * n), (w[1].0 + v * n, w[1].1 - u * n), (w[0].0 + v * n, w[0].1 - u * n)];
                let (a, b) = span(&strip);
                let (a, b) = (square(a), square(b));
                let mut hit: Vec<usize> = (a.0..=b.0).flat_map(|i| (a.1..=b.1).map(move |j| (i, j))).filter_map(|q| near.get(&q)).flatten().copied().collect();
                hit.sort_unstable();
                hit.dedup();
                o.extend(hit.into_iter().filter(|h| meet(&strip, &corners[*h])).map(|h| format!("building {h} stands on street {k}")));
            }
        }
        o.sort();
        o.dedup();
        o
    }
    // Streets that run through one another where there is no crossing, or over the motorway
    fn crossings(&self) -> Vec<String> {
        let square = |p: P| ((p.0 / 64.0).floor() as i32, (p.1 / 64.0).floor() as i32);
        let mut near = std::collections::HashMap::<(i32, i32), Vec<(usize, usize)>>::new();
        for (k, s) in self.streets.iter().enumerate() {
            for (i, w) in s.line.windows(2).enumerate() {
                let (a, b) = span(w);
                let (a, b) = (square((a.0 - 24.0, a.1 - 24.0)), square((b.0 + 24.0, b.1 + 24.0)));
                (a.0..=b.0).for_each(|x| (a.1..=b.1).for_each(|y| near.entry((x, y)).or_default().push((k, i))));
            }
        }
        let mut pairs: Vec<((usize, usize), (usize, usize))> = near.values().flat_map(|l| l.iter().flat_map(|a| l.iter().filter(|b| a.0 < b.0).map(|b| (*a, *b)))).collect();
        pairs.sort_unstable();
        pairs.dedup();
        pairs.into_iter().filter_map(|((a, i), (b, j))| {
            let (s, t) = (&self.streets[a], &self.streets[b]);
            if [s.from, s.to].iter().any(|n| [t.from, t.to].contains(n)) {
                return None;
            }
            let (p, q) = ((s.line[i], s.line[i + 1]), (t.line[j], t.line[j + 1]));
            let side = |p: P, l: (P, P)| (l.1.0 - l.0.0) * (p.1 - l.0.1) - (l.1.1 - l.0.1) * (p.0 - l.0.0);
            if side(p.0, q) * side(p.1, q) < 0.0 && side(q.0, p) * side(q.1, p) < 0.0 {
                return Some(format!("streets {a} and {b} run through one another"));
            }
            let off = |p: P, l: (P, P)| { let d = (l.1.0 - l.0.0, l.1.1 - l.0.1); let t = (((p.0 - l.0.0) * d.0 + (p.1 - l.0.1) * d.1) / (d.0 * d.0 + d.1 * d.1).max(1e-6)).clamp(0.0, 1.0); away(p, (l.0.0 + d.0 * t, l.0.1 + d.1 * t)) };
            let gap = off(p.0, q).min(off(p.1, q)).min(off(q.0, p)).min(off(q.1, p));
            ((s.class == Class::Motorway) != (t.class == Class::Motorway) && gap < s.half + s.pave + t.half + t.pave).then(|| format!("street {} lies on the motorway", if s.class == Class::Motorway { b } else { a }))
        }).collect()
    }
    // Which streets nobody can drive to and away again, from everywhere else. A street that ends is where one turns round
    pub fn cut_off(&self) -> Vec<usize> {
        // each street twice, along its line and against it
        let n = self.streets.len() * 2;
        let goes = |a: usize| self.streets[a / 2].lanes[a & 1] > 0;
        let mut at: Vec<Vec<usize>> = vec![vec![]; self.nodes.len()];
        for (k, s) in self.streets.iter().enumerate() {
            at[s.from as usize].push(k * 2);
            at[s.to as usize].push(k * 2 + 1);
        }
        let (mut next, mut last) = (vec![vec![]; n], vec![vec![]; n]);
        for a in (0..n).filter(|a| goes(*a)) {
            let s = &self.streets[a / 2];
            let l: Vec<usize> = at[if a & 1 == 0 { s.to } else { s.from } as usize].iter().copied().filter(|b| *b != a ^ 1 && goes(*b)).collect();
            next[a] = if l.is_empty() && goes(a ^ 1) { vec![a ^ 1] } else { l };
            next[a].iter().for_each(|b| last[*b].push(a));
        }
        let flood = |to: &Vec<Vec<usize>>, a: usize| {
            let (mut seen, mut open) = (vec![false; n], vec![a]);
            seen[a] = true;
            while let Some(a) = open.pop() {
                to[a].iter().for_each(|b| if !std::mem::replace(&mut seen[*b], true) { open.push(*b) });
            }
            seen
        };
        // the largest part in which one gets from everywhere to everywhere
        let (mut best, mut most, mut tried) = (vec![false; n], 0, vec![false; n]);
        for a in (0..n).filter(|a| goes(*a)) {
            if tried[a] || most > n / 2 {
                continue;
            }
            let (to, from) = (flood(&next, a), flood(&last, a));
            let both: Vec<bool> = to.iter().zip(&from).map(|(a, b)| *a && *b).collect();
            both.iter().enumerate().filter(|b| *b.1).for_each(|b| tried[b.0] = true);
            let many = both.iter().filter(|b| **b).count();
            if many > most {
                (best, most) = (both, many);
            }
        }
        (0..n / 2).filter(|k| (0..2).any(|d| goes(k * 2 + d) && !best[k * 2 + d])).collect()
    }
    // Twelve blocks, three by four, with one of everything: towers in the middle, flats, terraces and villas outwards, a park, a square
    pub fn sample() -> City {
        const STEP: P = (112.0, 88.0);
        const SIZE: (usize, usize) = (4, 3);
        let mut c = City { year: 2026, names: vec!["Sample".into(), "Core".into(), "Westside".into(), "Garden Row".into(), "Central Park".into(), "Market Square".into()], ..Default::default() };
        for (zone, name, x) in [(Zone::Core, 1, 0.0), (Zone::Flats, 2, -160.0), (Zone::Villas, 3, 160.0)] {
            c.districts.push(District { zone, name, at: (x, 0.0) });
        }
        let node = |i: usize, j: usize| (j * (SIZE.0 + 1) + i) as u32;
        let spot = |i: usize, j: usize| ((i as f32 - SIZE.0 as f32 * 0.5) * STEP.0, (j as f32 - SIZE.1 as f32 * 0.5) * STEP.1);
        for j in 0..=SIZE.1 {
            for i in 0..=SIZE.0 {
                c.nodes.push(Node { at: spot(i, j), lights: (1..SIZE.0).contains(&i) && (1..SIZE.1).contains(&j) });
            }
        }
        // avenues to the south, streets to the east. `row[j][i]`: the street along the north side of block i, j
        let mut row = vec![vec![0u32; SIZE.0]; SIZE.1 + 1];
        for i in 0..=SIZE.0 {
            c.names.push(format!("{} Avenue", ["First", "Second", "Third", "Fourth", "Fifth"][i]));
            for j in 0..SIZE.1 {
                c.streets.push(Street { class: Class::Avenue, name: c.names.len() as u32 - 1, from: node(i, j), to: node(i, j + 1), lanes: [2, 2], parks: false, half: 6.6, pave: 4.0, line: vec![spot(i, j), spot(i, j + 1)] });
            }
        }
        for (j, l) in row.iter_mut().enumerate() {
            c.names.push(format!("{} Street", ["Mill", "Church", "Station", "River"][j]));
            for (i, s) in l.iter_mut().enumerate() {
                *s = c.streets.len() as u32;
                c.streets.push(Street { class: Class::Street, name: c.names.len() as u32 - 1, from: node(i, j), to: node(i + 1, j), lanes: [1, 1], parks: true, half: 5.6, pave: 3.0, line: vec![spot(i, j), spot(i + 1, j)] });
            }
        }
        use Build::*;
        let plan: [[&[Build]; 4]; 3] = [
            [&[Flats, Flats, Mixed, Mixed], &[Tower, Office, Hotel, Mixed], &[Office, Tower, Mall], &[Terrace, Terrace, Terrace, Terrace, Terrace, Terrace, Terrace, Terrace]],
            [&[Works, Storage], &[], &[Civic, Station, Mixed, Shop], &[Villa, Villa, Villa, Villa]],
            [&[School, Market], &[Hospital, CarPark], &[Leisure, Worship, Mixed, Mixed], &[Villa, Villa, Villa, Villa]],
        ];
        for (j, l) in plan.iter().enumerate() {
            for (i, block) in l.iter().enumerate() {
                let mid = (spot(i, j).0 + STEP.0 * 0.5, spot(i, j).1 + STEP.1 * 0.5);
                // what is left of the block between the pavements
                let free = (STEP.0 * 0.5 - 6.6 - 4.0, STEP.1 * 0.5 - 5.6 - 3.0);
                if block.is_empty() {
                    let edge = |x: f32, a: f32, b: f32| vec![(mid.0 + x + a, mid.1 - free.1), (mid.0 + x + b, mid.1 - free.1), (mid.0 + x + b, mid.1 + free.1), (mid.0 + x + a, mid.1 + free.1)];
                    c.areas.push(Area { ground: Ground::Park, name: 4, edge: edge(0.0, -free.0, free.0 * 0.4) });
                    c.areas.push(Area { ground: Ground::Square, name: 5, edge: edge(0.0, free.0 * 0.4, free.0) });
                    continue;
                }
                let front = block.len().div_ceil(2);
                for (k, build) in block.iter().enumerate() {
                    let (south, n) = (k >= front, if k >= front { block.len() - front } else { front });
                    let yard = (free.0 / n as f32, if front == block.len() { free.1 } else { free.1 * 0.5 });
                    let at = (mid.0 - free.0 + yard.0 * (2 * (k % front) + 1) as f32, mid.1 + if south { free.1 - yard.1 } else { yard.1 - free.1 });
                    let (half, storeys, high, year) = match build {
                        Tower => ((0.80, 0.86), 30, 3.6, 2014),
                        Office => ((0.94, 0.94), 12, 3.6, 1998),
                        Hotel => ((0.90, 0.90), 16, 3.2, 2008),
                        Flats => ((0.96, 0.70), 8, 2.9, 1974),
                        Mixed => ((1.0, 0.72), 5, 3.1, 1911),
                        Terrace => ((1.0, 0.45), 3, 2.9, 1928),
                        Villa => ((0.42, 0.42), 2, 2.8, 2003),
                        Shop => ((0.90, 0.60), 1, 3.6, 1988),
                        Hospital => ((0.92, 0.85), 7, 3.6, 1992),
                        CarPark => ((0.92, 0.92), 5, 2.9, 1985),
                        Mall => ((0.95, 0.95), 3, 5.0, 2005),
                        Civic | School | Station => ((0.88, 0.80), 3, 4.0, 1931),
                        Works | Storage | Market | Leisure | Worship => ((0.85, 0.75), 1, 7.0, 1979),
                    };
                    let lot = c.lots.len() as u32;
                    let district = [1, 0, 0, 2][i];
                    let key = (lot + 1).wrapping_mul(0x9e37_79b9);
                    // the street lies at the right hand of `way`: looking west (pi) that is north, looking east (0) south
                    let way = if south { 0.0 } else { std::f32::consts::PI };
                    c.lots.push(Lot { build: *build, district, street: row[j + south as usize][i], number: (2 * k + 1) as u16, at, way, half: (yard.0 * half.0, yard.1 * half.1), yard, storeys, high, year, key });
                    let homes = matches!(build, Flats | Mixed | Terrace | Villa);
                    for storey in 0..if matches!(build, Terrace | Villa | Works | Storage | Market | Leisure | Worship | Mall | CarPark) { 1 } else { storeys } {
                        let of = match build { Flats => 6, Mixed => if storey == 0 { 2 } else { 4 }, Tower | Office => 2, _ => 1 };
                        let shop = !homes || (*build == Mixed && storey == 0);
                        c.units.extend((0..of).map(|slot| Unit { lot, storey, slot, of, home: NONE, firm: NONE }).map(|mut u| {
                            // numbers of their own, so that something can be shown; they belong to nobody
                            let n = lot * 256 + storey as u32 * 8 + u.slot as u32;
                            if shop { u.firm = n } else { u.home = n }
                            u
                        }));
                    }
                }
            }
        }
        c
    }
}
impl Lot {
    // of the building on the ground, in order round it
    pub fn corners(&self) -> [P; 4] {
        let (s, c) = self.way.sin_cos();
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(u, v)| (self.at.0 + c * u * self.half.0 - s * v * self.half.1, self.at.1 + s * u * self.half.0 + c * v * self.half.1))
    }
    // the middle of its front, where the street lies
    pub fn front(&self) -> P {
        let (s, c) = self.way.sin_cos();
        (self.at.0 - s * self.half.1, self.at.1 + c * self.half.1)
    }
}
fn away(a: P, b: P) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}
fn span(l: &[P]) -> (P, P) {
    l.iter().fold(((f32::MAX, f32::MAX), (f32::MIN, f32::MIN)), |(a, b), p| ((a.0.min(p.0), a.1.min(p.1)), (b.0.max(p.0), b.1.max(p.1))))
}
// two shapes with four sides, more than 5 cm into one another
fn meet(a: &[P; 4], b: &[P; 4]) -> bool {
    [a, b].iter().all(|q| {
        (0..2).all(|k| {
            let d = away(q[k], q[k + 1]).max(1e-6);
            let n = (-(q[k + 1].1 - q[k].1) / d, (q[k + 1].0 - q[k].0) / d);
            let along = |l: &[P; 4]| l.iter().map(|p| p.0 * n.0 + p.1 * n.1).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
            let (x, y) = (along(a), along(b));
            x.1.min(y.1) - x.0.max(y.0) > 0.05
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_fits_together_and_is_read_back() {
        let c = City::sample();
        assert_eq!(c.faults(), Vec::<String>::new());
        assert!(Build::ALL.iter().all(|b| c.lots.iter().any(|l| l.build == *b)), "one of everything");
        // every front door looks at its own street
        for (k, l) in c.lots.iter().enumerate() {
            let s = &c.streets[l.street as usize];
            let far = |p: P| (p.1 - s.line[0].1).abs();
            assert!(far(l.front()) < far(l.at), "building {k} has its back to the street");
        }
        let dir = std::env::temp_dir().join(format!("city-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        c.write(&dir).unwrap();
        assert_eq!(City::read(&dir).unwrap(), c);
        // cut off or spoilt: refused, no crash
        let all = std::fs::read(dir.join("city.bin")).unwrap();
        for n in (0..all.len()).step_by(997) {
            std::fs::write(dir.join("city.bin"), &all[..n]).unwrap();
            assert!(City::read(&dir).is_err(), "cut off after {n} bytes");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn streets_nobody_can_leave_are_found() {
        let mut c = City::sample();
        // all of them lead to the first crossing
        c.streets.iter_mut().for_each(|s| if s.from == 0 { s.lanes = [0, 1] } else if s.to == 0 { s.lanes = [1, 0] });
        assert_eq!(c.cut_off().len(), c.streets.iter().filter(|s| s.from == 0 || s.to == 0).count(), "{:?}", c.faults());
        assert!(c.faults().iter().any(|f| f.contains("cannot be driven to")));
    }
    #[test]
    fn streets_that_run_through_one_another_are_found() {
        let mut c = City::sample();
        let (a, b) = (c.streets[0].line[0], c.streets[c.streets.len() - 1].line[0]);
        // from one corner to a place in the middle of the other side, with crossings of its own
        let n = c.nodes.len() as u32;
        let (from, to) = ((a.0 - 30.0, a.1 + 20.0), (b.0 + 30.0, a.1 + 24.0));
        c.nodes.extend([from, to].map(|at| Node { at, lights: false }));
        c.streets.push(Street { from: n, to: n + 1, line: vec![from, to], ..c.streets[0].clone() });
        assert!(c.faults().iter().any(|f| f.contains("run through one another")), "{:?}", c.faults());
    }
    #[test]
    fn faults_are_found() {
        let mut c = City::sample();
        c.lots[1].at = c.lots[0].at;
        c.lots[5].at = c.streets[0].line[0];
        c.nodes[3].at.0 += 5.0;
        let f = c.faults().join("\n");
        assert!(f.contains("buildings 0 and 1 stand in one another") && f.contains("building 5 stands on street 0") && f.contains("does not end on its crossing"), "{f}");
        c.units[0].lot = 9999;
        assert!(c.faults()[0].contains("in no building"));
    }
}
