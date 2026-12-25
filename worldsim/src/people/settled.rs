// Where they live and work in the city: which flat, in which house, in which street. The plan of it grows with them (city/): whoever needs a roof
// moves into something that stands empty, and if there is nothing a house goes up; a business that has outgrown its rooms looks for others; and
// where the ground has become dear the old houses go, and those who lived in them have to look for something else.
use super::homes::{Got, COST};
use super::lives::{thing, ANGER, GRIEF};
use super::town::Plot;
use super::trades::{Site, TRADES};
use super::*;
use crate::city::build::*;
use crate::city::grown::STANDS;
use crate::city::lay::WIDE;
use crate::city::City;

impl Sim<'_> {
    pub(super) fn in_town(&self, place: u32) -> bool {
        !self.town.net.rings.is_empty() && place as usize == self.city()
    }
    // a business that has rooms in the city, and not land of its own outside
    pub(super) fn in_rooms(&self, f: u32) -> bool {
        let f = &self.firms[f as usize];
        self.in_town(f.place) && matches!(TRADES[f.kind as usize].site, Site::Town | Site::Edge)
    }

    // ---- Homes
    // One that nobody has lived in yet, for so many: in a village a house of their own, in the city one of those in the house that goes up now. The
    // others in it wait for somebody too
    pub(super) fn new_home(&mut self, place: u32, day: i32, by: u32, many: usize, purse: f32) -> u32 {
        if !self.in_town(place) {
            return self.open(place, day, by);
        }
        let mut d = self.dice(0x40e5, by, day);
        let pop = self.places[place as usize].pop;
        let l = self.town.new_homes(self.land, day, self.year, pop, purse, many, &mut d);
        let new = self.homes_in(&l, day);
        let fits = |h: &u32| -(self.large(*h) - 0.7 - 0.12 * many as f32 - 0.1 * purse.min(6.0)).abs();
        let Some(h) = new.iter().copied().max_by(|a, b| fits(a).total_cmp(&fits(b)).then(b.cmp(a))) else {
            // (there is no ground left, and no house that could bear another storey)
            self.homes.push(Home { place, key: hash2(by as i32, day, 0x40e), ..Home::new(day) });
            return self.homes.len() as u32 - 1;
        };
        let rest: Vec<u32> = new.into_iter().filter(|x| *x != h).collect();
        self.sold(&rest, day, &[]);
        self.estate.vacant[place as usize].extend(rest);
        h
    }
    // the homes in houses that have just gone up
    fn homes_in(&mut self, houses: &[u32], day: i32) -> Vec<u32> {
        let place = self.city() as u32;
        let mut o = vec![];
        for r in houses.iter().flat_map(|h| self.town.houses[*h as usize].rooms.clone()) {
            let x = &mut self.town.rooms[r as usize];
            if !x.home || x.who != NONE {
                continue;
            }
            x.who = self.homes.len() as u32;
            o.push(x.who);
            self.homes.push(Home { key: hash2(r as i32, day, 0x40f), place, plot: r, space: x.space, ..Home::new(day) });
        }
        self.lives.wear.resize(self.homes.len(), 0.0);
        o
    }
    // Somebody with money buys them to let them, as many as it is enough for; what nobody buys is let by whoever leads the builders. `not`: who is
    // to live there
    fn sold(&mut self, homes: &[u32], day: i32, not: &[u32]) {
        let place = self.city() as u32;
        let mut by = NONE;
        for h in homes {
            let Some(firm) = self.builder(place, *h, day) else { continue };
            let cost = COST * self.large(*h);
            if by == NONE || self.all[by as usize].purse < cost * 1.25 + 0.8 {
                by = self.investor(place, *h, cost, day).filter(|l| !not.contains(l)).unwrap_or(NONE);
            }
            let boss = self.firms[firm as usize].owner;
            if by != NONE {
                self.takes(&[by], cost);
                self.builds(firm, cost);
            } else {
                self.takes(&[boss], cost.min(self.all[boss as usize].purse * 0.3));
            }
            self.homes[*h as usize].built = true;
            let owner = if by == NONE { boss } else { by };
            self.gets(*h, owner, day, cost, Got::Built);
            self.landlord(owner, day);
        }
    }
    // the first to live in a new home that is not theirs yet
    pub(super) fn first_in(&mut self, h: u32, head: u32, day: i32) {
        let x = &self.homes[h as usize];
        if !self.in_town(x.place) || x.plot == NONE {
            return self.raised(h, head, day);
        }
        // early on everybody builds with their own hands, and so does whoever finds no builders: all of the house then
        let same: Vec<u32> = self.town.houses[self.town.rooms[x.plot as usize].house as usize].rooms.iter().map(|r| &self.town.rooms[*r as usize]).filter(|r| r.home && r.who != NONE).map(|r| r.who).filter(|k| { let k = &self.homes[*k as usize]; k.owner == NONE && k.from == day }).collect();
        if same.len() == 1 && self.year < 90 || self.builder(self.homes[h as usize].place, h, day).is_none() {
            return same.into_iter().for_each(|k| self.raised(k, head, day));
        }
        self.sold(&[h], day, &[head]);
        if self.homes[h as usize].owner != head {
            self.lets(h, head, day);
        }
    }
    // it is one of several in a house
    pub(super) fn shared(&self, h: u32) -> bool {
        let x = &self.homes[h as usize];
        self.in_town(x.place) && x.plot != NONE && self.town.houses[self.town.rooms[x.plot as usize].house as usize].rooms.len() > 1
    }
    // somebody goes back to a home that is not there any more: another one
    pub(super) fn stands_again(&mut self, h: u32, day: i32) -> u32 {
        let x = &self.homes[h as usize];
        if x.to == ALIVE || !self.in_town(x.place) || x.plot != NONE && self.town.houses[self.town.rooms[x.plot as usize].house as usize].to == STANDS {
            return h;
        }
        let (place, key) = (x.place, x.key);
        self.new_home(place, day, key, 1, 0.0)
    }

    // ---- Businesses
    // rooms for one that begins, or that has more people than it can seat
    pub(super) fn rooms_for(&mut self, f: u32, staff: f32, day: i32) {
        let (kind, study) = (self.firms[f as usize].kind as usize, self.studies(f));
        let new = self.town.moves_in(self.land, f, kind, study, staff.max(1.0), day, self.year);
        let new = self.homes_in(&new, day);
        self.sold(&new, day, &[]);
        let city = self.city();
        self.estate.vacant[city].extend(new);
        self.firms[f as usize].plot = self.town.firms.get(&f).and_then(|l| l.first()).copied().unwrap_or(NONE);
    }
    fn outgrown(&mut self, day: i32) {
        for f in 0..self.firms.len() as u32 {
            let g = &self.firms[f as usize];
            if g.to != ALIVE || !self.in_rooms(f) {
                continue;
            }
            let (kind, staff) = (g.kind as usize, (g.staff.len() as f32).max(1.0));
            let (full, beside) = self.town.crowded(f, kind, staff);
            if full > 1.2 && beside {
                self.rooms_for(f, staff * 1.1, day);
            } else if full > 1.5 {
                self.town.moves_out(f, day);
                self.rooms_for(f, staff * 1.25, day);
            } else if full < 0.45 {
                self.town.gives_back(f, kind, staff.max(2.0), day);
            }
        }
    }

    // ---- New Year in the city: what comes down, what goes up for it, and what everybody needs
    pub(super) fn renews(&mut self) {
        let at = self.city();
        if self.year < 2 || !self.in_town(at as u32) {
            return;
        }
        let (day, year, land, pop) = (self.now(), self.year, self.land, self.places[at].pop);
        self.town.fame = self.famous(at as u32);
        // a house that has fallen down is cleared away
        let ruins: Vec<(u32, i32)> = self.homes.iter().filter(|h| h.place == at as u32 && h.to != ALIVE && h.to >= day - YEAR && h.plot != NONE).map(|h| (self.town.rooms[h.plot as usize].house, h.to)).filter(|h| self.town.houses[h.0 as usize].to == STANDS).collect();
        ruins.into_iter().for_each(|(h, to)| self.town.pulled_down(h, to));
        self.town.for_all(land, day, year, pop);
        self.town.fades(day, year, pop);
        self.outgrown(day);
        self.stand_alone(at as u32, day);
        for p in self.town.plans(land, year, self.places[at].dear) {
            self.makes_room(&p, day);
        }
    }
    // A large house that nobody has lived or worked in for years falls to pieces, all of it at once
    fn stand_alone(&mut self, place: u32, day: i32) {
        let old = day - 7 * YEAR;
        let left = |s: &Self, r: u32| { let r = &s.town.rooms[r as usize]; if r.home { r.who == NONE || { let h = &s.homes[r.who as usize]; h.to != ALIVE || h.who.is_empty() && h.free < old && h.from < old } } else { r.who == NONE && r.free < old } };
        let l: Vec<u32> = self.town.standing().filter(|h| h.1.from < day - 45 * YEAR && h.1.rooms.len() > 1 && self.town.rooms[h.1.rooms[h.1.rooms.len() - 1] as usize].home && h.1.rooms.iter().all(|r| left(self, *r))).map(|h| h.0 as u32).collect();
        for h in l {
            for r in self.town.houses[h as usize].rooms.clone() {
                let k = self.town.rooms[r as usize].who;
                if k != NONE && self.homes[k as usize].to == ALIVE {
                    self.falls(k, day - 1);
                }
            }
            self.town.pulled_down(h, day - 1);
        }
        self.estate.vacant[place as usize].retain(|h| self.homes[*h as usize].to == ALIVE);
    }
    // After whom streets are called: whoever founded the city, and who gave work to the most of its people
    fn famous(&self, at: u32) -> Vec<String> {
        let mut l: Vec<(usize, u32, u16)> = self.firms.iter().filter(|f| f.place == at && f.peak >= 12 && !TRADES[f.kind as usize].public).map(|f| (f.peak as usize, f.key, f.family)).collect();
        l.sort_by(|a, b| b.cmp(a));
        let first = self.places[at as usize].founder;
        let mut o: Vec<String> = vec![];
        for f in (first != NONE).then(|| self.all[first as usize].family).into_iter().chain(l.into_iter().map(|x| x.2)) {
            let s = self.family(f).to_string();
            if o.len() < 40 && !o.contains(&s) {
                o.push(s);
            }
        }
        o
    }
    // Old houses go for a new one, and everybody in them has to go somewhere else
    fn makes_room(&mut self, p: &crate::city::renew::Plan, day: i32) {
        let place = self.city() as u32;
        let rooms: Vec<(bool, u32)> = p.gone.iter().flat_map(|h| self.town.houses[*h as usize].rooms.iter()).map(|r| &self.town.rooms[*r as usize]).filter(|r| r.who != NONE).map(|r| (r.home, r.who)).collect();
        let homes: Vec<u32> = rooms.iter().filter(|r| r.0 && self.homes[r.1 as usize].to == ALIVE).map(|r| r.1).collect();
        let mut firms: Vec<u32> = rooms.iter().filter(|r| !r.0).map(|r| r.1).collect();
        firms.sort();
        firms.dedup();
        // (somebody in it is still busy with something else on that day, or there are only children: another year)
        if homes.iter().map(|h| &self.homes[*h as usize].who).any(|w| w.iter().any(|q| self.all[*q as usize].busy >= day) || !w.is_empty() && w.iter().all(|q| self.age(*q, day) < 18.0)) {
            return;
        }
        // (whoever had to move this morning may have built on that ground just now)
        if self.town.built_on(p, day) {
            return;
        }
        let old: Vec<i32> = p.gone.iter().map(|h| self.town.houses[*h as usize].from).collect();
        firms.iter().for_each(|f| self.town.moves_out(*f, day));
        let new = self.town.replace(p, day);
        let ready = self.homes_in(&[new], day);
        self.sold(&ready, day, &[]);
        let by = ready.first().map_or(NONE, |h| self.homes[*h as usize].owner);
        let vacant = &mut self.estate.vacant[place as usize];
        vacant.retain(|h| !homes.contains(h));
        vacant.extend(ready);
        let what = named(p.form);
        let mut many = 0;
        for h in homes {
            let who = self.homes[h as usize].who.clone();
            if let Some(head) = who.iter().copied().find(|q| self.age(*q, day) >= 18.0) {
                many += who.len();
                let old: Vec<u32> = who.iter().copied().filter(|q| self.age(*q, day) >= 8.0).collect();
                for q in old {
                    let feel = if self.age(q, day) > 55.0 || self.all[q as usize].traits[4] < 13 { GRIEF } else { ANGER };
                    self.mark(q, feel, thing("house"), 0.3, day, NONE, &format!("had to move out: the house came down for {what}"), NONE);
                }
                let to = self.roof(place, &who, day, self.key(head));
                self.shift(&who, to, day);
            }
            // Whoever builds there pays for it, as far as they can; the rest comes from outside the city, like all of it where a bank or a company builds
            let (owner, much) = (self.homes[h as usize].owner, self.worth(h));
            if owner != NONE && owner != by {
                if by != NONE {
                    self.takes(&[by], much.min(self.all[by as usize].purse * 0.3));
                }
                self.all[owner as usize].purse += much;
            }
            self.homes[h as usize].to = day;
            self.gets(h, NONE, day, much, Got::Razed);
            self.estate.vacant[place as usize].retain(|x| *x != h);
        }
        for f in firms {
            self.rooms_for(f, self.firms[f as usize].staff.len() as f32 * 1.15, day);
        }
        let first = self.firsts.insert(2000 + p.form as u32);
        let weight = match p.form { TOWER => if first { 2.3 } else { 1.2 }, OFFICES | OFFICE | MALL | STORE if first => 1.4, MALL => 0.9, _ => 0.2 + many as f32 / 100.0 };
        if weight > 0.4 {
            let x = &self.town.houses[new as usize];
            let (road, st, year) = (self.town.roads[x.road as usize].name.clone(), x.storeys, book::ad(old.iter().copied().min().unwrap_or(day)));
            let houses = if old.len() == 1 { format!("A house from {year} in {road} comes down") } else { format!("{} houses in {road} come down, the oldest from {year}", old.len()) };
            let high = if st > 5 { format!(", {st} storeys high") } else { String::new() };
            let away = if many > 0 { format!(" {} to look for another home.", if many == 1 { "One person has".into() } else { format!("{many} people have") }) } else { String::new() };
            self.say(day, weight, place, NONE, format!("{houses}: {what} goes up there{high}.{away}"));
        }
    }

    // ---- Where that is
    pub(super) fn spot_of(&self, room: u32) -> Plot {
        self.town.spot(room)
    }
    // Where a road to so far away begins: at the end of the main road on that side of the city, or in the middle of a village
    pub(super) fn door(&self, place: u32, to: (f32, f32)) -> (f32, f32) {
        let at = self.places[place as usize].at;
        if !self.in_town(place) {
            return at;
        }
        self.town.gate(roads::to(at, to)).map_or(at, |g| roads::add(at, self.town.net.at[g as usize]))
    }
    // the land the city can grow on: no road from one village to another runs across it
    pub(super) fn keeps_off(&self, p: (f32, f32)) -> bool {
        !self.town.net.rings.is_empty() && far(p, self.places[self.city()].at) < WIDE - 150.0
    }
    // the city on the morning of that day
    pub(super) fn plan_of(&self, today: i32) -> City {
        let city = self.city() as u32;
        let ends: Vec<u32> = self.links.iter().filter(|l| l.from < today).flat_map(|l| [(l.a, l.b), (l.b, l.a)]).filter(|l| l.0 == city).filter_map(|l| self.town.gate(roads::to(self.places[l.0 as usize].at, self.places[l.1 as usize].at))).collect();
        let mut c = self.town.show(today, &ends);
        // (what is not there yet, or no more, on that day)
        for u in &mut c.units {
            if u.firm != NONE && { let f = &self.firms[u.firm as usize]; f.from >= today || f.to < today } {
                u.firm = NONE;
            }
            if u.home != NONE && { let h = &self.homes[u.home as usize]; h.place == NONE || h.from >= today || h.to < today } {
                u.home = NONE;
            }
        }
        c
    }
    // does the plan say the same as the people
    pub(super) fn plan_wrong(&self, today: i32) -> Vec<(&'static str, usize)> {
        let place = self.city() as u32;
        if !self.in_town(place) {
            return vec![];
        }
        let c = self.plan_of(today);
        let (mut homes, mut firms) = (vec![0u32; self.homes.len()], vec![0u32; self.firms.len()]);
        c.units.iter().filter(|u| u.home != NONE).for_each(|u| homes[u.home as usize] += 1);
        c.units.iter().filter(|u| u.firm != NONE).for_each(|u| firms[u.firm as usize] += 1);
        let in_water = |l: &&crate::city::Lot| { let p = Plot { at: l.at, way: l.way, half: l.half }; (-2..3).any(|j| (-2..3).any(|i| self.land.spot_at(p.point(i as f32 * 0.5, j as f32 * 0.5)).wet())) };
        vec![
            ("homes of the city that are not in its plan, or twice", self.homes.iter().zip(&homes).filter(|(h, n)| **n != (h.place == place && h.to == ALIVE) as u32).count()),
            ("businesses of the city that have no rooms in its plan", (0..self.firms.len()).filter(|f| (firms[*f] > 0) != (self.firms[*f].to == ALIVE && self.in_rooms(*f as u32))).count()),
            ("things in the plan of the city that do not fit together", c.faults().len()),
            ("houses of the city in water", c.lots.par_iter().filter(in_water).count()),
        ]
    }
}
// what goes up, in words
fn named(form: u8) -> &'static str {
    match form {
        TOWER => "an office tower",
        OFFICE | OFFICES => "a house full of offices",
        STORE => "a large store",
        MALL => "a shopping centre",
        CAR_PARK => "a car park",
        _ => "a new house with shops and flats",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{grown::Town, Build};
    use crate::people::keep::Keep;
    // level land, good everywhere
    fn meadow() -> Land {
        let n = 4096;
        let height = ((40.0 - crate::ground::LW_LOW) / crate::ground::LW_STEP) as u16;
        let none = || Field::new(1, 0.0);
        Land { high: Field::new(n, 40.0), wet: none(), crop: none(), site: Field::new(N, 1.0), coast: vec![], river: vec![], warm: none(), rain: none(), tint: vec![], way: none(), steep: none(), dug: vec![], seed: 1, levels: vec![[height, 0]; n * n], nodes: vec![0; n * n] }
    }
    // the whole of a city by rough numbers: nothing stands in anything else, it is the same every time, and on every day of its life it was a city
    #[test]
    fn a_city_grows_and_fits_together() {
        let land = meadow();
        let at = (900.0, 1200.0);
        let t = Town::rough(&land, at, 4, YEARS);
        let kept = |t: &Town| { let mut o = vec![]; t.put(&mut o); o };
        assert!(kept(&t) == kept(&Town::rough(&land, at, 4, YEARS)), "not the same twice");
        assert_eq!(Town::get(&mut kept(&t).as_slice()).map(|t| kept(&t)), Some(kept(&t)), "not the same when it is read again");
        assert!(t.net.faults().is_empty(), "{:?}", t.net.faults());
        let mut lots = 0;
        for ad in [1760, 1850, 1910, 1955, 1990, FIRST + YEARS - 1] {
            let c = t.show((ad - FIRST) * YEAR + 1, &t.gates());
            assert!(c.faults().is_empty(), "in {ad}: {:?}", c.faults());
            assert!(c.lots.len() > lots, "{} buildings in {ad}, {lots} before", c.lots.len());
            assert!(c.lots.iter().all(|l| l.year as i32 <= ad), "something stood in {ad} that was built later");
            lots = c.lots.len();
        }
        let c = t.show(YEARS * YEAR, &t.gates());
        let has = |b: Build| c.lots.iter().filter(|l| l.build == b).count();
        assert!(lots > 2500 && has(Build::Tower) > 0 && has(Build::Works) > 100 && has(Build::Station) == 1 && c.streets.iter().any(|s| s.class == crate::city::Class::Motorway), "{lots} buildings");
        // and what one walks past is not all empty: a shop nobody wants becomes a flat in time
        let ground: Vec<bool> = c.units.iter().filter(|u| u.storey == 0 && c.lots[u.lot as usize].build == Build::Mixed).map(|u| u.home == NONE && u.firm == NONE).collect();
        let empty = ground.iter().filter(|e| **e).count();
        println!("{empty} of {} ground floors under flats are empty", ground.len());
        assert!(empty * 3 < ground.len(), "{empty} of {} ground floors under flats are empty", ground.len());
        // what was old and low in the middle went for something else, and the books know why
        let went = t.houses.iter().filter(|h| h.after != u32::MAX && h.why != crate::city::grown::Why::Home).count();
        assert!(went > 50, "{went} houses stand where another one was");
    }
}
