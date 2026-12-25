// Who works where in the city: rooms on a ground floor for a baker, a storey for an office, halls for a works. What stands empty is taken first; else
// something is built for it. And what makes way for it where the ground is dear.
use super::build::*;
use super::grown::*;
use super::net::*;
use super::{Build, Zone};
use crate::beasts::Dice;
use crate::people::trades as t;
use crate::people::{Land, FIRST};

// square metres for each who works there: with the pupils of a school, the beds of a hospital, the machines of a works
fn per(kind: usize) -> f32 {
    match kind {
        t::OFFICE | t::HALL => 24.0,
        t::SHOP => 27.0,
        t::BAKER | t::INN | t::DOCTOR => 26.0,
        t::CHEMIST => 32.0,
        t::HOSPITAL | t::BREWER | t::CARTER | t::ENGINES => 55.0,
        t::TEACHER => 48.0,
        t::PLANT => 120.0,
        _ => 42.0,
    }
}
const FRONTS: &[u8] = &[TOWN, CORNER, MODERN_SHOPS, SHOP, MARKET, MALL];
const DESKS: &[u8] = &[OFFICE, OFFICES, TOWER];
const SMALL: &[u8] = &[WORKSHOP, UNITS];
// in which forms it can move in, which one is built for it if there is no room, and whether it may be spread over several houses
fn suits(kind: usize, study: bool, staff: f32, ad: i32, flats: bool, d: &mut Dice) -> (&'static [u8], u8, bool) {
    let need = staff * per(kind);
    // (nobody puts up flats above a shop while so many stand empty)
    let front = || match ad { _ if !flats => SHOP, ..=1789 => SHOP, 1790..=1844 => TOWN, 1845..=1961 => CORNER, _ => MODERN_SHOPS };
    let mill = |big: u8| if ad < 1912 { MILL } else { big };
    match kind {
        t::TEACHER => if study { (&[CAMPUS], CAMPUS, true) } else { (&[SCHOOL], SCHOOL, true) },
        t::HOSPITAL => (&[HOSPITAL], HOSPITAL, true),
        t::HALL => (&[CIVIC], CIVIC, true),
        t::PLANT => (&[], mill(WORKS), true),
        t::OFFICE => if need < 110.0 && ad < 1900 { (FRONTS, front(), false) } else if ad < 1955 { (DESKS, OFFICE, false) } else if ad >= 1967 && (need > 2600.0 || d.f() < 0.22) { (DESKS, TOWER, false) } else { (DESKS, OFFICES, false) },
        t::SHOP | t::BAKER | t::INN | t::DOCTOR | t::CHEMIST if need < 360.0 => (FRONTS, front(), false),
        t::SHOP => if ad >= 1978 && d.f() < 0.3 { (&[MALL, STORE, MODERN_SHOPS], MALL, false) } else { (&[STORE, MALL], STORE, false) },
        t::INN => (&[HOTEL], HOTEL, false),
        t::DOCTOR => if ad < 1900 { (FRONTS, front(), false) } else { (DESKS, if ad < 1955 { OFFICE } else { OFFICES }, false) },
        t::CARTER if need > 420.0 => (&[STORAGE], STORAGE, true),
        _ if need < 330.0 => (SMALL, if ad < 1962 { WORKSHOP } else { UNITS }, false),
        _ => (if ad < 1912 { &[MILL] } else { &[WORKS, MILL] }, mill(WORKS), true),
    }
}

impl Town {
    // empty rooms for work, side by side, that are not too small and not far too large
    fn empty_rooms(&self, forms: &[u8], need: f32, start: i32, d: &mut Dice) -> Option<Vec<u32>> {
        let mut best: (f32, Option<Vec<u32>>) = (f32::MAX, None);
        for (_, h) in self.standing().filter(|h| forms.contains(&h.1.form) && h.1.from < start) {
            let free = |r: &u32| { let r = &self.rooms[*r as usize]; !r.home && r.who == NONE && r.free < start };
            let mut run: Vec<u32> = vec![];
            let mut has = 0.0;
            for r in &h.rooms {
                if !free(r) {
                    (run, has) = (vec![], 0.0);
                    continue;
                }
                run.push(*r);
                has += self.rooms[*r as usize].space;
                if has >= need * 0.8 {
                    let s = (has / need.max(1.0) - 1.0).abs().min(8.0) * 0.6 + long(h.at) / 900.0 + d.f() * 0.7;
                    if s < best.0 && has < need * 6.0 + 260.0 {
                        best = (s, Some(run.clone()));
                    }
                    (run, has) = (vec![], 0.0);
                }
            }
        }
        best.1
    }
    // A business comes, or has grown out of what it had. The houses that were built for it are given back: there can be homes in them
    #[allow(clippy::too_many_arguments)]
    pub fn moves_in(&mut self, land: &Land, firm: u32, kind: usize, study: bool, staff: f32, day: i32, year: i32) -> Vec<u32> {
        let ad = year + FIRST - 1;
        let start = (year - 1) * 365;
        let mut d = self.dice_of(0x700 + firm as u64, day);
        let (forms, build, many) = suits(kind, study, staff, ad, self.spare < 0.055, &mut d);
        // room for a few more than there are
        let need = staff * per(kind) * if staff < 4.0 { 1.0 } else { 1.12 };
        let had: f32 = self.firms.get(&firm).map_or(0.0, |l| l.iter().map(|r| self.rooms[*r as usize].space).sum());
        let need = (need - had).max(per(kind));
        let mut new = vec![];
        if let Some(l) = self.empty_rooms(forms, need, start, &mut d) {
            self.takes(firm, l, day);
            return new;
        }
        let mut left = need;
        for _ in 0..if many { 9 } else { 1 } {
            let z = size(build, ad);
            // beside what it has already
            let near = self.firms.get(&firm).and_then(|l| l.last()).map(|r| self.houses[self.rooms[*r as usize].house as usize].piece as usize);
            let mut o = vec![];
            if let Some(f) = near.filter(|f| many && self.pieces[*f].is == super::grown::Use::Block) {
                o = self.put_in(land, f, build, &z, day, left, Why::Work, &mut d, &[]);
            }
            if o.is_empty() {
                o = self.put_up(land, build, day, year, left, Why::Work);
            }
            if o.is_empty() {
                // nothing of the kind fits anywhere any more: a small house, wherever there is ground
                o = [WORKSHOP, SHOP].into_iter().map(|f| self.put_up(land, f, day, year, left, Why::Work)).find(|o| !o.is_empty()).unwrap_or_default();
            }
            let Some(h) = o.first().copied() else { break };
            let mut l = vec![];
            for r in self.houses[h as usize].rooms.clone() {
                if !self.rooms[r as usize].home && left > 0.0 {
                    left -= self.rooms[r as usize].space;
                    l.push(r);
                }
            }
            self.takes(firm, l, day);
            new.extend(o);
            if left < need * 0.12 {
                break;
            }
        }
        new
    }
    fn takes(&mut self, firm: u32, l: Vec<u32>, day: i32) {
        l.iter().for_each(|r| { let r = &mut self.rooms[*r as usize]; (r.who, r.since) = (firm, day) });
        self.firms.entry(firm).or_default().extend(l);
    }
    // one of the rooms a business had on the morning of that day, the first of these that was one of them
    pub fn room_on(&self, firm: u32, first: &[u32], today: i32) -> Option<u32> {
        let had = |r: &Room| r.who == firm && r.since < today || r.was == firm && r.free >= today;
        first.iter().copied().find(|r| self.rooms.get(*r as usize).is_some_and(|r| had(r))).or_else(|| self.rooms.iter().position(had).map(|r| r as u32))
    }
    // it closes, or goes elsewhere
    pub fn moves_out(&mut self, firm: u32, day: i32) {
        for r in self.firms.remove(&firm).unwrap_or_default() {
            self.leaves_room(r, day);
        }
    }
    // it has far more than it needs: the last rooms go
    pub fn gives_back(&mut self, firm: u32, kind: usize, staff: f32, day: i32) {
        let need = staff * per(kind) * 1.2;
        let l = self.firms.get(&firm).cloned().unwrap_or_default();
        let mut has: f32 = l.iter().map(|r| self.rooms[*r as usize].space).sum();
        let mut keep = l.len();
        while keep > 1 && has - self.rooms[l[keep - 1] as usize].space > need {
            keep -= 1;
            has -= self.rooms[l[keep] as usize].space;
        }
        l[keep..].iter().for_each(|r| self.leaves_room(*r, day));
        if let Some(x) = self.firms.get_mut(&firm) {
            x.truncate(keep);
        }
    }
    // How well what it has fits: more than 1, and it is crowded. `true`: it can get more beside what it has, else it has to go somewhere else
    pub fn crowded(&self, firm: u32, kind: usize, staff: f32) -> (f32, bool) {
        let has: f32 = self.firms.get(&firm).map_or(0.0, |l| l.iter().map(|r| self.rooms[*r as usize].space).sum());
        let first = self.firms.get(&firm).and_then(|l| l.first()).map_or(0, |r| self.houses[self.rooms[*r as usize].house as usize].form);
        (staff * per(kind) / has.max(1.0), matches!(first, WORKS | MILL | STORAGE | SCHOOL | CAMPUS | HOSPITAL | CIVIC))
    }
    // the share of the desks that nobody sits at
    pub fn empty_desks(&self) -> (f32, f32) {
        let (mut all, mut free) = (0.0, 0.0);
        for (_, h) in self.standing().filter(|h| DESKS.contains(&h.1.form)) {
            for r in &h.rooms {
                let r = &self.rooms[*r as usize];
                all += r.space;
                free += if r.who == NONE { r.space } else { 0.0 };
            }
        }
        (all, free)
    }
    // Where towers go up: between the old town and the station
    pub fn focus(&self) -> P {
        if self.station == (0.0, 0.0) { return (0.0, 0.0) }
        let l = long(self.station);
        plus((0.0, 0.0), unit(self.station), (l * 0.62).max(super::lay::OLD * 1.25).min(l * 0.8))
    }
    // The old and low houses on whose ground something of this form would stand: where the most is gained and the least is lost. The site, and what
    // has to go for it
    pub fn makes_way(&self, land: &Land, form: u8, year: i32, d: &mut Dice) -> Option<(Site, P, u8, Vec<u32>)> {
        let ad = year + FIRST - 1;
        let z = size(form, ad);
        let focus = if matches!(form, OFFICES | TOWER | CAR_PARK | MALL) { self.focus() } else { (0.0, 0.0) };
        let today = (year - 1) * 365;
        // they stay: whoever wants to pull these down hears from the whole city
        let stays = |h: &House| matches!(h.build, Build::Worship | Build::Civic | Build::School | Build::Hospital | Build::Station | Build::Market | Build::Tower) || h.from > today - if form == TOWER { 32 } else { 42 } * 365 || h.storeys as f32 > z.st.0.max(3.0) || h.why == Why::Lasting && h.form != CAR_PARK;
        let mut best: (f32, Option<(Site, P, u8, Vec<u32>)>) = (f32::MIN, None);
        let mut l: Vec<(f32, usize)> = (0..self.pieces.len()).filter(|f| { let p = &self.pieces[*f]; p.is == Use::Block && p.houses.len() > 1 }).filter_map(|f| {
            let q = &self.quarters[self.pieces[f].quarter as usize];
            let c = self.net.at[self.net.rings[f][0] as usize];
            let old = self.pieces[f].houses.iter().filter(|h| !stays(&self.houses[**h as usize])).count() as f32 / self.pieces[f].houses.len() as f32;
            let kept = matches!(form, OFFICES | TOWER | CAR_PARK | MALL) && q.zone == Zone::OldTown;
            (off(c, focus) < 900.0 && old > 0.2 && !kept && !matches!(q.zone, Zone::Villas | Zone::Campus)).then(|| (off(c, focus) / 260.0 - old * 0.8 + d.f() * 1.1, f))
        }).collect();
        l.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (far, f) in l.into_iter().take(9) {
            let ring = self.net.line(f);
            let walls = self.walls(f);
            for a in &self.pieces[f].houses {
                let h = &self.houses[*a as usize];
                if stays(h) || h.yard.1 > 14.0 {
                    continue;
                }
                let g = h.ground();
                // (the way of a house is that of its street seen from the house: the block lies at the other side)
                let u = (-g.u.0, -g.u.1);
                let v = (-u.1, u.0);
                let front = plus(h.at, v, -h.yard.1);
                let (w, dd) = (z.w.0 + (z.w.1 - z.w.0) * d.f(), z.d.0 + (z.d.1 - z.d.0) * d.f());
                let half = (w * 0.5 + z.side * 0.5, dd * 0.5 + z.front);
                for shift in [0.0, 1.0, -1.0] {
                    let at = plus(plus(front, v, half.1 + 0.02), u, shift * (half.0 - h.yard.0));
                    let q = Rect { at, u, half };
                    if !walls.iter().all(|w| q.off(w.0, w.1) > w.2 - 0.03) || !inside(&ring, at) {
                        continue;
                    }
                    let gone: Vec<u32> = self.pieces[f].houses.iter().copied().filter(|h| q.meets(&self.houses[*h as usize].ground(), -0.015)).collect();
                    if gone.iter().any(|h| stays(&self.houses[*h as usize])) {
                        continue;
                    }
                    let c = self.middling(off(at, focus));
                    let st = (z.st.0 + (z.st.1 - z.st.0) * (c * 0.9 + d.f() * 0.5).min(1.0)).round() as u8;
                    let floors = |h: &House| h.half.0 * h.half.1 * 4.0 * h.storeys as f32;
                    let lost: f32 = gone.iter().map(|h| floors(&self.houses[*h as usize])).sum();
                    let gain = w * dd * st as f32;
                    let age: f32 = gone.iter().map(|h| (today - self.houses[*h as usize].from) as f32 / 365.0).sum::<f32>() / gone.len().max(1) as f32;
                    if gain < lost * 1.7 {
                        continue;
                    }
                    let s = (gain / lost.max(60.0)).min(9.0) * 0.18 + (age / 100.0).min(1.6) - far * 0.9 - gone.len() as f32 * 0.05;
                    let p = crate::people::town::Plot { at: plus(self.at, at, 1.0), way: u.1.atan2(u.0), half: (w * 0.5, dd * 0.5) };
                    if s > best.0 && land.bears(&p) {
                        best = (s, Some((Site { piece: f, at, u, road: h.road, way: Way::Street }, (w, dd), st, gone)));
                    }
                }
            }
            if best.1.is_some() && far < 2.0 {
                break;
            }
        }
        best.1
    }
}
