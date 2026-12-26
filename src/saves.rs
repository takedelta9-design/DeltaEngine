// A game on the disk: saves/<number>/now.txt, plain text, everything in one file so that it is either all there or not. A new one is written
// beside it and then takes its place; the two before it are kept. Whoever reads one takes the newest that has its last line.
//   in it: the world, where the player stands and looks, day and weather, what there is (in hands, bags, on the back, lying about), what was
//   taken out of the forest, and the person. Not in it: other people and birds, they come anew.
// People, their homes and what stands in those are named by number, so a game says for which people it was written (`people`). Those of a world that
//   had to be made anew are others: then the game goes on without what it knew of them (`strangers`, `settle`).
// Each game keeps its own person. characters/last.txt, which the creator writes, is for new games, and for the game it was written for
//   (characters/last.for says which: the one that was played last, or is being played).
use super::creator::act::hands;
use super::creator::goods::{self, Look, Place};
use super::creator::stage::{Had, Item, Shape};
use super::creator::stores;
use super::creator::Scene;
use super::hunger::Hunger;
use super::*;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use worldsim::people::fallen::{By, Fall};
use worldsim::people::lives::Deed;

const DIR: &str = "saves";
const FORM: u32 = 1; // raise it when older programs could no longer read what is written
const FILES: [&str; 4] = ["now.txt", "new.txt", "before.txt", "before2.txt"];
const FOREST: &str = "Forest";
const PERSON: &str = "characters/last.txt";
const MADE_FOR: &str = "characters/last.for"; // which game the creator wrote it for, and when
pub const ANEW: &str = "The people of this world were made anew. Whoever you knew there is gone.";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Where {
    Loose,
    Hand(usize),
    Both,
    Back,
    Stands,
    In(usize), // this thing of the list
}
#[derive(Clone, PartialEq, Debug)]
pub struct Thing {
    pub name: String,
    pub place: Where,
    pub at: glam::DVec3, // from the middle of the world
    pub rot: glam::Quat,
    pub still: bool,
    pub wood: Option<(u32, Vec3, props::Grown)>, // out of the forest: which kind, half its size, its looks
    pub had: Had, // of a piece of a broken branch; games from before do not say
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Save {
    pub id: String, // its folder; empty: it has none yet
    pub version: String,
    pub world: String,
    pub people: Option<String>, // which people its numbers mean (`people_of`); games from before the city do not say
    pub played: f64, // seconds
    pub day: f32,
    pub at: [f64; 3],   // x and z from the middle of the world, which way they face
    pub high: Option<f32>, // where their feet are: on a floor upstairs, on a bridge. Games from before 0.10 do not say
    pub look: [f32; 3], // the camera: round, up, how far away
    pub far: Option<f32>, // and how far it is in the view from above; games from before do not say
    pub time: [f32; 6], // hours of weather, years, then cloud, rain, wet, river
    pub sets: Vec<(String, f32)>, // the parameters that shape the land, and the sun
    pub things: Vec<Thing>,
    pub taken: Vec<(u32, u32, glam::IVec2)>,
    pub houses: Vec<(u32, u16)>, // the houses in which something was moved: all their things are in the list. And of which year they are
    pub clock: Option<f64>, // hours since the midnight before the first day
    pub known: Vec<(u32, f32)>, // the people of the towns the player has talked to, and what they think of them
    pub deeds: Vec<Deed>, // what the player did for somebody; what came of it follows from that
    pub falls: Vec<Fall>, // who has been killed in this game, and by whom
    pub family: String, // who is played and was, and all they did (today.rs); the world as of the last New Year lies beside it. Empty: nobody is
    pub wakes: bool, // they get up at home, wherever that is by now
    pub gone: Vec<u64>, // the animals that have died
    pub hunger: Option<Hunger>, // games from before there was hunger do not say
    pub daily: Option<super::daily::Daily>, // what they need, and what this day has brought
    pub person: String,
    pub creator: Option<u128>, // the last change from the creator that this game knows of; games from before do not say
    pub second: Option<Box<Save>>, // the second player, whenever there was one: only what is their own is in it (theirs)
    pub when: Option<SystemTime>,
}
// What the creator saved last (`at`: 0, nothing) and for which game. None: nobody said, it is from an older creator or written by hand
struct Made {
    at: u128,
    game: Option<String>,
}
// (the folder that characters/ is in: the game's own, but for tests)
fn changed(root: &Path) -> Option<SystemTime> {
    std::fs::metadata(root.join(PERSON)).and_then(|m| m.modified()).ok()
}
fn made(root: &Path) -> Made {
    let at = changed(root).and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    let text = std::fs::read_to_string(root.join(MADE_FOR)).unwrap_or_default();
    let mut l = text.lines();
    let game = l.next().and_then(|l| l.strip_prefix("game")).map(|g| g.trim().to_string());
    let then = l.next().and_then(|l| l.strip_prefix("at ")).and_then(|t| t.trim().parse::<u128>().ok());
    // (changed again since it was said: it says nothing about what is there now)
    Made { at, game: game.filter(|_| then == Some(at)) }
}
// the person there now is for this game. Empty: for one that has no folder yet
pub fn made_for(root: &Path, game: &str) -> std::io::Result<()> {
    std::fs::write(root.join(MADE_FOR), format!("game {game}\nat {}\n", made(root).at))
}
// Who is played, from the start of the game on
#[derive(Default)]
pub struct Who {
    seen: u128, // the last change from the creator that is taken care of
    new: bool,  // a new game that was not saved yet
    instead: Option<String>, // the creator was used on this game while it runs: that is what gets written down, and comes next time
}
impl Who {
    // the person to begin with (None: as characters/last.txt has them), for the game that goes on or for a new one
    pub fn begin(root: &Path, save: Option<&Save>) -> (Option<String>, Who) {
        let m = made(root);
        let Some(s) = save else { return (None, Who { seen: m.at, new: true, instead: None }) };
        let mine = m.game.as_deref() == Some(s.id.as_str());
        let take = match s.creator {
            Some(seen) => mine && seen != m.at,
            // a game from before it was noted down: as it was until now, the newer of the two. But not what was made for another game
            None => mine || (m.game.is_none() && matches!((changed(root), s.when), (Some(c), Some(w)) if c > w)),
        };
        let new = take.then(|| std::fs::read_to_string(root.join(PERSON)).ok()).flatten();
        // (it was to be taken and could not be read: the next time it is tried again)
        let seen = if take && new.is_none() { s.creator.unwrap_or(0) } else { m.at };
        (new.or_else(|| (!s.person.is_empty()).then(|| s.person.clone())), Who { seen, new: false, instead: None })
    }
    // before a game is written down (it has its folder by now)
    pub fn put(&mut self, root: &Path, s: &mut Save) {
        let m = made(root);
        let mine = m.game.as_deref() == Some(s.id.as_str()) || (self.new && m.game.as_deref() == Some(""));
        if mine && m.at != self.seen {
            if let Ok(t) = std::fs::read_to_string(root.join(PERSON)) {
                (self.instead, self.seen) = (Some(t), m.at);
            }
        }
        // a new game began with what the creator had made: that was for this one, older games do not get it
        if self.new && m.game.is_some() && m.at == self.seen {
            if let Err(e) = made_for(root, &s.id) {
                eprintln!("{MADE_FOR} could not be written: {e}");
            }
        }
        self.new = false;
        if let Some(t) = &self.instead {
            s.person = t.clone();
        }
        s.creator = Some(self.seen);
    }
}
// Which people a world has: the form they are written in, from which year to which they were made, how many, and how many homes. None: it has none
pub fn people_of(world: &Path) -> Option<String> {
    use std::io::Read;
    let mut b = [0; 20];
    std::fs::File::open(world.join("people.bin")).ok()?.read_exact(&mut b).ok()?;
    let n = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let first = worldsim::people::FIRST;
    Some(format!("{:x} {first} {} {} {}", n(0), first as i64 + n(8) as i64, n(12), n(16)))
}
fn nums(t: &str) -> Vec<f64> {
    t.split_whitespace().map_while(|x| x.parse::<f64>().ok().filter(|v| v.is_finite())).collect()
}
fn deed(t: &str) -> Option<Deed> {
    let mut l = t.split_whitespace();
    Some(Deed { day: l.next()?.parse().ok()?, who: l.next()?.parse().ok()?, what: u64::from_str_radix(l.next()?, 16).ok()?, since: l.next()?.parse().ok()? })
}
fn fall(t: &str) -> Option<Fall> {
    let mut l = t.split_whitespace();
    Some(Fall { day: l.next()?.parse().ok()?, who: l.next()?.parse().ok()?, how: match l.next()? { "killed" => By::Stranger, _ => return None }, late: l.next()? != "0" })
}
fn some<const N: usize>(t: &str) -> Option<[f64; N]> {
    nums(t).get(..N)?.try_into().ok()
}
impl Thing {
    fn text(&self) -> String {
        let place = match self.place {
            Where::Loose => "loose".into(),
            Where::Hand(k) => ["left", "right"][k].to_string(),
            Where::Both => "both".into(),
            Where::Back => "back".into(),
            Where::Stands => "stands".into(),
            Where::In(b) => format!("in{b}"),
        };
        let (p, q) = (self.at, self.rot);
        let mut o = format!("thing {} {place} {} {} {} {} {} {} {} {}\n", self.name.replace(' ', "_"), p.x, p.y, p.z, q.x, q.y, q.z, q.w, self.still as u8);
        if let Some((kind, h, g)) = &self.wood {
            o += &format!("wood {kind} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}\n", h.x, h.y, h.z, props::snap::name(g.mesh), g.scale, g.look[0], g.look[1], g.mid.x, g.mid.y, g.mid.z, g.solid, g.grip.0.x, g.grip.0.y, g.grip.0.z, g.grip.1);
            match self.had {
                Had::Unknown => {}
                Had::Scrap => o += "litter scrap\n",
                Had::Kept => o += "litter kept\n",
            }
        }
        o
    }
    fn of(t: &str) -> Option<Thing> {
        let mut w = t.splitn(3, ' ');
        let (name, place) = (w.next()?.replace('_', " "), w.next()?);
        let n: [f64; 8] = some(w.next()?)?;
        let place = match place {
            "left" => Where::Hand(0),
            "right" => Where::Hand(1),
            "both" => Where::Both,
            "back" => Where::Back,
            "stands" => Where::Stands,
            p => p.strip_prefix("in").and_then(|b| b.parse().ok()).map_or(Where::Loose, Where::In),
        };
        let q = glam::Quat::from_xyzw(n[3] as f32, n[4] as f32, n[5] as f32, n[6] as f32);
        let rot = if (q.length() - 1.0).abs() < 0.1 { q } else { glam::Quat::IDENTITY };
        Some(Thing { name, place, at: glam::DVec3::new(n[0], n[1], n[2]), rot, still: n[7] != 0.0, wood: None, had: Had::Unknown })
    }
}
impl Save {
    // the game as it is now
    #[allow(clippy::too_many_arguments)]
    pub fn of(id: &str, world: &str, played: f64, look: [f32; 3], r: &Renderer, wild: &wild::Wild, folk: &folk::Folk, p: &Params, sc: &Scene) -> Save {
        let w = r.weather.get();
        let mut s = Save { id: id.into(), version: front::VERSION.into(), world: world.into(), played, day: r.year.get()[0], look, ..Default::default() };
        s.time = [wild.hours, r.years.get(), w.cloud, w.rain, w.wet, w.river];
        s.sets = params::PARAMS.iter().enumerate().filter(|(_, d)| d.regen || d.name.starts_with("sun_")).map(|(i, d)| (d.name.to_string(), p.v[i])).collect();
        s.people = people_of(landmap::dir().as_ref());
        s.clock = Some(folk.clock);
        s.known = folk.known.iter().map(|(w, l)| (*w, *l)).collect();
        s.known.sort_by_key(|k| k.0);
        s.deeds = today::deeds();
        s.falls = today::falls();
        s.family = today::text();
        s.gone = r.birds.borrow().iter().flat_map(|b| b.fauna.gone.iter().copied()).collect();
        s.gone.sort();
        s.scene(sc);
        s
    }
    // The second player, while it is their turn (stage.rs, lend): where they stand, who they are and what they have with them
    pub fn theirs(look: [f32; 3], far: f32, sc: &Scene) -> Save {
        let mut s = Save { look, far: Some(far), ..Default::default() };
        let l = &sc.stage.items;
        let with = |i: &Item| matches!(i.place, Place::Hand | Place::Back);
        s.person_of(sc);
        s.list(sc, (0..l.len()).filter(|k| with(&l[*k]) || matches!(l[*k].place, Place::In(b) if with(&l[b]))).collect());
        s
    }
    // the part of it that the person and their things are, and all that lies about in the world
    fn scene(&mut self, sc: &Scene) {
        self.person_of(sc);
        let (mut keep, houses) = sc.stage.worth_keeping();
        // (what the second player has is written down with them)
        let l = &sc.stage.items;
        keep.retain(|k| l[*k].place != Place::Theirs && !matches!(l[*k].place, Place::In(b) if l[b].place == Place::Theirs));
        self.houses = houses;
        self.list(sc, keep);
        self.things.extend(sc.stage.unread.iter().cloned());
        self.taken = sc.stage.taken.iter().map(|t| (t.slot, t.tag, t.cell)).collect();
    }
    fn person_of(&mut self, sc: &Scene) {
        let at = world::to_abs2(sc.place);
        self.at = [at.x, at.y, sc.world_facing() as f64];
        self.high = Some(sc.act.ground());
        self.person = sc.text();
        self.hunger = Some(sc.hunger);
        self.daily = Some(sc.daily).filter(|d| d.day >= 0);
    }
    fn list(&mut self, sc: &Scene, keep: Vec<usize>) {
        let h = &sc.act.hands;
        let nr: std::collections::HashMap<usize, usize> = keep.iter().enumerate().map(|(n, i)| (*i, n)).collect();
        self.things = keep.iter().map(|i| (*i, &sc.stage.items[*i])).map(|(i, it)| {
            let has = [0, 1].map(|k| h.item(k) == Some(i));
            let place = match it.place {
                Place::In(b) => nr.get(&b).map_or(Where::Loose, |b| Where::In(*b)),
                Place::Stands => Where::Stands,
                Place::Back => Where::Back,
                Place::Hand if has == [true, true] => Where::Both,
                Place::Hand if has[0] || has[1] => Where::Hand(has[1] as usize),
                _ => Where::Loose,
            };
            let wood = match (it.kind.look, it.shape) {
                (Look::Forest(g), Shape::Stick(half) | Shape::Stone(half)) => Some((match it.kind.name { "Branch" | "Stick" => 1, "Log" => 2, _ => 6 }, half, sc.stage.grown[g as usize])),
                _ => None,
            };
            let name = if wood.is_some() { FOREST } else { it.kind.name };
            let had = match wood {
                Some(_) if it.place != Place::Loose || it.tow.is_some() => Had::Kept,
                Some(_) => it.had,
                None => Had::Unknown,
            };
            Thing { name: name.into(), place, at: world::to_abs(it.at), rot: it.rot, still: it.still, wood, had }
        }).collect();
    }
    // Is this another people than the one it was written for? Then whom the player knew, helped or killed is forgotten, and in which houses they have been
    pub fn strangers(&mut self, now: Option<String>) -> bool {
        if now.is_none() || self.people == now {
            return false;
        }
        self.people = now;
        (self.known, self.deeds, self.falls, self.houses) = Default::default();
        (self.family, self.wakes) = Default::default();
        true
    }
    // And the houses are others. What stood in the old ones is gone with them, and what would lie in a new one now; the rest lies on the ground, also what
    // was on a floor. What is carried stays. `built`, `ground`: whether a building stands on a place of the world, and how high the ground is
    pub fn settle(&mut self, built: impl Fn(glam::DVec2) -> bool, ground: impl Fn(glam::DVec2) -> f64) {
        let flat = |t: &Thing| glam::DVec2::new(t.at.x, t.at.z);
        let mut stays: Vec<bool> = self.things.iter().map(|t| match t.place { Where::Stands => false, Where::Loose => !built(flat(t)), _ => true }).collect();
        // (what is in something goes where that goes)
        for k in 0..self.things.len() {
            if let Where::In(b) = self.things[k].place {
                stays[k] = self.things.get(b).is_some_and(|t| !matches!(t.place, Where::In(_))) && stays[b];
            }
        }
        let nr: Vec<usize> = stays.iter().scan(0, |n, s| { *n += *s as usize; Some(n.saturating_sub(1)) }).collect();
        let mut keep = stays.iter();
        self.things.retain(|_| *keep.next().unwrap());
        for t in &mut self.things {
            match &mut t.place {
                Where::In(b) => *b = nr[*b],
                Where::Loose => {
                    let over = t.at.y - ground(flat(t));
                    if !(-0.1..=0.4).contains(&over) {
                        t.at.y += over.clamp(0.4, 0.8) - over;
                        t.still = false; // (it falls the rest)
                    }
                }
                _ => {}
            }
        }
    }
    pub fn text(&self) -> String {
        let mut o = format!("treeworld save {FORM}\nversion {}\nworld {}\nplayed {:.1}\nday {}\n", self.version, self.world, self.played, self.day);
        let list = |v: &[f32]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ");
        let stands = |s: &Save| {
            let mut o = format!("at {} {} {}\nlook {}\n", s.at[0], s.at[1], s.at[2], list(&s.look));
            s.far.iter().for_each(|f| o += &format!("far {f}\n"));
            s.high.iter().for_each(|h| o += &format!("high {h}\n"));
            o
        };
        self.people.iter().for_each(|p| o += &format!("people {p}\n"));
        o += &stands(self);
        o += &format!("time {}\n", list(&self.time));
        self.sets.iter().for_each(|(n, v)| o += &format!("set {n} {v}\n"));
        self.things.iter().for_each(|t| o += &t.text());
        self.houses.iter().for_each(|h| o += &format!("house {} {}\n", h.0, h.1));
        self.clock.iter().for_each(|c| o += &format!("clock {c:.4}\n"));
        self.known.iter().for_each(|(w, l)| o += &format!("known {w} {l:.3}\n"));
        self.deeds.iter().for_each(|d| o += &format!("deed {} {} {:x} {}\n", d.day, d.who, d.what, d.since));
        self.falls.iter().for_each(|f| o += &format!("fallen {} {} {} {}\n", f.day, f.who, match f.how { By::Stranger => "killed" }, f.late as u8));
        let hungry = |s: &Save| s.hunger.map_or(String::new(), |h| format!("hunger {} {}\n", h.kcal, h.starved)) + &s.daily.map_or(String::new(), |d| format!("daily {}\n", d.text()));
        o += &hungry(self);
        self.family.lines().for_each(|l| o += &format!("family {l}\n"));
        if self.wakes {
            o += "wakes 1\n";
        }
        self.gone.chunks(12).for_each(|l| o += &format!("gone {}\n", l.iter().map(|i| format!("{i:x}")).collect::<Vec<_>>().join(" ")));
        self.taken.iter().for_each(|(s, t, c)| o += &format!("taken {s} {t} {} {}\n", c.x, c.y));
        self.creator.iter().for_each(|c| o += &format!("creator {c}\n"));
        let person = |s: &Save| s.person.lines().map(|l| format!("person {l}\n")).collect::<String>();
        o += &person(self);
        // (a program from before there were two passes over these lines)
        if let Some(s) = &self.second {
            let t = stands(s) + &s.things.iter().map(|t| t.text()).collect::<String>() + &hungry(s) + &person(s);
            t.lines().for_each(|l| o += &format!("two {l}\n"));
        }
        o + "end\n"
    }
    // None: it is not whole, or a later program wrote it in another form
    pub fn read(text: &str) -> Option<Save> {
        let mut l = text.lines();
        let form: u32 = l.next()?.strip_prefix("treeworld save ")?.trim().parse().ok()?;
        if form > FORM || text.lines().next_back()? != "end" {
            return None;
        }
        let mut s = Save::default();
        let mut placed = false;
        for (k, v) in l.filter_map(|l| l.split_once(' ')) {
            if k == "two" {
                let (k, v) = v.split_once(' ')?;
                s.second.get_or_insert_default().line(k, v)?;
                continue;
            }
            placed |= k == "at";
            s.line(k, v)?;
        }
        (placed && !s.world.is_empty()).then_some(s)
    }
    fn line(&mut self, k: &str, v: &str) -> Option<()> {
        let s = self;
        match k {
            "version" => s.version = v.into(),
            "world" => s.world = v.into(),
            "people" => s.people = Some(v.into()),
            "played" => s.played = v.parse().ok()?,
            "day" => s.day = v.parse().ok()?,
            "at" => s.at = some(v)?,
            "high" => s.high = v.trim().parse().ok().filter(|h: &f32| h.is_finite()),
            "look" => s.look = some::<3>(v)?.map(|x| x as f32),
            "far" => s.far = v.trim().parse().ok().filter(|f: &f32| f.is_finite()),
            "time" => s.time = some::<6>(v)?.map(|x| x as f32),
            "set" => s.sets.extend(v.split_once(' ').and_then(|(n, x)| Some((n.to_string(), x.parse().ok()?)))),
            // (the number of a thing is its place in the list: one that cannot be read would shift all the others)
            "thing" => s.things.push(Thing::of(v)?),
            "wood" => {
                let n: [f64; 16] = some(v)?;
                let f = |i: usize| n[i] as f32;
                let g = props::Grown { mesh: props::snap::named(n[4] as u32), scale: f(5), look: [n[6] as u32, n[7] as u32], mid: Vec3::new(f(8), f(9), f(10)), solid: f(11), grip: (Vec3::new(f(12), f(13), f(14)), f(15)) };
                s.things.last_mut()?.wood = Some((n[0] as u32, Vec3::new(f(1), f(2), f(3)), g));
            }
            "litter" => s.things.last_mut()?.had = if v == "scrap" { Had::Scrap } else { Had::Kept },
            "taken" => s.taken.extend(some::<4>(v).map(|n| (n[0] as u32, n[1] as u32, glam::IVec2::new(n[2] as i32, n[3] as i32)))),
            "house" => { let (h, y) = v.trim().split_once(' ').unwrap_or((v.trim(), "0")); s.houses.push((h.parse().ok()?, y.parse().ok()?)) } // (without a year: from before things had one)
            "clock" => s.clock = v.trim().parse().ok().filter(|c: &f64| c.is_finite() && *c >= 0.0),
            "deed" => s.deeds.extend(deed(v)),
            "fallen" => s.falls.extend(fall(v)),
            "family" => s.family += &format!("{v}\n"),
            "wakes" => s.wakes = true,
            "known" => s.known.extend(some::<2>(v).map(|n| (n[0] as u32, n[1] as f32))),
            "hunger" => s.hunger = some::<2>(v).map(|n| Hunger { kcal: n[0] as f32, starved: n[1] as f32 }),
            "daily" => s.daily = super::daily::Daily::read(v),
            "gone" => s.gone.extend(v.split_whitespace().filter_map(|i| u64::from_str_radix(i, 16).ok())),
            "creator" => s.creator = v.trim().parse().ok(),
            "person" => s.person += &format!("{v}\n"),
            _ => {}
        }
        Some(())
    }
    // ---- the disk
    fn open(dir: &Path) -> Option<Save> {
        FILES.iter().find_map(|f| {
            let path = dir.join(f);
            let mut s = Save::read(&std::fs::read_to_string(&path).ok()?)?;
            s.id = dir.file_name()?.to_string_lossy().into();
            s.when = std::fs::metadata(path).and_then(|m| m.modified()).ok();
            Some(s)
        })
    }
    // read to its last line
    fn whole(path: &Path) -> bool {
        std::fs::read_to_string(path).is_ok_and(|t| t.lines().next_back() == Some("end"))
    }
    fn put(&self, dir: &Path) -> std::io::Result<()> {
        use std::io::Write;
        std::fs::create_dir_all(dir)?;
        let at = |n: &str| dir.join(n);
        // the last time it broke off between the two renames below: new.txt is the newest there is, and must not be written over
        if !at("now.txt").exists() && Save::whole(&at("new.txt")) {
            std::fs::rename(at("new.txt"), at("now.txt"))?;
        }
        // (one that was written for other people stays beside it for good: old1.txt, old2.txt)
        if let Some(f) = FILES.iter().map(|f| at(f)).find_map(|f| Save::read(&std::fs::read_to_string(&f).ok()?).map(|s| (f, s.people))).filter(|f| f.1 != self.people).map(|f| f.0) {
            let to = (1..).map(|k| at(&format!("old{k}.txt"))).find(|t| !t.exists()).unwrap();
            std::fs::copy(f, to)?;
        }
        let mut f = std::fs::File::create(at("new.txt"))?;
        f.write_all(self.text().as_bytes())?;
        f.sync_all()?;
        drop(f);
        // (a broken now.txt gets no place among the two before it: a good one would be lost for it)
        if Save::whole(&at("now.txt")) {
            for (a, b) in [("before.txt", "before2.txt"), ("now.txt", "before.txt")] {
                if at(a).exists() {
                    std::fs::rename(at(a), at(b))?;
                }
            }
        }
        std::fs::rename(at("new.txt"), at("now.txt"))
    }
    // on a thread of its own: the disk may take a moment
    pub fn write(self) -> std::thread::JoinHandle<std::io::Result<()>> {
        std::thread::spawn(move || {
            let dir = PathBuf::from(DIR).join(&self.id);
            // (the world first: it can be newer than the text, not older)
            if !self.family.is_empty() {
                today::keeps(&dir)?;
            }
            self.put(&dir)
        })
    }
    pub fn folder(&self) -> PathBuf {
        PathBuf::from(DIR).join(&self.id)
    }
    // Whoever was played is dead: from now on it is somebody else, on another day, and they get up at home. What the last one had with them lies where
    // they died
    pub fn goes_on(&mut self, n: super::family::Next, home: Option<glam::DVec2>, person: Option<String>) {
        let years = (n.clock() - self.clock.unwrap_or(0.0)) as f32 / 24.0 / 365.0;
        self.time[1] += years.max(0.0);
        self.day = (start_day() + n.day as f32).rem_euclid(365.0) + 1.0;
        (self.clock, self.wakes, self.hunger, self.daily) = (Some(n.clock()), true, None, None);
        self.known.clear();
        if let Some(h) = home {
            (self.at, self.high) = ([h.x, h.y, 0.0], None);
        }
        self.things.iter_mut().filter(|t| matches!(t.place, Where::Hand(_) | Where::Both | Where::Back)).for_each(|t| (t.place, t.still) = (Where::Loose, false));
        self.person = person.unwrap_or(std::mem::take(&mut self.person));
    }
    // ---- back into the game
    pub fn params(&self, p: &mut Params) {
        for (n, v) in &self.sets {
            p.set(n, *v);
        }
    }
    pub fn sky(&self, r: &Renderer, wild: &mut wild::Wild) {
        let t = self.time;
        wild.hours = t[0];
        let mut y = r.year.get();
        y[0] = self.day.clamp(1.0, 366.0);
        r.year.set(y);
        if t[1] > 0.0 {
            r.grow(t[1]);
        }
        r.weather.set(weather::Weather { on: true, cloud: t[2], rain: t[3], wet: t[4], river: t[5] });
    }
    // What somebody took or moved, before the first look around: else the houses fill themselves once more, and what was taken lies there again
    pub fn touched(&self, sc: &mut Scene) {
        sc.stage.taken = self.taken.iter().map(|t| props::Taken { slot: t.0, tag: t.1, cell: t.2 }).collect();
        sc.stage.stores.kept = self.houses.clone();
        inside::stay(&self.houses);
    }
    // everything there was, to where it was. They have to stand there already
    pub fn things(&self, sc: &mut Scene) {
        self.touched(sc);
        self.belongings(sc);
    }
    // the same without what became of the world: for the second player
    pub fn belongings(&self, sc: &mut Scene) {
        sc.hunger = self.hunger.map_or(Hunger::default(), |h| Hunger::kept(h.kcal, h.starved));
        sc.daily = self.daily.unwrap_or_default();
        let mut to: Vec<Option<usize>> = vec![None; self.things.len()];
        for (k, t) in self.things.iter().enumerate() {
            let at = world::to_local(t.at);
            let item = match &t.wood {
                Some((kind, half, grown)) if sc.stage.grown.len() < props::LOOSE as usize => {
                    let d = props::Debris { pos: at, rot: t.rot, half: *half, kind: *kind, grown: *grown, ..Default::default() };
                    sc.stage.as_item(&d).map(|mut i| {
                        i.kind.look = Look::Forest(sc.stage.grown.len() as u32);
                        sc.stage.grown.push(*grown);
                        i
                    })
                }
                Some(_) => None,
                // (what stands in a room is a piece of furniture, whatever else goes by its name)
                None => (t.place == Where::Stands).then(|| stores::container(&t.name)).flatten().or_else(|| goods::ware(&t.name)).map(|(kind, shape, tint)| Item::new(kind, shape, at, tint)),
            };
            let Some(mut i) = item else {
                // (a model that is gone from the files: it must not be gone from the game as well. No hand, no bag: they may be taken by then)
                let place = if t.place == Where::Stands { Where::Stands } else { Where::Loose };
                sc.stage.unread.push(Thing { place, ..t.clone() });
                continue;
            };
            (i.rot, i.shown, i.still, i.had) = (t.rot, (at, t.rot), t.still, t.had);
            to[k] = Some(sc.stage.items.len());
            sc.stage.items.push(i);
        }
        for (k, t) in self.things.iter().enumerate() {
            let Some(i) = to[k] else { continue };
            match t.place {
                Where::Loose => {}
                Where::Stands => sc.stage.items[i].place = Place::Stands,
                Where::Back => hands::put_back(sc, i, &[]),
                Where::Hand(h) => hands::put_back(sc, i, &[h]),
                Where::Both => hands::put_back(sc, i, &[0, 1]),
                Where::In(b) => match to.get(b).copied().flatten().filter(|b| *b != i && sc.stage.items[*b].kind.bag.is_some()) {
                    // (a bag with something in it is in no other one)
                    Some(n) if !matches!(self.things[b].place, Where::In(_)) => sc.stage.items[i].place = Place::In(n),
                    _ => {
                        let p = sc.place;
                        let at = Vec3::new(p.x + 0.4, world::terrain_h(p.x + 0.4, p.y) + 0.3, p.y);
                        (sc.stage.items[i].at, sc.stage.items[i].shown.0) = (at, at);
                        sc.stage.items[i].still = false; // (it falls: what it lay in is not there)
                    }
                },
            }
        }
    }
    // ---- for the start screen
    pub fn long(&self) -> String {
        let m = (self.played / 60.0) as u64;
        if m < 60 { format!("{m} min") } else { format!("{} h {:02} min", m / 60, m % 60) }
    }
    pub fn ago(&self) -> String {
        let s = self.when.and_then(|w| w.elapsed().ok()).map_or(0, |d| d.as_secs());
        match s {
            0..=89 => "just now".into(),
            90..=5399 => format!("{} min ago", (s + 30) / 60),
            5400..=129_599 => format!("{} h ago", (s + 1800) / 3600),
            _ => format!("{} days ago", (s + 43_200) / 86_400),
        }
    }
}
// all that can be read, the newest first
pub fn all() -> Vec<Save> {
    let mut l: Vec<Save> = std::fs::read_dir(DIR).into_iter().flatten().filter_map(|e| Save::open(&e.ok()?.path())).collect();
    l.sort_by(|a, b| b.when.cmp(&a.when));
    l
}
// a folder for a new game
pub fn fresh() -> String {
    let most = std::fs::read_dir(DIR).into_iter().flatten().filter_map(|e| e.ok()?.file_name().to_string_lossy().parse::<u32>().ok()).max();
    (most.unwrap_or(0) + 1).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys_test::Try;
    fn lies(t: &mut Try, name: &str, x: f32) -> usize {
        let (kind, shape, tint) = goods::ware(name).unwrap();
        let p = t.sc.place + glam::Vec2::new(x, 1.0);
        t.sc.stage.items.push(Item::new(kind, shape, Vec3::new(p.x, world::terrain_h(p.x, p.y) + shape.half() + 0.02, p.y), tint));
        t.sc.stage.items.len() - 1
    }
    // a game with things in all places is written, read and put into another one: all is where it was
    #[test]
    fn saves_round_trip() {
        needs!(Assets);
        dry_run::ON.store(true, std::sync::atomic::Ordering::Relaxed); // no card is needed for this
        let mut t = Try::new();
        t.sc.stage.afresh();
        let all = ["Backpack", "Tin of beans", "Torch", "Sling", "Crate"].iter().enumerate().map(|(k, n)| lies(&mut t, n, k as f32 * 0.5 - 1.0)).collect::<Vec<_>>();
        t.sc.stage.items[all[1]].place = Place::In(all[0]);
        hands::put_back(&mut t.sc, all[0], &[]);
        hands::put_back(&mut t.sc, all[2], &[1]);
        hands::put_back(&mut t.sc, all[3], &[0]);
        let g = props::Grown { mesh: 3, scale: 1.25, look: [7, 4_000_000_000], mid: Vec3::new(0.1, 0.2, 0.3), solid: 0.01, grip: (Vec3::new(0.0, 0.01, 0.2), 0.03) };
        let (p, half) = (t.sc.place, Vec3::new(0.05, 0.04, 0.6));
        let d = props::Debris { pos: Vec3::new(p.x + 2.0, world::terrain_h(p.x + 2.0, p.y) + 0.05, p.y), half, kind: 1, grown: g, slot: 77, tag: 5, ..Default::default() };
        t.sc.stage.debris.push(d);
        assert!(t.sc.stage.lift(77, &[]).is_some());
        let mut s = Save { id: "test".into(), version: "0".into(), world: "42".into(), played: 4000.0, day: 113.25, look: [1.0, -0.2, 3.6], time: [5.5, 2.0, 0.25, 0.5, 0.75, 0.125], sets: vec![("hills".into(), 1.5)], ..Default::default() };
        s.scene(&t.sc);
        let b = Save::read(&s.text()).expect("it can be read");
        assert_eq!(Save { id: s.id.clone(), ..b.clone() }, s);
        // half a file is none, and one in a later form neither
        let text = s.text();
        assert!(Save::read(&text[..text.len() / 2]).is_none() && Save::read(&text.replace("save 1", "save 99")).is_none());
        // into another game
        let mut u = Try::new();
        u.sc.stage.afresh();
        u.sc.place_world(world::to_local2(glam::DVec2::new(b.at[0], b.at[1])), b.at[2] as f32);
        b.things(&mut u.sc);
        // what was taken does not lie there again, though the land was made anew since then and counts it differently
        u.sc.stage.found(vec![props::Debris { tag: 9, ..d }, props::Debris { slot: 78, ..d }]);
        assert_eq!(u.sc.stage.debris.iter().map(|d| d.slot).collect::<Vec<_>>(), [78]);
        u.sc.stage.found(vec![]);
        println!("RESULT ground {} {} saved {:?}", u.sc.act.ground(), t.sc.act.ground(), b.high);
        let places = |t: &Try| t.sc.stage.items.iter().map(|i| (i.kind.name, i.place)).collect::<Vec<_>>();
        println!("RESULT {:?}", places(&u));
        assert_eq!(places(&t), places(&u));
        // and it stays so while they stand there
        for _ in 0..90 {
            u.sc.step_world(1.0 / 60.0);
        }
        assert_eq!(places(&t), places(&u));
        assert!((0..2).all(|k| u.sc.act.hands.item(k) == t.sc.act.hands.item(k)) && u.sc.act.hands.idle());
        assert!(u.sc.place.distance(t.sc.place) < 0.05, "they moved by {}", u.sc.place.distance(t.sc.place));
        let mut again = Save { id: s.id.clone(), ..b.clone() };
        again.scene(&u.sc);
        assert_eq!(again.taken, s.taken);
    }
    // the second player: written with the first one's game, with what they carry and nothing that only lies there, and given back whole. A game
    // without one is written as ever
    #[test]
    fn saves_the_second_player() {
        needs!(Assets);
        dry_run::ON.store(true, std::sync::atomic::Ordering::Relaxed);
        let mut t = Try::new();
        t.sc.stage.afresh();
        let all = ["Backpack", "Tin of beans", "Torch", "Crate"].iter().enumerate().map(|(k, n)| lies(&mut t, n, k as f32 * 0.5 - 1.0)).collect::<Vec<_>>();
        t.sc.stage.items[all[1]].place = Place::In(all[0]);
        hands::put_back(&mut t.sc, all[0], &[]);
        hands::put_back(&mut t.sc, all[2], &[1]);
        t.sc.hunger = Hunger::kept(612.0, 0.0);
        let alone = Save { id: "test".into(), version: "0".into(), world: "42".into(), look: [1.0, -0.2, 3.6], ..Default::default() };
        assert!(!alone.text().contains("two") && Save::read(&alone.text()).unwrap().second.is_none());
        let theirs = Save::theirs([0.5, -0.1, 2.5], 14.0, &t.sc);
        assert_eq!(theirs.things.iter().map(|t| (t.name.as_str(), t.place)).collect::<Vec<_>>(), [("Backpack", Where::Back), ("Tin of beans", Where::In(0)), ("Torch", Where::Hand(1))]);
        let both = Save { second: Some(Box::new(theirs)), ..alone.clone() };
        let b = Save::read(&both.text()).expect("it can be read");
        assert_eq!(Save { id: both.id.clone(), ..b.clone() }, both);
        // a program from before reads its first player and overlooks the other one
        let before: String = both.text().lines().filter(|l| !l.starts_with("two ")).map(|l| format!("{l}\n")).collect();
        assert_eq!(before, alone.text());
        let s = b.second.unwrap();
        let mut u = Try::new();
        u.sc.stage.afresh();
        u.sc.place_world(world::to_local2(glam::DVec2::new(s.at[0], s.at[1])), s.at[2] as f32);
        s.belongings(&mut u.sc);
        for _ in 0..60 {
            u.sc.step_world(1.0 / 60.0);
        }
        let l = &u.sc.stage.items;
        println!("RESULT {:?}, {:.0} kcal", l.iter().map(|i| (i.kind.name, i.place)).collect::<Vec<_>>(), u.sc.hunger.kcal);
        assert!(l.len() == 3 && l[0].place == Place::Back && l[1].place == Place::In(0) && u.sc.act.hands.item(1) == Some(2));
        assert!((u.sc.hunger.kcal - 612.0).abs() < 2.0 && u.sc.text() == t.sc.text());
    }
    // what a save that broke off, or a damaged disk, leaves behind costs no good copy at the next one
    #[test]
    fn saves_after_a_break() {
        let dir = std::env::temp_dir().join(format!("treeworld_break_{}", std::process::id()));
        let one = |n: f64| Save { world: "42".into(), played: n, ..Default::default() };
        let read = |f: &str| Save::read(&std::fs::read_to_string(dir.join(f)).unwrap_or_default()).map(|s| s.played);
        for n in 1..=3 {
            one(n as f64).put(&dir).unwrap();
        }
        // now.txt is damaged
        std::fs::write(dir.join("now.txt"), "treeworld save 1\nworld 42\nat 0 0").unwrap();
        one(4.0).put(&dir).unwrap();
        assert_eq!([read("now.txt"), read("before.txt"), read("before2.txt")], [Some(4.0), Some(2.0), Some(1.0)]);
        // it broke off after now.txt had moved away, and the next time breaks off as well: the newest whole one is still there
        std::fs::rename(dir.join("before.txt"), dir.join("before2.txt")).unwrap();
        std::fs::rename(dir.join("now.txt"), dir.join("before.txt")).unwrap();
        std::fs::write(dir.join("new.txt"), one(5.0).text()).unwrap();
        one(6.0).put(&dir).unwrap();
        assert_eq!([read("now.txt"), read("before.txt"), read("before2.txt")], [Some(6.0), Some(5.0), Some(4.0)]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // a folder of its own with characters/ in it; the creator saves this person, for this game, at this second
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("treeworld_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("characters")).unwrap();
        dir
    }
    fn at(second: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000 + second)
    }
    fn creates(root: &Path, person: &str, game: Option<&str>, second: u64) {
        std::fs::write(root.join(PERSON), person).unwrap();
        std::fs::File::options().write(true).open(root.join(PERSON)).unwrap().set_modified(at(second)).unwrap();
        if let Some(g) = game {
            made_for(root, g).unwrap();
        }
    }
    // the game is loaded, saved and written to the disk and read back, as a second of the clock says
    fn plays(root: &Path, save: &Save, second: u64) -> (Option<String>, Save) {
        let (person, mut who) = Who::begin(root, Some(save));
        (person.clone(), writes(root, &mut who, &save.id, person.as_deref().unwrap_or_default(), second))
    }
    fn writes(root: &Path, who: &mut Who, id: &str, on_screen: &str, second: u64) -> Save {
        let mut s = Save { id: id.into(), world: "42".into(), person: on_screen.into(), ..Default::default() };
        who.put(root, &mut s);
        Save { id: id.into(), when: Some(at(second)), ..Save::read(&s.text()).expect("it can be read") }
    }
    // a game from before each had its own person shows the one it showed until now, and keeps them from then on
    #[test]
    fn saves_old_person() {
        let root = folder("old_person");
        let old = |id: &str| Save { id: id.into(), world: "42".into(), person: "age 30\n".into(), when: Some(at(10)), ..Default::default() };
        assert!(!old("1").text().contains("creator"));
        // saved after the creator was used: its own. Before: the creator's
        creates(&root, "age 20\n", None, 5);
        assert_eq!(Who::begin(&root, Some(&old("1"))).0.as_deref(), Some("age 30\n"));
        creates(&root, "age 50\n", None, 15);
        let (person, one) = plays(&root, &old("1"), 20);
        assert_eq!((person.as_deref(), one.person.as_str()), (Some("age 50\n"), "age 50\n"));
        // from the next save on they are that game's, whatever the creator does for others
        creates(&root, "age 60\n", None, 25);
        assert_eq!(Who::begin(&root, Some(&one)).0.as_deref(), Some("age 50\n"));
        // a game not loaded since does not take what was made for another one either
        creates(&root, "age 70\n", Some("1"), 30);
        assert_eq!(Who::begin(&root, Some(&old("2"))).0.as_deref(), Some("age 30\n"));
        std::fs::remove_dir_all(&root).unwrap();
    }
    // two games with different people: each keeps theirs, the creator changes the one it was used on
    #[test]
    fn saves_two_people() {
        let root = folder("two_people");
        creates(&root, "age 20\n", Some(""), 1);
        // two new games, one after the other, each with what the creator had at its start
        let (person, mut who) = Who::begin(&root, None);
        assert_eq!(person, None);
        let one = writes(&root, &mut who, "1", "age 20\n", 2);
        creates(&root, "age 40\n", Some("1"), 3); // (the first is the one played last: it says so)
        let (_, mut who) = Who::begin(&root, None);
        let two = writes(&root, &mut who, "2", "age 40\n", 4);
        // that was for the second one
        assert_eq!(Who::begin(&root, Some(&one)).0.as_deref(), Some("age 20\n"));
        assert_eq!(Who::begin(&root, Some(&two)).0.as_deref(), Some("age 40\n"));
        // the creator while the second game is closed
        creates(&root, "age 50\n", Some("2"), 5);
        assert_eq!(plays(&root, &one, 6).0.as_deref(), Some("age 20\n"));
        let (person, two) = plays(&root, &two, 7);
        assert_eq!(person.as_deref(), Some("age 50\n"));
        // and while the first one runs: the saves from then on have the new person, though the old one is still on the screen
        let (_, mut who) = Who::begin(&root, Some(&one));
        creates(&root, "age 60\n", Some("1"), 8);
        assert_eq!(writes(&root, &mut who, "1", "age 20\n", 9).person, "age 60\n");
        creates(&root, "age 70\n", Some("2"), 10);
        let one = writes(&root, &mut who, "1", "age 20\n", 11);
        assert_eq!(Who::begin(&root, Some(&one)).0.as_deref(), Some("age 60\n"));
        assert_eq!(Who::begin(&root, Some(&two)).0.as_deref(), Some("age 70\n"));
        // while a new game runs that has no folder yet
        let (_, mut who) = Who::begin(&root, None);
        creates(&root, "age 80\n", Some(""), 12);
        let three = writes(&root, &mut who, "3", "age 70\n", 13);
        assert_eq!(three.person, "age 80\n");
        assert_eq!(Who::begin(&root, Some(&one)).0.as_deref(), Some("age 60\n"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    // what the player did for somebody comes back as it was, a line that says less is none, and a game from before has done nothing
    #[test]
    fn deeds_are_kept() {
        let deeds = vec![Deed { day: 109_665, who: 70_610, what: u64::MAX - 5, since: 109_610 }, Deed { day: 109_666, who: 3, what: 0, since: 109_666 }];
        let text = Save { world: "42".into(), deeds: deeds.clone(), ..Default::default() }.text();
        assert_eq!(Save::read(&text).unwrap().deeds, deeds);
        assert_eq!(Save::read(&text.replace(" 109610", "")).unwrap().deeds, deeds[1..]);
        assert!(Save::read(&Save { world: "42".into(), ..Default::default() }.text()).unwrap().deeds.is_empty());
    }
    // and who has been killed; a line that cannot be read is left out
    #[test]
    fn the_dead_are_kept() {
        let falls = vec![Fall { day: 109_665, who: 70_610, how: By::Stranger, late: false }, Fall { day: 109_700, who: 3, how: By::Stranger, late: true }];
        let text = Save { world: "42".into(), falls: falls.clone(), ..Default::default() }.text();
        assert_eq!(Save::read(&text).unwrap().falls, falls);
        // (a game from before can have one who was bitten: nobody is any more)
        assert_eq!(Save::read(&text.replace("fallen 109700 3 killed", "fallen 109700 3 bitten")).unwrap().falls, falls[..1]);
        assert!(Save::read(&Save { world: "42".into(), ..Default::default() }.text()).unwrap().falls.is_empty());
    }
    // Who is played, and somebody who goes on after them: at home, on their own day, with nothing in their hands. A game without is written as ever
    #[test]
    fn saves_a_family() {
        let line = "line 2\nnow plays 7\nact 109500 7 plays\n";
        let mut s = Save { world: "42".into(), family: line.into(), clock: Some(200.0), time: [5.5, 2.0, 0.25, 0.5, 0.75, 0.125], known: vec![(3, 0.5)], hunger: Some(Hunger::default()), person: "old".into(), at: [10.0, 20.0, 1.0], ..Default::default() };
        let b = Save::read(&s.text()).unwrap();
        assert!(b.family == line && !b.wakes, "{}", b.family);
        let plain = Save { world: "42".into(), ..Default::default() }.text();
        assert!(!plain.contains("family") && !plain.contains("wakes") && Save::read(&plain).unwrap().family.is_empty());
        let day = 3650 + 8;
        s.goes_on(crate::family::Next { who: 9, day, kept: true }, Some(glam::DVec2::new(1000.0, 2000.0)), Some("new".into()));
        let b = Save::read(&s.text()).unwrap();
        assert!(b.wakes && b.at[..2] == [1000.0, 2000.0] && b.person.trim() == "new" && b.known.is_empty() && b.hunger.is_none(), "{b:?}");
        assert!(b.clock.unwrap().div_euclid(24.0) as i32 == day && (b.time[1] - 12.0).abs() < 0.01, "{:?} {:?}", b.clock, b.time);
        assert_eq!(b.day, (start_day() + day as f32).rem_euclid(365.0) + 1.0);
    }
    // what is known of a broken piece is written down with it; a game from before says nothing
    #[test]
    fn saves_litter() {
        let g = props::Grown::default();
        let thing = |had| Thing { name: FOREST.into(), place: Where::Loose, at: glam::DVec3::ZERO, rot: glam::Quat::IDENTITY, still: false, wood: Some((1, Vec3::ONE, g)), had };
        let s = Save { world: "42".into(), things: [Had::Unknown, Had::Scrap, Had::Kept].map(thing).to_vec(), ..Default::default() };
        let text = s.text();
        assert_eq!(Save::read(&text).unwrap().things.iter().map(|t| t.had).collect::<Vec<_>>(), [Had::Unknown, Had::Scrap, Had::Kept]);
        assert_eq!(text.matches("litter").count(), 2);
    }
    // hunger is written down and read again; a game from before there was any begins like a new one
    #[test]
    fn saves_hunger() {
        let s = Save { world: "42".into(), hunger: Some(Hunger { kcal: 731.25, starved: 3.5 }), ..Default::default() };
        let text = s.text();
        assert_eq!(Save::read(&text).unwrap().hunger, s.hunger);
        let old: String = text.lines().filter(|l| !l.starts_with("hunger")).map(|l| format!("{l}\n")).collect();
        assert_eq!(Save::read(&old).expect("it still opens").hunger, None);
        // saved a moment before the end: there is time to find something
        let h = Hunger::kept(0.0, 47.99);
        assert!(!h.dead() && h.left() > 5.0);
        assert_eq!(Hunger::kept(-5.0, -1.0), Hunger { kcal: 0.0, starved: 0.0 });
    }
    // three in a row: the newest counts, and if that one broke, the one before it
    #[test]
    fn saves_on_the_disk() {
        let dir = std::env::temp_dir().join(format!("treeworld_saves_{}", std::process::id()));
        let one = |n: f64| Save { world: "42".into(), played: n, ..Default::default() };
        for n in 1..=4 {
            one(n as f64).put(&dir).unwrap();
        }
        assert_eq!(Save::open(&dir).unwrap().played, 4.0);
        std::fs::write(dir.join("now.txt"), "treeworld save 1\nworld 42\nat 0 0").unwrap();
        assert_eq!(Save::open(&dir).unwrap().played, 3.0);
        for f in ["now.txt", "before.txt", "before2.txt"] {
            std::fs::remove_file(dir.join(f)).unwrap();
        }
        std::fs::remove_dir(&dir).unwrap();
    }
    // the zoom of the view from above goes with the game; a game from before opens all the same
    #[test]
    fn saves_zoom() {
        let s = Save { world: "42".into(), far: Some(41.5), ..Default::default() };
        let text = s.text();
        assert_eq!(Save::read(&text).unwrap().far, s.far);
        let old: String = text.lines().filter(|l| !l.starts_with("far ")).map(|l| format!("{l}\n")).collect();
        assert_eq!(Save::read(&old).expect("it still opens").far, None);
    }
    // a game of before the city (as version 0.13 wrote it) in a world whose people were made anew: whoever it knew is forgotten, all else goes on
    #[test]
    fn saves_from_before_the_city() {
        let dir = std::env::temp_dir().join(format!("treeworld_anew_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let world = |form: &[u8; 4], people: u32| {
            let b: Vec<u8> = form.iter().copied().chain([7u32, 163, people, 90].iter().flat_map(|n| n.to_le_bytes())).collect();
            std::fs::write(dir.join("people.bin"), b).unwrap();
            people_of(&dir)
        };
        let lies = |name: &str, place: &str, x: f64, y: f64| format!("thing {name} {place} {x} {y} 5 0 0 0 1 1\n");
        let things = [lies("Backpack", "back", 0.0, 1.2), lies("Torch", "in0", 0.0, 1.2), lies("Cupboard", "stands", 3.0, 4.0), lies("Bread", "in2", 3.0, 4.0), lies("Axe", "loose", 104.0, 2.0),
            lies("Crate", "loose", 50.0, 2.1), lies("Rope", "in5", 50.0, 2.1), lies("Knife", "loose", 60.0, 7.5), lies("Sling", "right", 0.0, 1.0)].concat();
        let text = format!("treeworld save 1\nversion 0.13.0\nworld 42\nplayed 100.0\nday 113.25\nat 104 5 0.5\nlook 1 0 3\ntime 1 2 3 4 5 6\nhigh 4.5\nset hills 1.5\n{things}house 7\nhouse 4294967295\nclock 31.5000\n\
            known 5 0.250\nknown 4000000000 1.000\ndeed 109500 12 ab 109400\nfallen 109501 13 killed 0\nfallen 109501 4000000000 bitten 1\nhunger 900 0.5\ngone ab cd\ntaken 1 2 3 4\nperson name Ann\nend\n");
        let old = Save::read(&text).expect("it still opens");
        assert_eq!((old.people.clone(), old.known.len(), old.deeds.len(), old.falls.len(), old.things.len()), (None, 2, 1, 1, 9));
        let mut s = old.clone();
        // (a world without any people: there is nobody to have become another)
        assert!(!s.strangers(None) && s == old);
        let now = world(b"PEO6", 2000);
        assert_eq!(now.as_deref(), Some("364f4550 1727 1890 2000 90"));
        assert!(s.strangers(now.clone()));
        // a building from 100 to 108, and the land at 2
        s.settle(|p| (100.0..108.0).contains(&p.x), |_| 2.0);
        assert!(s.known.is_empty() && s.deeds.is_empty() && s.falls.is_empty() && s.houses.is_empty());
        let left: Vec<_> = s.things.iter().map(|t| (t.name.as_str(), t.place, t.at.y, t.still)).collect();
        assert_eq!(left, [("Backpack", Where::Back, 1.2, true), ("Torch", Where::In(0), 1.2, true), ("Crate", Where::Loose, 2.1, true), ("Rope", Where::In(2), 2.1, true), ("Knife", Where::Loose, 2.8, false), ("Sling", Where::Hand(1), 1.0, true)]);
        let rest = |s: &Save| Save { people: None, known: vec![], deeds: vec![], falls: vec![], houses: vec![], things: vec![], ..s.clone() };
        assert_eq!(rest(&s), rest(&old));
        // written and read again it belongs to these people, and nothing more is lost; but with others it does
        (s.known, s.houses) = (vec![(4_000_000_000, 1.0)], vec![(9, 1890)]);
        s.falls = vec![Fall { day: 59_500, who: u32::MAX, how: By::Stranger, late: true }];
        let mut b = Save::read(&s.text()).unwrap();
        assert!(!b.strangers(now) && b == s);
        assert!(b.clone().strangers(world(b"PEO6", 2001)) && b.strangers(world(b"PEO7", 2000)));
        // the old file stays as it was until the first new one is written, and beside it from then on
        let game = dir.join("game");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("now.txt"), &text).unwrap();
        assert_eq!(Save::open(&game).unwrap().people, None);
        for _ in 0..5 {
            s.put(&game).unwrap();
        }
        let has = |f: &str| std::fs::read_to_string(game.join(f)).ok();
        assert_eq!((has("old1.txt"), has("old2.txt"), has("now.txt")), (Some(text), None, Some(s.text())));
        let _ = std::fs::remove_dir_all(&dir);
    }
    // The same with a whole world, on a device that draws nothing. WORLD: one with a city; if its people are of an older form they are made anew first
    #[test]
    fn saves_into_a_city() {
        needs!(Assets, Library);
        let Ok(dir) = std::env::var("WORLD") else { return println!("SKIPPED: no WORLD") };
        dry_run::ON.store(true, std::sync::atomic::Ordering::Relaxed);
        let dir = Path::new(&dir);
        let was = people_of(dir);
        towns::ready(&|_| {});
        println!("RESULT people {was:?}, now {:?}", people_of(dir));
        // numbers past the end, in a game that is of these people
        let day = worldsim::people::book::Book::read(dir).unwrap().today;
        let falls = [3, 4_000_000_000, u32::MAX].map(|who| Fall { day, who, how: By::Stranger, late: false });
        let deeds = [5, u32::MAX].map(|who| Deed { day, who, what: 1, since: day - 3 });
        today::begin(30.0, &deeds, &falls);
        let r = build_with(init_gpu(), None, 320, 180, &trees_here(), Params::default(), false, None);
        let (b, c) = (towns::people().expect("people"), crate::downtown::get().expect("the city is there from the first start on"));
        assert!(b.died(3) <= b.today && today::fallen(u32::MAX));
        println!("RESULT {} people, {} lots, {} houses in the villages", b.people, c.city.lots.len(), towns::get().unwrap().solids.len());
        // wherever they were, in a room, on a roof or in a wall: they come to stand in the open
        let lots = c.city.lots.iter().step_by((c.city.lots.len() / 60).max(1)).map(|l| c.org + glam::Vec2::from(l.at).as_dvec2());
        let houses = towns::get().unwrap().solids.iter().filter(|s| !s.deck).step_by(97).take(40).map(|s| s.at);
        let (mut n, mut most) = (0, 0.0f64);
        for at in lots.chain(houses) {
            world::set_org(world::org_near(at));
            assert!(towns::built(at), "{at} is the middle of a building");
            let mut s = Save { world: "42".into(), at: [at.x, at.y, 0.0], high: Some(200.0), ..Default::default() };
            let up = world::land_abs(at.x, at.y).0 as f64 + 9.0;
            s.things = vec![Thing { name: "Axe".into(), place: Where::Loose, at: glam::DVec3::new(at.x, up, at.y), rot: glam::Quat::IDENTITY, still: true, wood: None, had: Had::Unknown }];
            assert!(s.strangers(people_of(dir)));
            settle(&mut s, &r);
            assert!(s.things.is_empty());
            let to = glam::DVec2::new(s.at[0], s.at[1]);
            let q = world::to_local2(to);
            let y = crate::downtown::ground(q.x, q.y);
            assert!(!towns::built(to) && towns::out(q, y, 0.4, 1.9, 0.3).length() < 0.01 && towns::top(q, f32::MAX).is_none_or(|t| t < y + 0.3), "{at}: put into something at {to}");
            (n, most) = (n + 1, most.max(to.distance(at)));
        }
        println!("RESULT {n} times out of a building, at most {most:.0} m");
        assert!(most < 250.0);
    }
    // every place a thing can be in is written and read again; a list that is damaged is refused whole, so that the save before it is taken
    #[test]
    fn saves_every_place() {
        let places = [Where::Loose, Where::Hand(0), Where::Hand(1), Where::Both, Where::Back, Where::Stands, Where::In(5)];
        let things: Vec<Thing> = places.iter().enumerate().map(|(k, p)| Thing { name: "Tin of beans".into(), place: *p, at: glam::DVec3::new(1234.5 + k as f64, 2.25, -77.125), rot: glam::Quat::IDENTITY, still: k % 2 == 0, wood: None, had: Had::Unknown }).collect();
        let s = Save { world: "42".into(), things, houses: vec![(7, 1890), (u32::MAX, 0)], ..Default::default() };
        let text = s.text();
        let b = Save::read(&text).expect("it can be read");
        assert_eq!((&b.things, &b.houses), (&s.things, &s.houses));
        // cut off, or with a thing that cannot be read (the numbers of all after it would shift)
        assert!(Save::read(text.trim_end().trim_end_matches("end")).is_none());
        assert!(Save::read(&text.replacen("thing Tin_of_beans left", "thing Tin_of_beans left x", 1)).is_none());
    }
}
