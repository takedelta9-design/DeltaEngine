// The city as it grows: what lies there, what has been built, who is in it. The simulation (people/) asks it for a roof or for rooms to work in and
// tells it who leaves; it decides where that is, and what has to be put up for it. Metres from the middle of the market, x east, z south.
use super::lay::Ground;
use super::net::*;
use super::{Build, Zone};
use crate::beasts::Dice;
use crate::people::keep::{keep, keep_one_of};
use crate::people::roads;
use crate::people::town::Plot;
use std::collections::{HashMap, HashSet};

// what a piece of land between the streets is for
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Use { Field, Water, Square, Block, Park, Sport }
#[derive(Clone)]
pub struct Piece {
    pub is: Use,
    pub quarter: u32,
    pub houses: Vec<u32>, // that stand there now
    pub gone: Vec<u32>,   // and that did once
    pub full: u64,        // the forms (build.rs) there is no room for any more
    pub good: f32,        // the share of it one can build on
}
impl Default for Piece {
    fn default() -> Self {
        Piece { is: Use::Field, quarter: NONE, houses: vec![], gone: vec![], full: 0, good: 1.0 }
    }
}
#[derive(Clone)]
pub struct Quarter {
    pub zone: Zone,   // what it was laid out for
    pub name: String,
    pub opened: i32,  // the year, 0: still fields
    pub at: P,
    pub far: f32,     // from the market
    pub road: f32,    // the same along the main roads, where the better ones count for less
    pub sold: f32,    // how gladly those it belongs to give it away for streets; far below 0: not as long as there is other land
    pub good: f32,
    pub tilt: f32,
    pub by: u8,       // what it lies at: 1 river, 2 sea or lake, 4 railway, 8 motorway, 16 a main road, 32 an old village
    pub near: Vec<u32>, // the quarters next to it
}
#[derive(Clone, Default)]
pub struct Road {
    pub way: u8,
    pub name: String,
    pub from: P,          // the end the numbers begin at
    pub taken: HashSet<u16>,
}
#[derive(Clone)]
pub struct House {
    pub build: Build,
    pub piece: u32,
    pub road: u32,
    pub number: u16,
    pub at: P,
    pub way: f32,
    pub half: P,
    pub yard: P,
    pub storeys: u8,
    pub high: f32,
    pub from: i32, // days
    pub to: i32,
    pub key: u32,
    pub form: u8,
    pub rooms: Vec<u32>,
    pub after: u32, // the house that was pulled down for it, or fell down here before
    pub why: Why,   // it was built
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Why { Home, Work, Worn, Offices, Denser, Lasting }
// a home or a place to work
#[derive(Clone)]
pub struct Room {
    pub house: u32,
    pub storey: u8,
    pub slot: u8,
    pub of: u8,
    pub home: bool,
    pub space: f32, // square metres
    pub who: u32,   // the home or the business
    pub since: i32, // the day it was taken
    pub free: i32,  // the day it was left
    pub was: u32,   // by whom
}
#[derive(Clone, Default)]
pub struct Town {
    pub at: P, // of its middle in the world
    pub seed: u32,
    pub name: String,
    pub ground: Ground,
    pub net: Net,
    pub roads: Vec<Road>,
    pub pieces: Vec<Piece>, // as many as the net has rings
    pub quarters: Vec<Quarter>,
    pub houses: Vec<House>,
    pub rooms: Vec<Room>,
    pub water: Vec<(P, f32)>, // the middle of the river, and half its width
    pub villages: Vec<P>,         // that lay round the town before it grew
    pub rail: Vec<P>,
    pub fast: Vec<P>,
    pub station: P,
    pub spare: f32, // the share of the homes nobody lives in
    pub made: Vec<f32>,             // homes built lately, by the way of living (build.rs)
    pub firms: HashMap<u32, Vec<u32>>, // the rooms each business has
    pub called: HashSet<String>,    // names there are already
    pub fame: Vec<String>,          // whom a street can be called after
}
keep_one_of!(Use: Field, Water, Square, Block, Park, Sport);
keep_one_of!(Zone: Core, Offices, Shops, OldTown, Flats, Terraces, Villas, Works, Harbour, Campus, Green);
keep_one_of!(Build: Tower, Office, Flats, Mixed, Terrace, Villa, Shop, Market, Mall, Hotel, School, Hospital, Civic, Station, Works, Storage, CarPark, Worship, Leisure);
keep_one_of!(Why: Home, Work, Worn, Offices, Denser, Lasting);
keep!(Piece { is, quarter, houses, gone, full, good });
keep!(Quarter { zone, name, opened, at, far, road, sold, good, tilt, by, near });
keep!(Road { way, name, from, taken });
keep!(House { build, piece, road, number, at, way, half, yard, storeys, high, from, to, key, form, rooms, after, why });
keep!(Room { house, storey, slot, of, home, space, who, since, free, was });
keep!(Town { at, seed, name, ground, net, roads, pieces, quarters, houses, rooms, water, villages, rail, fast, station, spare, made, firms, called, fame });

pub const STANDS: i32 = i32::MAX;
// from the middle of the street to the kerb, how wide the pavement is, the lanes, and whether cars stand at the kerb
pub fn measures(w: Way) -> (f32, f32, [u8; 2], bool) {
    match w {
        Way::Motorway => (11.0, 0.0, [2, 2], false),
        Way::Avenue => (8.6, 3.8, [2, 2], true),
        Way::Street => (5.3, 2.6, [1, 1], true),
        Way::Lane => (2.3, 1.2, [1, 0], false),
        _ => (0.0, 0.0, [0, 0], false),
    }
}
// how far from the middle of it a building stays
pub fn room_beside(w: Way) -> f32 {
    let m = measures(w);
    match w { Way::Rail => 13.0, Way::River => 4.0, Way::Shore => 9.0, Way::Field => 2.0, Way::Motorway => 24.0, _ => m.0 + m.1 }
}

impl Town {
    // the pieces the net has got since then are of the same kind as those they were cut from
    pub fn sync(&mut self) {
        self.pieces.resize_with(self.net.rings.len(), Piece::default);
    }
    pub fn dice_of(&self, what: u64, when: i32) -> Dice {
        Dice::new(self.seed as u64 ^ 0xc17_0000 ^ what, what << 32 | when as u64)
    }
    pub fn road(&mut self, way: Way, _year: i32) -> u32 {
        self.roads.push(Road { way: way as u8, ..Default::default() });
        self.roads.len() as u32 - 1
    }
    // a house on the ground of the world
    pub fn whole(&self, h: &House) -> Plot {
        Plot { at: roads::add(self.at, h.at), way: h.way, half: h.half }
    }
    // and one room of it: its part of the front
    pub fn spot(&self, r: u32) -> Plot {
        let r = &self.rooms[r as usize];
        let p = self.whole(&self.houses[r.house as usize]);
        let of = r.of.max(1) as f32;
        Plot { at: p.point((r.slot as f32 * 2.0 + 1.0) / of - 1.0, 0.0), half: (p.half.0 / of, p.half.1), ..p }
    }
    // the end of the main road that leads out that way
    pub fn gate(&self, to: P) -> Option<u32> {
        let u = unit(to);
        let s = |i: &u32| dot(unit(self.net.at[*i as usize]), u);
        self.gates().into_iter().max_by(|a, b| s(a).total_cmp(&s(b)).then(b.cmp(a)))
    }
    pub fn standing(&self) -> impl Iterator<Item = (usize, &House)> {
        self.houses.iter().enumerate().filter(|h| h.1.to == STANDS)
    }
}
