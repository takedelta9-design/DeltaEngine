// What the day will bring, for whoever stands in the middle of it: who marries today and who moves, and what is being built. The year is worked out
// ahead (living.rs), so it is known; in the book itself nobody hears of it before it has been. Nothing here is kept in a world.
use super::book::{Book, Spot};
use super::*;

pub const BUILDS: i32 = 60; // days a house takes, about

#[derive(Clone, Default)]
pub struct Ahead {
    pub weds: Vec<(u32, u32)>,       // who marries today
    pub moves: Vec<(u32, u32, u32)>, // who goes to live elsewhere today, out of which home (NONE: from abroad) and into which
    pub sites: Vec<Site>,            // what is being built, and what will be begun before the year is over
    pub stints: Vec<Stint>,          // who mends somebody's house today
}
// a building that does not stand yet
#[derive(Clone, Debug)]
pub struct Site {
    pub home: u32, // which one it will be: a home, or
    pub firm: u32, // a business
    pub spot: Spot, // from: the day it is done
    pub begun: i32,
    pub trade: usize, // of a business
    pub size: u32,    // for how many
    pub who: Vec<u32>, // whom it is for
    pub by: u32, // the business that builds it. NONE: they do it themselves
    pub over: i32, // from this day on nobody builds there any more: whoever it was for is dead. ALIVE: it goes on
}
// somebody mends a home: from which day to which
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stint {
    pub who: u32,
    pub home: u32,
    pub card: u32, // what as: its number among the jobs
    pub from: i32,
    pub to: i32,
}
impl Sim<'_> {
    // self: the whole year; `then`: how it stands this morning, b: the book of that
    pub(super) fn ahead(&self, then: &Sim, laid: &town::Laid, b: &Book) -> Ahead {
        let today = b.today;
        let alive = |p: u32| then.all[p as usize].died == ALIVE && b.known(p);
        let weds = self.events.iter().filter(|e| e.kind == Kind::Wed && e.day == today && alive(e.a) && alive(e.b)).map(|e| (e.a, e.b)).collect();
        let mut moves: Vec<(u32, u32, u32)> = vec![];
        for w in self.went.iter().filter(|w| w.0 == today && self.all[w.1 as usize].born < today) {
            // (whoever moves twice in a day goes to the last one)
            moves.retain(|m| m.0 != w.1);
            let from = if (w.1 as usize) < then.all.len() { then.all[w.1 as usize].home } else { NONE };
            if from != w.2 && (from == NONE || alive(w.1)) {
                moves.push((w.1, from, w.2));
            }
        }
        // ---- what is built. Nothing is known of next year yet: a house that is done in January goes up fast
        let start = self.now();
        let builder = |place: u32, key: u32| self.estate.builders.get(place as usize).filter(|l| !l.is_empty()).map_or(NONE, |l| l[key as usize % l.len()]);
        let site = |plot: &town::Plot, place: u32, from: i32, half: (f32, f32), key: u32| {
            let long = BUILDS + (hash(key ^ 0x517e) % 21) as i32 - 10 + (half.0 * half.1 / 4.0) as i32;
            let (at, way) = (b.near(self.packed(place, plot.at), place), round(plot.way) as f32 / 65536.0 * std::f32::consts::TAU);
            (Spot { place, at, way, half, from, to: ALIVE }, (from - long).max(start))
        };
        let mut sites: Vec<Site> = vec![];
        // in the city a site is a whole house, with all the homes and businesses there will be in it. (Where an old one has to go first it stands until
        // the new one does: there is nothing to see of that yet)
        let mut whole: HashMap<u32, usize> = HashMap::new();
        let house = |place: u32, room: u32| -> Option<(u32, town::Plot, bool)> {
            let r = self.town.rooms.get(room as usize).filter(|_| self.in_town(place))?;
            let h = &self.town.houses[r.house as usize];
            let old = h.after != NONE && self.town.houses[h.after as usize].to > h.from - BUILDS;
            Some((r.house, self.town.whole(h), h.from >= today && !old))
        };
        for (k, h) in self.homes.iter().enumerate().filter(|h| h.1.from >= today && h.1.to == ALIVE) {
            let of = house(h.place, h.plot);
            let mut at = (&laid.homes[k], town::home_size(k as u32), h.from);
            if let Some((id, plot, new)) = &of {
                if !new {
                    continue;
                }
                if let Some(i) = whole.get(id) {
                    let more = self.went.iter().filter(|w| w.2 == k as u32 && w.0 <= h.from + 1 && self.all[w.1 as usize].born < today && alive(w.1)).map(|w| w.1);
                    let who: &mut Vec<u32> = &mut sites[*i].who;
                    who.extend(more);
                    who.dedup();
                    continue;
                }
                whole.insert(*id, sites.len());
                at = (plot, plot.half, self.town.houses[*id as usize].from);
            }
            let (spot, begun) = site(at.0, h.place, at.2, at.1, h.key);
            let mut who: Vec<u32> = self.went.iter().filter(|w| w.2 == k as u32 && w.0 <= h.from + 1 && self.all[w.1 as usize].born < today && alive(w.1)).map(|w| w.1).collect();
            who.dedup();
            sites.push(Site { home: k as u32, firm: NONE, spot, begun, trade: 0, size: 0, who, by: if h.built { builder(h.place, h.key) } else { NONE }, over: ALIVE });
        }
        for (k, f) in self.firms.iter().enumerate().filter(|f| f.1.from >= today && f.1.to == ALIVE) {
            let size = laid.built.get(k).copied().unwrap_or(f.peak);
            let of = if self.in_rooms(k as u32) { house(f.place, f.plot) } else { None };
            let mut at = (&laid.firms[k], town::firm_size(size), f.from);
            if let Some((id, plot, new)) = &of {
                if !new || whole.contains_key(id) {
                    continue;
                }
                whole.insert(*id, sites.len());
                at = (plot, plot.half, self.town.houses[*id as usize].from);
            }
            let (spot, begun) = site(at.0, f.place, at.2, at.1, f.key);
            let who = if f.founder != NONE && alive(f.founder) { vec![f.founder] } else { vec![] };
            sites.push(Site { home: NONE, firm: k as u32, spot, begun, trade: f.kind as usize, size, who, by: builder(f.place, f.key), over: ALIVE });
        }
        // what was begun for somebody who has been killed since stays as it is until the year is over (fallen.rs)
        for (k, from, day) in self.lives.unbuilt.iter().filter(|u| u.1 >= start && today > u.2) {
            let (f, k) = (&self.firms[*k as usize], *k as usize);
            let size = laid.built.get(k).copied().unwrap_or(f.peak).max(1);
            let (spot, begun) = site(&laid.firms[k], f.place, *from, town::firm_size(size), f.key);
            if begun <= *day {
                sites.push(Site { home: NONE, firm: k as u32, spot, begun, trade: f.kind as usize, size, who: vec![f.founder], by: builder(f.place, f.key), over: day + 1 });
            }
        }
        let stints = self.lives.stints.iter().filter(|s| s.from <= today && today < s.to && alive(s.who) && then.homes[s.home as usize].place != NONE).copied().collect();
        Ahead { weds, moves, sites, stints }
    }
}
