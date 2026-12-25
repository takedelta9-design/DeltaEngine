// Why the city is as large as it is. The villages live on their fields. The city lives on what the rest of the country wants of it, and on the ways
// there are to bring it there: at first cloth, timber and whatever a boat can carry, then iron and engines by the railway, later learning, medicine
// and offices. Whoever works for that has a family, and they all want bread, shoes, a school and a doctor: so for every one who works for others
// some more can live here. As long as there is work for more than there are, people come from elsewhere. What the country buys is given, period by period (BUYS): how much of it
// a city gets, and so how large it becomes, is for its land, its harbour, its railway and its motorway to say.
use super::keep::keep;
use super::trades::*;
use super::*;

// What the country buys of a town of the usual kind, in what one worker makes in a year: around 1727, 1777, 1827, 1877, 1927, 1977 and today
const BUYS: [(usize, [f32; 7]); 17] = [
    (FISH, [2.0, 20.0, 40.0, 80.0, 90.0, 60.0, 20.0]),
    (TIMBER, [3.0, 30.0, 60.0, 90.0, 70.0, 30.0, 10.0]),
    (STONE, [0.0, 10.0, 40.0, 110.0, 120.0, 60.0, 20.0]),
    (ORE, [0.0, 10.0, 40.0, 130.0, 150.0, 70.0, 0.0]),
    (COAL, [0.0, 0.0, 60.0, 260.0, 380.0, 180.0, 0.0]),
    (CLOTH, [2.0, 45.0, 260.0, 700.0, 620.0, 240.0, 60.0]),
    (TOOLS, [0.0, 15.0, 110.0, 480.0, 800.0, 560.0, 260.0]),
    (FURNITURE, [0.0, 10.0, 45.0, 130.0, 230.0, 240.0, 120.0]),
    (DRINK, [0.0, 15.0, 50.0, 110.0, 130.0, 120.0, 90.0]),
    (MACHINES, [0.0, 0.0, 30.0, 420.0, 1650.0, 2700.0, 1950.0]),
    (MEDICINE, [0.0, 0.0, 10.0, 40.0, 150.0, 520.0, 950.0]),
    (SHOPS, [1.0, 15.0, 50.0, 110.0, 220.0, 420.0, 540.0]),
    (INNS, [1.0, 8.0, 25.0, 50.0, 90.0, 210.0, 500.0]),
    (CARE, [0.0, 0.0, 10.0, 40.0, 130.0, 460.0, 860.0]),
    (SCHOOL, [0.0, 0.0, 5.0, 20.0, 60.0, 130.0, 160.0]),
    (HAULAGE, [2.0, 25.0, 90.0, 260.0, 470.0, 620.0, 640.0]),
    (OFFICES, [0.0, 2.0, 25.0, 110.0, 380.0, 1300.0, 2800.0]),
];
const STUDY: [f32; 7] = [0.0, 0.0, 0.0, 90.0, 190.0, 520.0, 860.0]; // what a university brings, once there is one

// the ways that lead there, and what the city has got: the year of each, 0: not yet
#[derive(Clone, Default)]
pub struct Ways {
    pub rail: i32,
    pub study: i32,
    pub fast: i32,   // the motorway
    pub served: f32, // how much work there is in what goes out, over the last years
}
keep!(Ways { rail, study, fast, served });

impl Sim<'_> {
    // the first place of the region: the one that becomes the city
    pub(super) fn city(&self) -> usize {
        self.regions[0].first as usize
    }
    // 0 far from any water one can load a ship on, 1 at the sea
    fn harbour(&self, at: (f32, f32)) -> f32 {
        let c = cell(at, N);
        if self.land.coast[c] { return 1.0 }
        let wide = (-4..=4).flat_map(|j| (-4..=4).map(move |i| (i, j))).map(|(i, j)| self.land.wet.v[cell((at.0 + i as f32 * 64.0, at.1 + j as f32 * 64.0), 4096)]).filter(|w| *w < 1.0).fold(0.0, f32::max) * 200.0;
        0.75 * step(8.0, 40.0, wide)
    }
    // how much of each ware others want of the city this year
    pub(super) fn calls(&self) -> [f32; W] {
        let mut o = [0.0; W];
        let p = &self.places[self.city()];
        let since = |y: i32, long: f32| if y == 0 { 0.0 } else { ((self.year - y + 1) as f32 / long).min(1.0) };
        let (rail, fast, ship) = (since(self.year.min(self.ways.rail), 1.0).min(since(self.ways.rail, 12.0)), since(self.ways.fast, 10.0), self.harbour(p.at));
        // by cart it gets dearer with every mile
        let heavy = (0.45 + 0.35 * ship + 0.45 * rail + 0.12 * fast) / if self.year < 120 { 0.75 } else { 1.15 };
        let light = 0.80 + 0.08 * ship + 0.12 * rail + 0.10 * fast;
        for (w, l) in &BUYS {
            let kind = TRADES.iter().position(|t| t.ware == *w).unwrap();
            let suits = match *w {
                FISH | STONE | ORE | COAL | TIMBER => (p.suits[kind] * 1.1 - 0.15).max(0.0),
                TOOLS | MACHINES => 0.75 + 0.20 * p.suits[MINE].min(1.0) + 0.20 * p.suits[COLLIERY].min(1.0),
                _ => 1.0,
            };
            o[*w] = over(l, 1.0, YEARS as f32, self.year) * suits * if WARES[*w].goods || *w == HAULAGE { heavy } else { light };
        }
        o[SCHOOL] += over(&STUDY, 1.0, YEARS as f32, self.year) * since(self.ways.study, 15.0);
        o
    }
    // For everybody who works for others so many live here: they themselves, their families, and those they buy from
    pub(super) fn mouths(&self) -> f32 {
        over(&[4.0, 4.4, 5.0, 5.4, 5.5, 5.5, 5.4], 1.0, YEARS as f32, self.year)
    }
    // what has to be there before it can come: people enough for it
    pub(super) fn ways(&mut self) {
        if self.year > YEARS {
            return;
        }
        let at = self.city();
        let (pop, name) = (self.places[at].pop, self.places[at].name.clone());
        let mut d = self.dice(0x3a15, at as u32, self.year);
        let day = self.now() + 60 + d.below(240) as i32;
        // (without room for a station there is none: they try again next year)
        if self.ways.rail == 0 && self.year >= 113 && pop >= 2500 && d.luck(0.16) && self.town.rail_comes(self.land, day, self.year).is_some() {
            self.ways.rail = self.year;
            self.say(day, 3.0, at as u32, NONE, format!("The first train comes into {name}. What took a week by cart is a morning's journey now."));
        }
        if self.ways.study == 0 && self.year >= 140 && pop >= 11_000 && d.luck(0.12) {
            self.ways.study = self.year;
            self.say(day, 2.4, at as u32, NONE, format!("{name} gets a university. The first students look for rooms."));
        }
        if self.ways.fast == 0 && self.year >= 234 && pop >= 20_000 && d.luck(0.2) {
            self.ways.fast = self.year;
            self.town.motorway_comes(self.year);
            self.say(day, 2.2, at as u32, NONE, format!("The motorway reaches {name}. It runs round the edge of the city."));
        }
    }
    // More work than people: they come from elsewhere, families and those who try their luck alone
    pub(super) fn ships(&mut self) {
        let at = self.city();
        let (pop, room) = (self.places[at].pop as f32, self.places[at].room);
        let mut d = self.dice(0x5419, 0, self.year);
        if self.year < 3 || pop < 1.0 || self.places[at].to != ALIVE {
            return;
        }
        let idle = self.places[at].market.idle;
        let many = ((room - pop) * 0.11).min(pop * 0.032 + 14.0) * d.range(0.6, 1.4) * (1.25 - 5.0 * idle).clamp(0.15, 1.0);
        let mut many = many as i32;
        let mut came = 0;
        while many > 0 {
            let folk = if d.luck(lerp(0.75, 0.5, self.era(60, 250))) { self.regions[0].folk } else { d.below(FOLKS.len()) };
            let day = self.now() + 5 + d.below(YEAR as usize - 30) as i32;
            let n = self.comes(at as u32, folk, day, &mut d);
            (many, came) = (many - n as i32, came + n);
        }
        if came >= 400 && self.year % 7 == 0 {
            let t = format!("{} people have come to {} this year to work there.", thousands(came), self.places[at].name);
            self.say(self.now() + YEAR - 1, 0.9, at as u32, NONE, t);
        }
    }
    // One household that comes from elsewhere, and where it finds a roof: something to let, else they put one up. How many they are
    fn comes(&mut self, place: u32, folk: usize, day: i32, d: &mut Dice) -> usize {
        let start = self.all.len();
        let by = d.next() as u32;
        let alone = d.luck(lerp(0.35, 0.68, self.era(90, 240)));
        let home = self.to_let(place, day, if alone { 1 } else { 4 }, by);
        let new = home.is_none();
        self.estate.vacant[place as usize].retain(|h| Some(*h) != home);
        let home = home.unwrap_or_else(|| self.new_home(place, day, by, if alone { 1 } else { 4 }, 1.0));
        let head = self.household(folk, home, day, alone, d);
        if new { self.first_in(home, head, day) } else { self.lets(home, head, day) }
        for p in start..self.all.len() {
            self.tell(day, Kind::Came, p as u32, NONE, place);
        }
        self.all.len() - start
    }
}
