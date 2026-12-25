// The houses of the city, as the books have them: which street, how high, since when, and what stood there before. Lives go on in homes and
// businesses; a house has several of them, one over the other. How it looks on the ground is in city.bin (../city.rs).
use super::book::{ad, Book};
use super::*;
use crate::city::grown::Why as For;
use crate::city::Build;

// one house: its columns in people.bin, in this order: from, to; street and number; what it is, its storeys and why it was built; what stood there
// before; half as wide and as deep, in decimetres
pub(super) const COLS: usize = 6;
#[derive(Clone, Copy, Debug)]
pub struct Stood {
    pub road: u32,
    pub number: u32,
    pub build: Build,
    pub storeys: u32,
    pub why: For,
    pub from: i32,
    pub to: i32,
    pub after: u32, // the one that was pulled down for it, or stood there once
    pub half: (f32, f32),
}
// which room of it: the storey, the how manyeth along the front, of so many
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room { pub house: u32, pub storey: u32, pub slot: u32, pub of: u32 }
const BUILDS: [Build; 19] = [Build::Tower, Build::Office, Build::Flats, Build::Mixed, Build::Terrace, Build::Villa, Build::Shop, Build::Market, Build::Mall, Build::Hotel, Build::School, Build::Hospital, Build::Civic, Build::Station, Build::Works, Build::Storage, Build::CarPark, Build::Worship, Build::Leisure];
const WHYS: [For; 6] = [For::Home, For::Work, For::Worn, For::Offices, For::Denser, For::Lasting];

impl Sim<'_> {
    // the rooms of these, two columns
    pub(super) fn room_columns(&self, rooms: &[u32]) -> Vec<u32> {
        let t = &self.town;
        let of = |r: &u32| t.rooms.get(*r as usize);
        rooms.iter().map(|r| of(r).map_or(NONE, |r| r.house)).chain(rooms.iter().map(|r| of(r).map_or(0, |r| r.storey as u32 | (r.slot as u32) << 8 | (r.of as u32) << 16))).collect()
    }
    pub(super) fn house_columns(&self, today: i32) -> Vec<u32> {
        let l = &self.town.houses;
        let dm = |v: f32| (v * 10.0).round() as u32;
        let cols: [&dyn Fn(&crate::city::grown::House) -> u32; COLS] = [
            &|h| h.from as u32,
            &|h| if h.to >= today { ALIVE } else { h.to } as u32,
            &|h| h.road | (h.number as u32) << 16,
            &|h| h.build as u32 | (h.storeys as u32) << 8 | (h.why as u32) << 16,
            &|h| h.after,
            &|h| dm(h.half.0) | dm(h.half.1) << 16,
        ];
        cols.iter().flat_map(|c| l.iter().map(c)).collect()
    }
}
impl Book {
    // where in the city a home is, or the first room of a business: None in the villages and outside
    pub fn room_of(&self, h: u32) -> Option<Room> {
        self.room(self.at.flat, self.homes, h)
    }
    pub fn rooms_of(&self, f: u32) -> Option<Room> {
        self.room(self.at.desk, self.firms, f)
    }
    fn room(&self, at: usize, n: usize, k: u32) -> Option<Room> {
        let (h, x) = (self.d[at + k as usize], self.d[at + n + k as usize]);
        (h != NONE).then_some(Room { house: h, storey: x & 255, slot: x >> 8 & 255, of: (x >> 16).max(1) })
    }
    pub fn stood(&self, house: u32) -> Stood {
        let c = |k: usize| self.d[self.at.house + k * self.houses + house as usize];
        let (place, what, half) = (c(2), c(3), c(5));
        Stood { road: place & 65535, number: place >> 16, build: BUILDS[(what & 255) as usize % BUILDS.len()], storeys: what >> 8 & 255, why: WHYS[(what >> 16) as usize % WHYS.len()], from: c(0) as i32, to: c(1) as i32, after: c(4), half: ((half & 65535) as f32 / 10.0, (half >> 16) as f32 / 10.0) }
    }
    pub fn address(&self, house: u32) -> String {
        let h = self.stood(house);
        let road = self.named.get(h.road as usize).map_or("", |s| s.as_str());
        if road.is_empty() { "a street without a name".into() } else { format!("{} {road}", h.number) }
    }
    // "on the second floor of 14 Mill Lane"
    pub(super) fn floor(&self, r: Room) -> String {
        let at = self.address(r.house);
        match r.storey {
            _ if matches!(self.stood(r.house).build, Build::Terrace | Build::Villa) || self.stood(r.house).storeys < 2 => format!("at {at}"),
            0 => format!("on the ground floor of {at}"),
            n => format!("on the {} floor of {at}", nth(n)),
        }
    }
    // when it was built, how high, and why what stood there before had to go
    pub(super) fn history(&self, house: u32) -> String {
        let h = self.stood(house);
        let high = if h.storeys > 1 { format!(", {} storeys high", h.storeys) } else { String::new() };
        let mut t = format!("The house is {} of {}{high}.", word(h.build), ad(h.from));
        if h.after != NONE {
            let old = self.stood(h.after);
            let what = format!("{} of {}", word(old.build), ad(old.from));
            t += &if old.to < h.from - YEAR {
                format!(" The ground had been free since {}, when {what} was gone.", ad(old.to))
            } else {
                match h.why {
                    For::Offices => format!(" Until then {what} stood there: more and more people worked at a desk, and the ground had become too dear for so small a house."),
                    For::Denser => format!(" Until then {what} stood there: the city had grown, and many more could live on the same ground."),
                    For::Worn => format!(" Until then {what} stood there: it was worn out, and nobody wanted to pay for it any more."),
                    _ => format!(" Until then {what} stood there."),
                }
            };
        }
        if h.to != ALIVE {
            t += &format!(" It was pulled down in {}.", ad(h.to));
        }
        t
    }
}
fn nth(n: u32) -> String {
    const L: [&str; 12] = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth", "eleventh", "twelfth"];
    L.get(n as usize - 1).map_or_else(|| format!("{n}{}", match (n % 10, n % 100) { (1, k) if k != 11 => "st", (2, k) if k != 12 => "nd", (3, k) if k != 13 => "rd", _ => "th" }), |s| s.to_string())
}
pub fn word(b: Build) -> &'static str {
    match b {
        Build::Tower => "an office tower",
        Build::Office => "an office building",
        Build::Flats => "a block of flats",
        Build::Mixed => "a house with shops and flats",
        Build::Terrace => "a terraced house",
        Build::Villa => "a house with a garden",
        Build::Shop => "a shop",
        Build::Market => "a market hall",
        Build::Mall => "a shopping centre",
        Build::Hotel => "a hotel",
        Build::School => "a school building",
        Build::Hospital => "a hospital building",
        Build::Civic => "a public building",
        Build::Station => "a station",
        Build::Works => "a works building",
        Build::Storage => "a warehouse",
        Build::CarPark => "a car park",
        Build::Worship => "a church",
        Build::Leisure => "a hall for sport and shows",
    }
}
