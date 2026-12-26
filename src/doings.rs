// What is out of the ordinary today: who marries, who is buried, who moves house, what is being built and whose roof is mended. The book of the
// day knows it (worldsim: people/ahead.rs); from that follow, for a whole day at once,
//   - parts: who has something to do with it, from which hour on, where and for what occasion. folk.rs lays them over their ordinary day
//   - grounds: places under the sky where people stand for it, each with a spot for everybody
//   - shows: what is to be seen of it (yards/works.rs). A thread makes that near the player; the picture only takes over what is ready
// Everything comes from the book alone: whoever goes away and comes back finds the same day
use crate::downtown::FLAT;
use crate::folk::{lies, numbers, Deed, Do, ADULT};
use crate::towns::{self, off, Plot, Solid, Towns};
use crate::yards::{self, works};
use crate::{build, inside, today, world};
use glam::{DVec2, Vec2};
use std::collections::{HashMap, HashSet};
use std::sync::{mpsc, Arc, Mutex};
use worldsim::people::ahead::Site;
use worldsim::people::book::Book;
use worldsim::people::trades::*;

const NONE: u32 = u32::MAX;
pub const GROUND: u32 = 1 << 29; // a Deed's house from here on is one of these places, not a building
// what the day asks of somebody: nothing out of the ordinary, mourning, a wedding, their own or somebody else's
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Dress { #[default] Own, Black, Bride, Groom, Best }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind { Site, Mend, Wedding, Burial, Dig, Load, Unload, Edge }
#[derive(Clone, Debug)]
pub struct Ground {
    pub kind: Kind,
    pub at: DVec2,
    pub who: Vec<u32>,           // in the order of their spots
    pub spots: Vec<(DVec2, f32)>, // where one stands, and which way one looks
    pub cart: Option<(DVec2, Vec2)>,
    pub mends: Option<(u32, bool)>, // which house, and whether its roof: where one stands is worked out when somebody comes near (it asks for the yard)
}
type Grounds = (Vec<Arc<Ground>>, HashMap<(Kind, u32, i32), u32>);
static GROUNDS: Mutex<Option<Grounds>> = Mutex::new(None);
pub fn ground(k: u32) -> Option<Arc<Ground>> {
    let n = k.checked_sub(GROUND)?;
    GROUNDS.lock().unwrap_or_else(|e| e.into_inner()).as_ref()?.0.get(n as usize).cloned()
}
// the same place keeps its number for as long as the game runs
fn keep(key: u32, day: i32, g: Ground) -> u32 {
    let mut l = GROUNDS.lock().unwrap_or_else(|e| e.into_inner());
    let (all, known) = l.get_or_insert_with(Default::default);
    let n = *known.entry((g.kind, key, day)).or_insert(all.len() as u32);
    let g = Arc::new(g);
    if n as usize == all.len() { all.push(g) } else { all[n as usize] = g }
    GROUND + n
}
fn mix(a: u32, b: u32) -> u32 {
    worldsim::grid::hash(a ^ b.wrapping_mul(0x9e37_79b9))
}
fn unit(a: u32, b: u32) -> f32 {
    (mix(a, b) >> 8) as f32 / 16_777_216.0
}
fn yaw(d: Vec2) -> f32 {
    d.x.atan2(d.y)
}
// (the yards stay as they are while the game runs: once is enough)
type Spots = Arc<Vec<(DVec2, f32)>>;
fn mend_spots(house: u32, roof: bool) -> Spots {
    static KNOWN: Mutex<Option<HashMap<(u32, bool), Spots>>> = Mutex::new(None);
    let known = || KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(l) = known().get_or_insert_with(Default::default).get(&(house, roof)) {
        return l.clone();
    }
    let l = Arc::new(towns::get().map_or(vec![], |t| works::mender_spots(t, &t.solids[house as usize], roof)));
    known().get_or_insert_with(Default::default).insert((house, roof), l.clone());
    l
}
impl Ground {
    // where somebody stands there, which way they look, and for how many seconds. turn: the how manieth spot they go to
    pub fn stand(&self, who: u32, turn: u32) -> (DVec2, f32, f32) {
        let late = self.mends.map(|m| mend_spots(m.0, m.1));
        let spots = late.as_deref().unwrap_or(&self.spots);
        let (n, m) = (spots.len(), self.who.len().max(1));
        if n == 0 {
            return (self.at, 0.0, f32::MAX);
        }
        let i = self.who.iter().position(|w| *w == who).unwrap_or(mix(who, 5) as usize % m);
        let luck = unit(who, turn);
        let (k, stay) = match self.kind {
            Kind::Wedding | Kind::Burial | Kind::Edge | Kind::Dig => (i % n, f32::MAX),
            // each has a stretch of their own
            Kind::Site | Kind::Mend => { let own = (n / m).max(1); ((i * own + (turn as usize * 5 + mix(who, 9) as usize) % own) % n, 16.0 + 34.0 * luck) }
            // from the cart to the door and back: the last spots are those at the door
            Kind::Load | Kind::Unload => { let cart = n.saturating_sub(2).max(1); (if turn % 2 == 0 { i % cart } else { (cart + i % 2).min(n - 1) }, 5.0 + 8.0 * luck) }
        };
        (spots[k].0, spots[k].1, stay)
    }
}

// ---------------------------------------------------------------- who has a part in it
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role { Couple, Guest, Mourner, Digger, Mover, Crew, Mender }
#[derive(Clone, Debug)]
pub struct Part {
    pub role: Role,
    pub dress: Dress,
    pub deeds: Vec<(f32, bool, Deed)>, // an hour, and whether they are there by then (else: they set out then)
    pub till: f32,                     // from then on the day goes on as ever
    pub swap: Option<(u32, u32)>,      // what they would do at the one they do at the other
    pub spare: Option<u32>,            // where they spend the hours in which they have nothing to do
    pub home: Option<u32>,             // where they live from `till` on
    pub away: Option<u32>,             // they are not of this place: they come from there, and go there
    pub about: [u32; 2],               // whom, or what
}
const PART: Part = Part { role: Role::Guest, dress: Dress::Own, deeds: vec![], till: 0.0, swap: None, spare: None, home: None, away: None, about: [NONE; 2] };

// a household on the move: its cart
#[derive(Clone, Debug)]
pub struct Haul {
    pub key: u32,
    pub puller: u32,
    pub places: [u32; 2],
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub go: f32,
    pub there: f32,
}
pub const LOADS: f32 = 8.4; // from this hour on
const UNLOADS: f32 = 1.5; // hours
impl Haul {
    pub fn load(&self, hour: f32) -> f32 {
        if hour < self.go { ((hour - LOADS) / (self.go - LOADS - 0.1)).clamp(0.0, 1.0) } else { 1.0 - ((hour - self.there - 0.1) / UNLOADS).clamp(0.0, 1.0) }
    }
    // where it stands when nobody pulls it
    pub fn parked(&self, hour: f32) -> Option<(DVec2, Vec2)> {
        let g = if hour < self.go { self.old } else if hour >= self.there { self.new } else { None };
        ground(g?)?.cart
    }
}

// ---------------------------------------------------------------- what is to be seen of it
struct Planned {
    own: Solid,
    openings: Vec<build::Opening>,
}
enum What {
    Site { plan: Arc<Planned>, begun: i32, done: i32, site: Site },
    Graves { plot: Plot, dead: Vec<works::Grave>, rock: u8 },
    Arch { along: Vec2 },
    Mend { house: u32, roof: bool },
}
struct Show {
    key: u64,
    at: DVec2,
    what: What,
}
// what is worked on in a week: on Sundays nothing is
fn works_on(day: i32) -> bool {
    today::week(day) != 6
}
// how far a building is along that hour. Less than 0: it is staked out; none: nothing is to be seen yet
fn along(begun: i32, done: i32, day: i32, hour: f32) -> Option<f32> {
    if day >= done {
        return Some(1.0);
    }
    if day < begun {
        return (begun - day < 9).then_some(-0.05);
    }
    let days = |a: i32, b: i32| (a..b).filter(|d| works_on(*d)).count() as f32;
    let now = if works_on(day) { ((hour - 7.0) / if today::week(day) == 5 { 5.5 } else { 9.3 }).clamp(0.0, 1.0) } else { 0.0 };
    Some(((days(begun, day) + now) / days(begun, done).max(1.0)).clamp(0.0, 0.999))
}
// the same for a building that may have been given up: it stays as it was that morning
fn built(s: &Site, begun: i32, done: i32, day: i32, hour: f32) -> Option<f32> {
    if day < s.over { along(begun, done, day, hour) } else { along(begun, done.max(s.over + 1), s.over, 0.0) }
}
impl Show {
    fn step(&self, day: i32, hour: f32) -> Option<u32> {
        match &self.what {
            What::Site { begun, done, site, .. } => built(site, *begun, *done, day, hour).map(works::step_of_site),
            What::Graves { dead, .. } => Some(works::step_of_graves(dead, hour)),
            What::Arch { .. } => Some(0),
            What::Mend { roof, .. } => Some(*roof as u32),
        }
    }
    fn make(&self, t: &Towns, day: i32, hour: f32) -> Option<works::Group> {
        match &self.what {
            What::Site { plan, begun, done, site } => Some(works::site(works::ways_at(t, plan.own.at), &plan.own, &plan.openings, built(site, *begun, *done, day, hour)?, self.key)),
            What::Graves { plot, dead, rock } => Some(works::graves(plot, dead, *rock, hour, self.key)),
            What::Arch { along } => Some(works::arch(self.at, *along, self.key)),
            What::Mend { house, roof } => works::mended(t, &t.solids[*house as usize], *roof, self.key),
        }
    }
}

// Where each of the dead lies: a new grave takes the place of the oldest one, only those of whoever was played stay (there have to be fewer of them
// than places)
fn rows(dead: &[(i32, u32)], room: usize, stay: &[u32]) -> Vec<(usize, (i32, u32))> {
    let (mut o, mut at) = (vec![None; room], 0);
    for g in dead {
        while o[at].is_some_and(|(_, p)| stay.contains(&p)) {
            at = (at + 1) % room;
        }
        o[at] = Some(*g);
        at = (at + 1) % room;
    }
    let mut l: Vec<_> = o.into_iter().enumerate().filter_map(|(k, g)| Some((k, g?))).collect();
    l.sort_unstable_by_key(|g| g.1);
    l
}

impl Show {
    // what one can read there: who lies in a grave, whose house it will be
    fn signs(&self, b: &Book) -> Vec<(DVec2, f32, String)> {
        match &self.what {
            What::Graves { plot, dead, .. } => dead.iter().filter(|g| g.days > 0).map(|g| {
                (works::stone_spot(plot, g.row), 1.9, format!("{}, {} to {}", b.name(g.who), worldsim::people::book::ad(b.born(g.who)), worldsim::people::book::ad(b.died(g.who))))
            }).collect(),
            What::Site { plan, done, site, .. } => {
                let what = if site.firm != NONE { let t = &TRADES[site.trade]; t.word(&t.name, b.today).to_string() } else { site.who.first().map_or("A new house".into(), |p| format!("A house for {}", b.name(*p))) };
                let left = done - b.today;
                let own = &plan.own;
                let text = if site.over <= b.today { format!("{what}: given up") } else { match left { ..=0 => format!("{what}: just finished"), 1 => format!("{what}: done tomorrow"), _ => format!("{what}: done in {left} days") } };
                [-0.6f32, 0.6].iter().map(|k| (own.at + own.turn(Vec2::new(k * own.half.x, -own.half.y)).as_dvec2(), 5.0, text.clone())).collect()
            }
            _ => vec![],
        }
    }
}

// ---------------------------------------------------------------- the day
#[derive(Default)]
pub struct Day {
    pub today: i32,
    parts: HashMap<(u32, u32), Arc<Part>>, // place, who
    strangers: HashMap<u32, Vec<u32>>,     // who is seen in a place without living there
    pub hauls: Vec<Haul>,
    shows: Vec<Show>,
}
impl Day {
    pub fn part(&self, place: u32, who: u32) -> Option<Arc<Part>> {
        self.parts.get(&(place, who)).cloned()
    }
    // where most stand today, and at which hour
    #[cfg(test)]
    pub fn stages(&self) -> Vec<(f32, Vec<(DVec2, f32)>)> {
        let mut l: Vec<u32> = self.parts.values().flat_map(|p| &p.deeds).map(|d| d.2.house).filter(|h| *h >= GROUND).collect();
        l.sort_unstable();
        l.dedup();
        l.into_iter().filter_map(ground).filter(|g| matches!(g.kind, Kind::Wedding | Kind::Burial | Kind::Load | Kind::Unload)).map(|g| (11.2, g.spots.clone())).filter(|g| !g.1.is_empty()).collect()
    }
    pub fn strangers(&self, place: u32) -> &[u32] {
        self.strangers.get(&place).map_or(&[], |l| l)
    }
}
// Worked out once for every book: not on the thread that draws. The last two are kept: around midnight some still ask about yesterday
pub fn of(b: &Book) -> Option<Arc<Day>> {
    static LAST: Mutex<Vec<(usize, Arc<Day>)>> = Mutex::new(vec![]);
    let t = towns::get()?;
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(l) = last.iter().find(|l| l.0 == b.nr) {
        return Some(l.1.clone());
    }
    let d = Arc::new(Make::new(b, t).day());
    if last.len() > 1 {
        last.remove(0);
    }
    last.push((b.nr, d.clone()));
    Some(d)
}
struct Make<'a> {
    b: &'a Book,
    t: &'a Towns,
    homes: HashMap<u32, u32>,
    firms: HashMap<u32, u32>,
    sites: HashMap<u32, Arc<Planned>>, // of homes that do not stand yet
    d: Day,
}
// (once it is known how it will be it stays so, though those whom it is for come into money while it is built)
fn planned(b: &Book, s: &Site, key: u64) -> Arc<Planned> {
    static ALL: Mutex<Option<HashMap<u64, Arc<Planned>>>> = Mutex::new(None);
    if let Some(p) = ALL.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).get(&key).filter(|p| off(p.own.at, xy(s.spot.at)).length() < 0.5) {
        return p.clone();
    }
    let (own, openings) = towns::planned(b, s, towns::DUE + (key as u32 & 0xff_ffff));
    let p = Arc::new(Planned { own, openings });
    ALL.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert(key, p.clone());
    p
}
fn xy(p: (f32, f32)) -> DVec2 {
    DVec2::new(p.0 as f64, p.1 as f64)
}
fn key_of(s: &Site) -> u64 {
    if s.firm == NONE { s.home as u64 } else { 1 << 32 | s.firm as u64 }
}
// dry, and in no house: enough for a street (yards::free knows the fences as well, but has to make the yards for it)
fn open(p: DVec2, r: f32) -> bool {
    let (ground, water) = world::land_abs(p.x, p.y);
    if let Some(free) = crate::downtown::get().and_then(|c| c.free(p, r)) {
        return free;
    }
    water < ground - 0.05 && towns::near(p, r + 0.5).iter().all(|s| s.deck || (s.mine(p).abs() - s.half).max(Vec2::ZERO).length() > r)
}
fn dry_between(a: DVec2, b: DVec2) -> bool {
    let n = (off(a, b).length() / 2.5).ceil().max(1.0) as i32;
    (0..=n).all(|i| { let p = a.lerp(b, i as f64 / n as f64); if crate::downtown::get().is_some_and(|c| c.holds(p)) { return true } let (ground, water) = world::land_abs(p.x, p.y); water < ground - 0.05 })
}
const MANY: usize = 18; // come to a wedding or a burial
const LONG: i32 = 3; // days from a death to the burial
impl<'a> Make<'a> {
    fn new(b: &'a Book, t: &'a Towns) -> Make<'a> {
        // (and in the city the buildings they are in)
        let [mut homes, mut firms] = crate::downtown::get().map_or(Default::default(), |c| c.flats());
        homes.extend(numbers().0.iter());
        firms.extend(numbers().1.iter());
        Make { b, t, homes, firms, sites: HashMap::new(), d: Day { today: b.today, ..Default::default() } }
    }
    fn day(mut self) -> Day {
        self.build();
        let weds = self.b.ahead.weds.clone();
        weds.iter().for_each(|w| { self.wedding(w.0, w.1); });
        self.burials();
        self.moves();
        self.crews();
        self.mend();
        self.d
    }
    fn grown(&self, p: u32) -> bool {
        self.b.alive(p) && self.b.known(p) && self.b.age(p, self.b.today) >= ADULT
    }
    fn place_of(&self, home: u32) -> Option<u32> {
        ((home as usize) < self.b.homes).then(|| self.b.house(home).place).filter(|p| (*p as usize) < self.b.places.len())
    }
    // where somebody lives: the place, and the building if it stands on the ground
    fn lives(&self, p: u32) -> Option<(u32, Option<u32>)> {
        let h = self.b.home(p);
        Some((self.place_of(h)?, self.homes.get(&h).copied()))
    }
    fn mid(&self, place: u32) -> DVec2 {
        xy(self.b.places[place as usize].at)
    }
    // Where somebody comes from, and goes to, who is not of this place: down the street towards theirs, out of sight from `at`
    fn edge(&self, at: DVec2, place: u32, to: Option<u32>) -> Option<u32> {
        let dir = to.filter(|p| *p != place).map_or(Vec2::from_angle(unit(place, 3) * std::f32::consts::TAU), |p| off(self.mid(place), self.mid(p)).normalize_or(Vec2::X));
        let ends = |far: std::ops::Range<f32>| {
            let city = crate::downtown::get().map_or(vec![], |c| c.pavements(at, far.start, far.end));
            let mut l: Vec<(f32, DVec2)> = self.t.ways().flat_map(|w| [w.0, w.1]).chain(city).filter(|p| far.contains(&off(at, *p).length())).map(|p| (off(at, p).dot(dir), p)).collect();
            l.sort_by(|a, b| b.0.total_cmp(&a.0));
            l.retain(|p| open(p.1, 0.5));
            // (on this side of the brook, if there is one)
            l.iter().find(|p| dry_between(at, p.1)).or(l.first()).map(|p| p.1)
        };
        let q = ends(85.0..190.0).or_else(|| ends(50.0..420.0))?;
        let key = mix((q.x * 8.0) as i64 as u32, (q.y * 8.0) as i64 as u32);
        Some(keep(key, 0, Ground { kind: Kind::Edge, at: q, who: vec![], spots: vec![(q, yaw(dir))], cart: None, mends: None }))
    }
    // somebody takes part in something in a place, whether they live there or not. Everybody has one part a day
    fn join(&mut self, place: u32, who: u32, p: Part) -> bool {
        let Some((own, stands)) = self.lives(who).filter(|_| self.grown(who)) else { return false };
        if self.d.parts.keys().any(|k| k.1 == who) {
            return false;
        }
        if own == place && stands.is_some() {
            self.d.parts.insert((place, who), Arc::new(p));
            return true;
        }
        let Some(edge) = p.deeds.first().and_then(|d| self.edge(lies(self.t, d.2.house), place, Some(own))) else { return false };
        // (at home they are missed as long)
        if let (true, Some(out)) = (own != place, stands.and_then(|k| self.edge(lies(self.t, k), own, Some(place)))) {
            let from = p.deeds.first().map_or(8.0, |d| d.0);
            let till = if p.home.is_some() { 24.0 } else { (p.till + 1.5).min(24.0) };
            self.d.parts.insert((own, who), Arc::new(Part { deeds: vec![((from - 3.4).max(3.0), false, Deed { what: Do::Away, house: out })], till, home: None, away: None, swap: None, spare: None, ..p.clone() }));
        }
        self.d.parts.insert((place, who), Arc::new(Part { away: Some(edge), ..p }));
        self.d.strangers.entry(place).or_default().push(who);
        true
    }
    fn busy(&self, who: u32) -> bool {
        self.d.parts.keys().any(|k| k.1 == who)
    }

    // ---- what is being built
    fn build(&mut self) {
        let b = self.b;
        // (what is built in the city is a part of the city)
        let ours = crate::towns::alone();
        let mut l: Vec<Site> = b.ahead.sites.iter().filter(|s| ours(s.spot.at)).cloned().collect();
        // what has been finished since the world was loaded stands there as it was left: a house one can go into comes with the next loading
        l.extend((0..b.homes as u32).filter(|h| !self.homes.contains_key(h)).filter_map(|h| {
            let spot = b.house(h);
            (spot.to > b.today && spot.from < b.today && ours(spot.at)).then(|| Site { home: h, firm: NONE, spot, begun: spot.from - 1, trade: 0, size: 0, who: b.lives(h).to_vec(), by: NONE, over: i32::MAX })
        }));
        l.extend((0..b.firms as u32).filter(|f| !self.firms.contains_key(f)).filter_map(|f| {
            let spot = b.shop(f);
            (spot.to > b.today && spot.from < b.today && ours(spot.at)).then(|| Site { home: NONE, firm: f, spot, begun: spot.from - 1, trade: b.trade(f), size: b.size(f), who: vec![], by: NONE, over: i32::MAX })
        }));
        for s in &l {
            let plan = planned(b, s, key_of(s));
            if s.firm == NONE {
                self.sites.insert(s.home, plan.clone());
            }
            self.d.shows.push(Show { key: key_of(s), at: plan.own.at, what: What::Site { plan, begun: s.begun, done: s.spot.from, site: s.clone() } });
        }
        for (i, plot) in self.t.graves.iter().enumerate().filter_map(|(i, g)| Some((i, (*g)?))) {
            self.d.shows.push(Show { key: 2 << 32 | i as u64, at: plot.at, what: What::Graves { plot, dead: vec![], rock: build::land_at((plot.at.x as f32, plot.at.y as f32), world::land_abs(plot.at.x, plot.at.y).0).rock } });
        }
    }
    // the hands of the business that builds it, or those whom it is for
    fn crews(&mut self) {
        let b = self.b;
        if !works_on(b.today) {
            return;
        }
        let open: Vec<&Site> = b.ahead.sites.iter().filter(|s| s.begun <= b.today && b.today < s.spot.from && b.today < s.over).collect();
        let mut firms: Vec<u32> = open.iter().map(|s| s.by).filter(|f| *f != NONE).collect();
        firms.sort_unstable();
        firms.dedup();
        let mut hands: HashMap<u64, Vec<(u32, Part)>> = HashMap::new();
        for f in firms {
            let mine: Vec<&&Site> = open.iter().filter(|s| s.by == f && s.spot.place == b.shop(f).place).collect();
            let Some(shop) = self.firms.get(&f).copied().filter(|_| !mine.is_empty()) else { continue };
            let mut l: Vec<u32> = b.staff(f, b.today - 1).into_iter().filter(|p| self.grown(*p) && !self.busy(*p)).collect();
            l.sort_unstable();
            for (i, p) in l.into_iter().take(mine.len() * 4).enumerate() {
                let s = mine[i % mine.len()];
                hands.entry(key_of(s)).or_default().push((p, Part { role: Role::Crew, swap: Some((shop, 0)), about: [s.home, s.firm], ..PART }));
            }
        }
        for s in open.iter().filter(|s| s.by == NONE) {
            let l: Vec<u32> = s.who.iter().copied().filter(|p| self.grown(*p) && !self.busy(*p) && self.lives(*p).is_some_and(|l| l.0 == s.spot.place && l.1.is_some())).take(2).collect();
            hands.entry(key_of(s)).or_default().extend(l.into_iter().map(|p| (p, Part { role: Role::Crew, spare: Some(0), about: [s.home, s.firm], ..PART })));
        }
        for s in open {
            let Some(l) = hands.remove(&key_of(s)).filter(|l| !l.is_empty()) else { continue };
            let plan = planned(b, s, key_of(s));
            let g = keep(key_of(s) as u32 ^ (key_of(s) >> 32) as u32 * towns::FIRM, 0, self.round(&plan.own, l.iter().map(|x| x.0).collect()));
            for (p, part) in l {
                let here = self.lives(p).is_some_and(|l| l.0 == s.spot.place && l.1.is_some());
                let part = if here {
                    Part { swap: part.swap.map(|x| (x.0, g)), spare: part.spare.map(|_| g), ..part }
                } else {
                    // (they come from the next village)
                    Part { deeds: vec![(7.0 + unit(p, 1) * 0.4, true, Deed { what: Do::Work, house: g })], till: if today::week(b.today) == 5 { 12.5 } else { 16.3 } + unit(p, 2) * 0.2, swap: None, spare: None, ..part }
                };
                self.join(s.spot.place, p, part);
            }
        }
    }
    // round a building site: under the planks, before the walls
    fn round(&self, own: &Solid, who: Vec<u32>) -> Ground {
        let h = own.half;
        let mut spots = vec![];
        for (a, b, out) in [(Vec2::new(-h.x, -h.y), Vec2::new(h.x, -h.y), -Vec2::Y), (Vec2::new(h.x, -h.y), Vec2::new(h.x, h.y), Vec2::X), (Vec2::new(h.x, h.y), Vec2::new(-h.x, h.y), Vec2::Y), (Vec2::new(-h.x, h.y), Vec2::new(-h.x, -h.y), -Vec2::X)] {
            let n = ((b - a).length() / 1.5) as i32;
            for i in 1..n {
                let q = a + (b - a) * (i as f32 / n as f32) + out * 0.62;
                let p = own.at + own.turn(q).as_dvec2();
                if towns::near(p, 0.6).iter().all(|s| s.deck || (s.mine(p).abs() - s.half).max(Vec2::ZERO).length() > 0.4) {
                    spots.push((p, yaw(own.turn(-out))));
                }
            }
        }
        Ground { kind: Kind::Site, at: spots.first().map_or(own.at + own.turn(Vec2::new(0.0, -h.y - 1.0)).as_dvec2(), |s| s.0), who, spots, cart: None, mends: None }
    }
    // whoever mends somebody's house
    fn mend(&mut self) {
        let b = self.b;
        let mut done = HashSet::new();
        for s in &b.ahead.stints {
            let (Some(place), Some(house)) = (self.place_of(s.home), self.homes.get(&s.home).copied().filter(|h| *h < FLAT && self.t.flat(*h).is_none())) else { continue };
            let what = b.job_name(s.card).to_lowercase();
            let roof = ["roof", "thatch", "slate", "tiler", "chimney"].iter().any(|w| what.contains(w));
            if !done.insert(house) {
                continue;
            }
            self.d.shows.push(Show { key: 3 << 32 | house as u64, at: self.t.solids[house as usize].at, what: What::Mend { house, roof } });
            if !works_on(b.today) || !self.grown(s.who) || self.busy(s.who) {
                continue;
            }
            let own = &self.t.solids[house as usize];
            let at = own.at + own.turn(Vec2::new(0.0, -own.half.y - 1.5)).as_dvec2();
            let g = keep(house, 0, Ground { kind: Kind::Mend, at, who: vec![s.who], spots: vec![], cart: None, mends: Some((house, roof)) });
            let job = b.works_at(s.who, b.today - 1).and_then(|f| self.firms.get(&f).copied());
            let here = self.lives(s.who).is_some_and(|l| l.0 == place && l.1.is_some());
            let p = Part { role: Role::Mender, about: [s.home, s.card], ..PART };
            let work = Deed { what: Do::Work, house: g };
            self.join(place, s.who, match (here, job) {
                (true, Some(k)) => Part { swap: Some((k, g)), ..p },
                (true, None) => Part { spare: Some(g), ..p },
                _ => Part { deeds: vec![(8.0 + unit(s.who, 1) * 0.8, true, work)], till: 15.0 + unit(s.who, 2), ..p },
            });
        }
    }

    // ---- a wedding: under an arch of flowers on some green, before the hall if there is one; then to the inn
    fn wedding(&mut self, a: u32, c: u32) -> Option<()> {
        let b = self.b;
        if !self.grown(a) || !self.grown(c) {
            return None;
        }
        let (a, c) = if b.is_woman(a) { (a, c) } else { (c, a) };
        let (place, home) = [a, c].iter().filter_map(|p| self.lives(*p)).find(|l| l.1.is_some())?;
        let of = |kind: usize| b.businesses(place).iter().filter(|f| b.shop(**f).to > b.today && b.trade(**f) == kind).filter_map(|f| self.firms.get(f).copied()).collect::<Vec<u32>>();
        let near = |l: Vec<u32>, p: DVec2| l.into_iter().min_by(|x, y| off(p, lies(self.t, *x)).length().total_cmp(&off(p, lies(self.t, *y)).length()));
        let from = near(of(HALL), self.mid(place)).map_or(self.mid(place), |k| lies(self.t, k));
        let g = self.green(place, from, Vec2::new(4.0, 3.8), 150.0)?;
        // the families first, then friends
        let mut who: Vec<u32> = vec![];
        for p in [a, c].iter().flat_map(|p| b.kin(*p)).chain([a, c].iter().flat_map(|p| b.bonds(*p).into_iter().filter(|x| x.like > 0.3).map(|x| x.who))) {
            if p != a && p != c && !who.contains(&p) && self.grown(p) && !self.busy(p) && who.len() < MANY {
                who.push(p);
            }
        }
        let (arch, spots) = works::before_arch(&g, who.len());
        let all: Vec<u32> = [a, c].into_iter().chain(who.iter().copied()).collect();
        self.d.shows.push(Show { key: 4 << 32 | a as u64, at: arch, what: What::Arch { along: g.along } });
        let k = keep(a, b.today, Ground { kind: Kind::Wedding, at: g.at, who: all, spots, cart: None, mends: None });
        let feast = near(of(INN), g.at).map(|i| Deed { what: Do::Drink, house: i }).or(home.map(|h| Deed { what: Do::Visit, house: h }))?;
        let there = Deed { what: Do::Wed, house: k };
        // (if they move in together today their new home is where they go at night)
        let new = b.ahead.moves.iter().find(|m| m.0 == a || m.0 == c).filter(|m| self.place_of(m.2) == Some(place) || m.2 as usize >= b.homes).map(|m| m.2);
        for p in [a, c] {
            let home = b.ahead.moves.iter().any(|m| m.0 == p).then_some(new).flatten().and_then(|h| self.homes.get(&h).copied());
            self.join(place, p, Part { role: Role::Couple, dress: if p == a { Dress::Bride } else { Dress::Groom }, deeds: vec![(10.85, true, there), (11.95, false, feast)], till: 18.6, home, about: [a, c], ..PART });
        }
        for p in who {
            self.join(place, p, Part { dress: Dress::Best, deeds: vec![(10.3 + 0.4 * unit(p, 11), true, there), (11.97 + 0.05 * unit(p, 12), false, feast)], till: 14.8 + 3.4 * unit(p, 13), about: [a, c], ..PART });
        }
        Some(())
    }
    // a piece of level, dry and empty ground, as near as there is one
    fn green(&self, place: u32, from: DVec2, half: Vec2, far: f32) -> Option<Plot> {
        let ways: Vec<(DVec2, DVec2, f32)> = self.t.ways().filter(|w| { let d = off(w.0, w.1); off(from, w.0).length().min(off(from, w.1).length()) < far + d.length() + 20.0 }).collect();
        let kept: Vec<Plot> = self.t.due.iter().map(|s| Plot { at: s.at, along: s.along, half: s.half + 2.0 }).chain(self.t.graves.iter().flatten().map(|g| Plot { half: g.half + 2.0, ..*g })).filter(|g| off(from, g.at).length() < far + 40.0).collect();
        // (nor in the streets of the city)
        let city = crate::downtown::get().map_or(vec![], |c| c.roads(from, far + 20.0));
        let street = |p: DVec2| { let q = off(from, p); city.iter().any(|w| { let l = w.1 - w.0; let k = ((q - w.0).dot(l) / l.length_squared().max(1e-3)).clamp(0.0, 1.0); (w.0 + l * k).distance(q) < w.2 + w.3 + 0.3 }) };
        let turn = unit(place, 21);
        (3..(far / 3.0) as i32).find_map(|ring| {
            let r = ring as f32 * 3.0;
            let n = (r * 1.4).clamp(12.0, 60.0) as i32;
            (0..n).find_map(|k| {
                let back = Vec2::from_angle((k as f32 / n as f32 + turn) * std::f32::consts::TAU);
                let g = Plot { at: from + (back * r).as_dvec2(), along: Vec2::new(back.y, -back.x), half };
                let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                for (i, j) in (-3..=3).flat_map(|i| (-3..=3).map(move |j| (i, j))) {
                    let p = g.at + (g.along * (i as f32 / 3.0 * half.x) + back * (j as f32 / 3.0 * half.y)).as_dvec2();
                    let y = world::land_abs(p.x, p.y).0;
                    (lo, hi) = (lo.min(y), hi.max(y));
                    let inside = |k: &Plot| { let d = off(k.at, p); d.dot(k.along).abs() < k.half.x && d.dot(k.along.perp()).abs() < k.half.y };
                    if hi - lo > 1.1 || kept.iter().any(inside) || ways.iter().any(|w| towns::from_line(p, w.0, w.1) < w.2 * 0.5 + 0.3) || !yards::free(p, 0.7) || street(p) {
                        return None;
                    }
                }
                Some(g)
            })
        })
    }

    // ---- everybody who has died, where they lie, and who is buried today
    fn burials(&mut self) {
        let b = self.b;
        let mut dead: Vec<Vec<(i32, u32)>> = vec![vec![]; b.places.len()];
        for p in 0..b.people as u32 {
            let d = b.died(p);
            if d < b.today && b.known(p) && b.age(p, d) >= ADULT {
                if let Some(q) = self.place_of(b.home(p)) {
                    dead[q as usize].push((d, p));
                }
            }
        }
        let stay = crate::today::before();
        for (place, plot) in self.t.graves.iter().enumerate().filter_map(|(i, g)| Some((i, (*g)?))) {
            let Some(l) = dead.get_mut(place) else { continue };
            l.sort_unstable();
            let room = works::room_for(&plot).max(1);
            let l: Vec<works::Grave> = rows(l, room, &stay[..stay.len().min(room / 2)]).into_iter()
                .map(|(row, (d, p))| works::Grave { who: p, row, days: b.today - d - LONG, loved: mix(p, 31) % 3 == 0 && b.kin(p).iter().any(|k| self.lives(*k).is_some_and(|l| l.0 == place as u32)) }).collect();
            for g in l.iter().filter(|g| g.days == 0) {
                self.burial(place as u32, &plot, g, &l);
            }
            if let Some(Show { what: What::Graves { dead, .. }, .. }) = self.d.shows.iter_mut().find(|s| s.key == 2 << 32 | place as u64) {
                *dead = l;
            }
        }
    }
    fn burial(&mut self, place: u32, plot: &Plot, g: &works::Grave, all: &[works::Grave]) {
        let b = self.b;
        let home = self.homes.get(&b.home(g.who)).copied();
        let mut who: Vec<u32> = vec![];
        for p in b.lives(b.home(g.who)).iter().copied().chain(b.kin(g.who)).chain(b.bonds(g.who).into_iter().filter(|x| x.like > 0.3).map(|x| x.who)) {
            if p != g.who && !who.contains(&p) && self.grown(p) && !self.busy(p) && who.len() < MANY {
                who.push(p);
            }
        }
        // whoever digs it has not much to do with them
        let digger = b.houses(place).iter().flat_map(|h| b.lives(*h)).copied().filter(|p| b.home(*p) != b.home(g.who) && self.grown(*p) && b.age(*p, b.today) < 62 && !who.contains(p) && !self.busy(*p) && self.lives(*p).is_some_and(|l| l.1.is_some()))
            .min_by_key(|p| (!b.works_at(*p, b.today - 1).is_none_or(|f| [FARM, BUILDER, HALL, QUARRY].contains(&b.trade(f))), b.is_woman(*p), mix(*p, place)));
        let (spots, dig) = works::round_grave(plot, g, all, who.len() + 1);
        let at = works::grave_spot(plot, g.row);
        let aside = spots.last().copied();
        let k = keep(g.who, b.today, Ground { kind: Kind::Burial, at, who: who.iter().copied().chain(digger).collect(), spots, cart: None, mends: None });
        let there = Deed { what: Do::Mourn, house: k };
        for (i, p) in who.into_iter().enumerate() {
            let mut deeds = vec![(10.75, true, there)];
            if let Some(h) = home {
                let at_home = Deed { what: Do::Visit, house: h };
                deeds.insert(0, (9.5 + 0.4 * unit(p, 11), true, at_home));
                deeds.push((11.72 + 0.004 * i as f32, false, at_home));
            }
            self.join(place, p, Part { role: Role::Mourner, dress: Dress::Black, deeds, till: 13.2 + 1.6 * unit(p, 13), about: [g.who, NONE], ..PART });
        }
        if let (Some(p), Some(_)) = (digger, aside) {
            let k2 = keep(g.who, b.today, Ground { kind: Kind::Dig, at, who: vec![p], spots: vec![dig], cart: None, mends: None });
            let work = Deed { what: Do::Work, house: k2 };
            self.join(place, p, Part { role: Role::Digger, deeds: vec![(8.2, true, work), (10.4, false, there), (11.76, false, work)], till: 12.75, about: [g.who, NONE], ..PART });
        }
    }

    // ---- those who move house, a household at a time
    fn moves(&mut self) {
        let b = self.b;
        let mut l: Vec<(u32, u32, u32)> = b.ahead.moves.iter().map(|m| (m.1, m.2, m.0)).collect();
        l.sort_unstable();
        for g in l.chunk_by(|x, y| (x.0, x.1) == (y.0, y.1)) {
            self.moving(g[0].0, g[0].1, g.iter().map(|x| x.2).collect());
        }
    }
    fn moving(&mut self, from: u32, into: u32, who: Vec<u32>) -> Option<()> {
        let b = self.b;
        let who: Vec<u32> = who.into_iter().filter(|p| self.grown(*p) && !self.busy(*p)).collect();
        let puller = *who.iter().max_by_key(|p| (b.age(**p, b.today) < 60, !b.is_woman(**p), mix(**p, 3)))?;
        let site = |k: u32| b.ahead.sites.iter().find(|s| s.home == k).map(|s| s.spot.place);
        let (fp, ip) = (self.place_of(from), self.place_of(into).or_else(|| site(into)));
        let solid = |m: &Self, k: u32| m.homes.get(&k).filter(|h| **h < FLAT && m.t.flat(**h).is_none()).map(|h| m.t.solids[*h as usize]).or_else(|| m.sites.get(&k).map(|p| p.own));
        let mut order = who.clone();
        order.sort_by_key(|p| *p != puller);
        let part = |deeds, till, home| Part { role: Role::Mover, deeds, till, home, about: [from, into], ..PART };
        let haul = |k: u32| Deed { what: Do::Haul, house: k };
        let new = solid(self, into).and_then(|s| self.cart_at(&s, Kind::Unload, into, &order));
        if fp.is_some() && fp == ip {
            let (place, old, new) = (fp?, self.cart_at(&solid(self, from)?, Kind::Load, from, &order)?, new?);
            let way = crate::folk::walk(self.t, old, new);
            let (go, there) = (10.0, 10.0 + way);
            let home = self.homes.get(&into).copied().unwrap_or(new);
            for (i, p) in order.iter().enumerate() {
                self.join(place, *p, part(vec![(LOADS, true, haul(old)), (go + 0.006 * i as f32, false, haul(new))], there + UNLOADS + 0.1, Some(home)));
            }
            self.d.hauls.push(Haul { key: puller, puller, places: [place; 2], old: Some(old), new: Some(new), go, there });
            return Some(());
        }
        let mut h = Haul { key: puller, puller, places: [NONE; 2], old: None, new: None, go: 10.0, there: 24.0 };
        // they leave: down the street and gone
        if let (Some(place), Some(own)) = (fp, solid(self, from).filter(|_| self.homes.contains_key(&from))) {
            if let (Some(old), Some(edge)) = (self.cart_at(&own, Kind::Load, from, &order), self.edge(own.at, place, ip)) {
                for (i, p) in order.iter().enumerate() {
                    self.d.parts.insert((place, *p), Arc::new(part(vec![(LOADS, true, haul(old)), (10.0 + 0.006 * i as f32, false, Deed { what: Do::Away, house: edge })], 24.0, None)));
                }
                self.d.hauls.push(Haul { places: [place; 2], old: Some(old), ..h.clone() });
            }
        }
        // and come to their new place on the same day, before the evening
        if let (Some(place), Some(new)) = (ip, new) {
            let edge = self.edge(ground(new)?.at, place, fp)?;
            h.there = 13.0 + 2.0 * unit(puller, 17);
            h.go = h.there - crate::folk::walk(self.t, edge, new);
            for (i, p) in order.iter().enumerate() {
                self.d.parts.insert((place, *p), Arc::new(Part { away: Some(edge), ..part(vec![(h.go + 0.006 * i as f32, false, haul(new))], h.there + UNLOADS + 0.1, Some(self.homes.get(&into).copied().unwrap_or(new))) }));
                self.d.strangers.entry(place).or_default().push(*p);
            }
            self.d.hauls.push(Haul { key: puller ^ 0x8000_0000, places: [place; 2], new: Some(new), ..h });
        }
        Some(())
    }
    // where the cart stands before a house, those who load it round it, and their way to the door
    fn cart_at(&self, own: &Solid, kind: Kind, home: u32, who: &[u32]) -> Option<u32> {
        let door = match self.homes.get(&home) {
            Some(k) => build::front_door(&build::openings(&self.t.solids[*k as usize].inner?)).at,
            None => build::front_door(&self.sites.get(&home)?.openings).at,
        };
        let abs = |q: Vec2| own.at + own.turn(q).as_dvec2();
        let h = own.half;
        // as near to the door as there is room; it stands along the front
        let q = (0..26).flat_map(|i| [0.0f32, 1.2, -1.2, 2.6, -2.6].map(|x| Vec2::new(door + x, -h.y - 2.2 - i as f32 * 0.4))).find(|q| [-1.6f32, -0.8, 0.0, 0.8, 1.7].iter().all(|x| yards::free(abs(*q + Vec2::new(*x, 0.0)), 0.75)))?;
        // pulled towards the side where the street goes on longer: whichever, but always the same
        let s = if mix(home, 41) & 1 == 0 { 1.0 } else { -1.0 };
        let mut spots: Vec<(DVec2, f32)> = vec![];
        for (x, y) in [(1.7 * s, 0.0), (-0.3 * s, -0.95), (0.3 * s, 0.95), (-1.35 * s, 0.0), (0.7 * s, -0.95), (-0.6 * s, 0.95)] {
            let d = Vec2::new(-x, -y);
            // whoever pulls it stands before it, with their back to it
            let face = if spots.is_empty() { Vec2::new(s, 0.0) } else { d };
            spots.push((abs(q + Vec2::new(x, y)), yaw(own.turn(face))));
        }
        for x in [-0.35f32, 0.35] {
            spots.push((abs(Vec2::new(door + x, -h.y - 1.0)), yaw(own.back())));
        }
        Some(keep(home, self.b.today, Ground { kind, at: spots[0].0, who: who.to_vec(), spots, cart: Some((abs(q), own.along * s)), mends: None }))
    }
}

// ---------------------------------------------------------------- what they say about it
pub fn said(b: &Book, who: u32, p: &Part, hour: f32) -> Option<String> {
    // (some begin with "my daughter")
    let s = words(b, who, p, hour)?;
    let mut l = s.chars();
    Some(l.next()?.to_uppercase().chain(l).collect())
}
fn words(b: &Book, who: u32, p: &Part, hour: f32) -> Option<String> {
    let first = |q: u32| b.called(q).to_string();
    let place = |h: u32| ((h as usize) < b.homes).then(|| b.house(h).place).filter(|p| (*p as usize) < b.places.len());
    let [x, y] = p.about;
    Some(match p.role {
        Role::Couple => { let o = if who == x { y } else { x }; if hour < 11.9 { format!("{} and I are getting married today!", first(o)) } else { format!("{} and I were married this morning!", first(o)) } }
        Role::Guest => if hour < 11.9 { format!("{} and {} are getting married today.", b.as_said(who, x), first(y)) } else { format!("{} and {} were married this morning.", b.as_said(who, x), first(y)) },
        Role::Mourner => if hour < 11.7 { format!("We are burying {} today.", b.as_said(who, x)) } else { format!("We buried {} this morning.", b.as_said(who, x)) },
        Role::Digger => if hour < 12.7 { format!("I am digging the grave for {}.", b.name(x)) } else { return None },
        Role::Mover => {
            let (from, to) = (place(x), place(y).or_else(|| b.ahead.sites.iter().find(|s| s.home == y).map(|s| s.spot.place)));
            match (from, to) {
                (Some(a), Some(c)) if a == c => if hour < p.till { "We are moving house today.".into() } else { "We have moved house today. I am tired.".into() },
                (a, Some(c)) if p.away.is_some() => a.map_or(format!("We have come from over the sea. {} is our home now.", b.places[c as usize].name), |a| format!("We have come from {} today, to live here.", b.places[a as usize].name)),
                (_, Some(c)) => format!("We are leaving today. We are going to live in {}.", b.places[c as usize].name),
                _ => "We are leaving today, for good.".into(),
            }
        }
        Role::Crew => {
            let s = b.ahead.sites.iter().find(|s| if x != NONE { s.home == x } else { s.firm == y })?;
            let left = s.spot.from - b.today;
            let when = if left <= 1 { "It will be done tomorrow.".to_string() } else if left < 14 { format!("It will be done in {left} days.") } else { format!("It will take another {} weeks.", (left + 3) / 7) };
            if s.firm != NONE {
                let t = &TRADES[s.trade];
                let what = t.word(&t.name, b.today).to_lowercase();
                format!("This is going to be {} {what}. {when}", if what.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" })
            } else if s.who.contains(&who) {
                format!("I am building us a house. {when}")
            } else {
                match s.who.first() { Some(o) => format!("We are building a house for {}. {when}", b.as_said(who, *o)), None => format!("We are building a house. {when}") }
            }
        }
        Role::Mender => {
            let what = b.job_name(y).to_lowercase();
            let whose = if b.lives(x).contains(&who) { "our house".to_string() } else { b.lives(x).first().map_or("this house".to_string(), |o| format!("{}'s house", b.name(*o))) };
            if ["roof", "thatch", "slate", "tiler"].iter().any(|w| what.contains(w)) { format!("I am mending the roof of {whose}.") } else { format!("I am at work on {whose}.") }
        }
    })
}

// ---------------------------------------------------------------- the thread that makes what is seen of it
const FAR: f32 = 430.0;
// now and then: how late it is, and where the player is (from the middle of the world)
pub fn tick(hour: f32, here: Vec<DVec2>) {
    static ASK: Mutex<Option<mpsc::Sender<(f32, Vec<DVec2>)>>> = Mutex::new(None);
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    // (nothing of it changes faster: four times a second is enough)
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.is_some_and(|l| l.elapsed().as_millis() < 250) {
        return;
    }
    *last = Some(std::time::Instant::now());
    let mut ask = ASK.lock().unwrap_or_else(|e| e.into_inner());
    if ask.as_ref().is_some_and(|a| a.send((hour, here.clone())).is_ok()) {
        return;
    }
    let (tx, rx) = mpsc::channel();
    let _ = tx.send((hour, here));
    let work = move || {
        while let Ok(mut a) = rx.recv() {
            // only the last word counts
            while let Ok(b) = rx.try_recv() {
                a = b;
            }
            show(a.0, &a.1);
        }
    };
    *ask = std::thread::Builder::new().name("doings".into()).spawn(work).ok().map(|_| tx);
}
pub fn show(hour: f32, here: &[DVec2]) {
    let (Some(b), Some(t)) = (towns::people(), towns::get()) else { return };
    let Some(d) = of(&b) else { return };
    let old = works::laid();
    let mut near: Vec<(f32, &Show)> = d.shows.iter().map(|s| (here.iter().map(|h| off(*h, s.at).length()).fold(f32::MAX, f32::min), s)).filter(|s| s.0 < FAR + if old.iter().any(|g| g.key == s.1.key) { 40.0 } else { 0.0 }).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut other = false;
    let mut l: Vec<Arc<works::Group>> = vec![];
    for (_, s) in near {
        let Some(step) = s.step(d.today, hour) else { continue };
        if let Some(g) = old.iter().find(|g| g.key == s.key && g.step == step) {
            l.push(g.clone());
            continue;
        }
        other = true;
        let mut g = s.make(t, d.today, hour).unwrap_or_else(|| works::nothing(s.key, s.at)).of_step(step);
        g.signs = s.signs(&b);
        l.push(Arc::new(g));
    }
    if other || l.len() != old.len() {
        works::lay(l);
    }
}
// whether one could walk into it: a house of the list, as `inside` knows it (for whoever lives in one that is not finished yet)
pub fn stands(k: u32) -> bool {
    k < GROUND && inside::make(k).is_some()
}

#[cfg(test)]
mod graves {
    use super::rows;
    // thirty dead and room for eight: the last ones lie there, and those who were played since they died, each where they always lay
    #[test]
    fn graves_that_stay() {
        let all: Vec<(i32, u32)> = (0..30).map(|k| (k as i32 * 100, k)).collect();
        let who = |n: usize, stay: &[u32]| rows(&all[..n], 8, stay).into_iter().map(|g| (g.0, g.1.1)).collect::<Vec<_>>();
        assert_eq!(who(5, &[]), (0..5).map(|k| (k as usize, k)).collect::<Vec<_>>());
        assert_eq!(who(30, &[]), (22..30).map(|k| (k as usize % 8, k)).collect::<Vec<_>>(), "as it was without anybody played");
        let l = who(30, &[3, 12]);
        assert!(l.len() == 8 && l.contains(&(3, 3)) && l.iter().any(|g| g.1 == 12), "{l:?}");
        for n in 13..30 {
            let (a, b) = (who(n, &[3, 12]), who(n + 1, &[3, 12]));
            assert_eq!(a.iter().filter(|g| !b.contains(g)).count(), 1, "one goes for the new one, nobody moves: {a:?} {b:?}");
        }
    }
}
