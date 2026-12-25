// Fire. It begins in one house, at a hearth or a candle, and goes from there to those beside it and over the street: far while they are of timber and
// thatch and there are only buckets, hardly ever once there are brick walls, water in the streets and a brigade. Whoever lived there has to look for
// another home, whoever owned it has lost it, and the ground is free for something else.
use super::homes::Got;
use super::lives::{thing, GRIEF};
use super::*;
use crate::city::build::{CHURCH, STATION};

// what burns as one: a house, and who lives and works in it
struct Wood {
    id: u32, // in the city the house, in a village the plot
    homes: Vec<u32>,
    firms: Vec<u32>,
}

impl Sim<'_> {
    // One that gets out of the room it began in: the more hearths, the more often. (After those who died of a sickness this year: nobody loses a home
    // when they are dead)
    pub(super) fn fires(&mut self) {
        for p in 0..self.places.len() {
            let mut d = self.dice(0xf12d, p as u32, self.year);
            let pop = self.places[p].pop;
            if self.places[p].to == ALIVE && pop >= 40 && d.luck((lerp(0.0035, 0.0006, self.era(120, 260)) * pop as f32 / 120.0).min(0.5)) {
                self.burns(p as u32, self.now() + 20 + d.below(320) as i32);
            }
        }
    }
    fn burns(&mut self, place: u32, day: i32) {
        let town = self.in_town(place);
        let there = |h: &u32| { let h = &self.homes[*h as usize]; h.place == place && h.to == ALIVE };
        let mut all: Vec<Wood> = if town {
            let in_it = |h: &crate::city::grown::House, home: bool| { let mut l: Vec<u32> = h.rooms.iter().map(|r| &self.town.rooms[*r as usize]).filter(|r| r.home == home && r.who != NONE).map(|r| r.who).collect(); l.sort_unstable(); l.dedup(); l };
            // (a church and the station are of stone)
            self.town.standing().filter(|h| h.1.from < day && !matches!(h.1.form, CHURCH | STATION)).map(|(k, h)| Wood { id: k as u32, homes: in_it(h, true).into_iter().filter(there).collect(), firms: in_it(h, false) }).collect()
        } else {
            (0..self.homes.len() as u32).filter(there).filter(|h| self.homes[*h as usize].plot != NONE).map(|h| Wood { id: self.homes[h as usize].plot, homes: vec![h], firms: vec![] }).collect()
        };
        // Where somebody has something else to do on that day or later in the year, or there are only children, they put it out in time
        let busy = |h: &u32| { let h = &self.homes[*h as usize]; h.from.max(h.since).max(h.free) >= day || h.who.iter().any(|q| self.all[*q as usize].busy >= day) || !h.who.is_empty() && h.who.iter().all(|q| self.age(*q, day) < 18.0) };
        all.retain(|w| !w.homes.iter().any(busy));
        let first: Vec<usize> = (0..all.len()).filter(|k| !all[*k].homes.is_empty()).collect();
        if first.is_empty() {
            return;
        }
        let start = first[self.dice(0xf12f, place, self.year).below(first.len())];
        // from wall to wall, and over a street or a yard
        let (beside, over) = (lerp(0.42, 0.06, self.era(110, 230)), lerp(0.05, 0.0, self.era(110, 200)));
        let catches = |a: u32, b: u32| {
            let near = if town {
                let (x, y) = (&self.town.houses[a as usize], &self.town.houses[b as usize]);
                if x.ground().meets(&y.ground(), 2.0) { beside } else if x.ground().meets(&y.ground(), 17.0) { over } else { 0.0 }
            } else {
                // (a village grows plot by plot: those with the next numbers are close by)
                match a.abs_diff(b) { 0 | 1 => beside, 2..=4 => over, _ => 0.0 }
            };
            near > 0.0 && unit(hash2(a as i32, b as i32, hash2(place as i32, self.year, 0xf130))) < near
        };
        // it burns for a night
        let (mut burnt, mut now) = (vec![start], vec![start]);
        for _ in 0..12 {
            let next: Vec<usize> = (0..all.len()).filter(|k| !burnt.contains(k) && now.iter().any(|a| catches(all[*a].id, all[*k].id))).collect();
            burnt.extend(&next);
            now = next;
        }
        burnt.sort_unstable();
        let houses: Vec<u32> = burnt.iter().map(|k| all[*k].id).collect();
        let homes: Vec<u32> = burnt.iter().flat_map(|k| all[*k].homes.iter().copied()).collect();
        let mut firms: Vec<u32> = burnt.iter().flat_map(|k| all[*k].firms.iter().copied()).collect();
        firms.sort_unstable();
        firms.dedup();
        // not everybody gets out
        let who: Vec<u32> = homes.iter().flat_map(|h| self.homes[*h as usize].who.iter().copied()).collect();
        let mut dead = 0;
        for p in who {
            if self.dice(0xf131, self.key(p), self.year).luck(0.035 * self.weak(p, day)) {
                self.die(p, day, Cause::Fire);
                dead += 1;
            }
        }
        self.estate.vacant[place as usize].retain(|h| !homes.contains(h));
        if town {
            firms.iter().for_each(|f| self.town.moves_out(*f, day));
            houses.iter().for_each(|h| self.town.pulled_down(*h, day));
        }
        for h in &homes {
            let who = self.homes[*h as usize].who.clone();
            if let Some(head) = who.iter().copied().find(|q| self.age(*q, day) >= 18.0).or(who.first().copied()) {
                for q in who.iter().copied().filter(|q| self.age(*q, day) >= 8.0).collect::<Vec<_>>() {
                    self.mark(q, GRIEF, thing("fire"), 0.45, day, NONE, "lost their home in the fire", NONE);
                }
                let to = self.roof(place, &who, day, self.key(head));
                self.shift(&who, to, day);
            }
            self.homes[*h as usize].to = day;
            self.gets(*h, NONE, day, 0.0, Got::Burnt);
            if !town {
                self.free(place, self.homes[*h as usize].plot);
            }
            self.estate.vacant[place as usize].retain(|x| x != h);
        }
        for f in &firms {
            self.rooms_for(*f, self.firms[*f as usize].staff.len() as f32 * 1.1, day);
        }
        // (one house in a city is not news)
        let many = homes.len();
        if !town || many > 2 || dead > 0 {
            let road = if town { format!("{} in ", self.town.roads[self.town.houses[all[start].id as usize].road as usize].name) } else { String::new() };
            let dead = if dead == 0 { "Nobody dies.".to_string() } else { format!("{dead} {}.", one(dead, "dies", "die")) };
            let work = if firms.is_empty() { String::new() } else { format!(" {} {} to look for other rooms.", firms.len(), one(firms.len(), "business has", "businesses have")) };
            self.say(day, 0.7 + (many as f32 / 30.0).min(1.3), place, NONE, format!("Fire destroys {many} {} in {road}{}. {dead}{work}", one(many, "home", "homes"), self.places[place as usize].name));
        }
    }
}
