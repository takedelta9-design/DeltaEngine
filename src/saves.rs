// A game on the disk: saves/<number>/now.txt, plain text, everything in one file so that it is either all there or not. A new one is written
// beside it and then takes its place; the two before it are kept. Whoever reads one takes the newest that has its last line.
//   in it: the world, where the player stands and looks, day and weather, what there is (in hands, bags, on the back, lying about), what was
//   taken out of the forest, and the person. Not in it: other people and birds, they come anew.
use super::creator::act::hands;
use super::creator::goods::{self, Look, Place};
use super::creator::stage::{Item, Shape};
use super::creator::stores;
use super::creator::Scene;
use super::hunger::Hunger;
use super::*;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const DIR: &str = "saves";
const FORM: u32 = 1; // raise it when older programs could no longer read what is written
const FILES: [&str; 4] = ["now.txt", "new.txt", "before.txt", "before2.txt"];
const FOREST: &str = "Forest";
const PERSON: &str = "characters/last.txt";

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
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Save {
    pub id: String, // its folder; empty: it has none yet
    pub version: String,
    pub world: String,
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
    pub houses: Vec<u32>, // the houses in which something was moved: all their things are in the list
    pub clock: Option<f64>, // hours since the midnight before the first day
    pub known: Vec<(u32, f32)>, // the people of the towns the player has talked to, and what they think of them
    pub gone: Vec<u64>, // the animals that have died
    pub hunger: Option<Hunger>, // games from before there was hunger do not say
    pub person: String,
    pub when: Option<SystemTime>,
}
fn nums(t: &str) -> Vec<f64> {
    t.split_whitespace().map_while(|x| x.parse::<f64>().ok().filter(|v| v.is_finite())).collect()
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
        Some(Thing { name, place, at: glam::DVec3::new(n[0], n[1], n[2]), rot, still: n[7] != 0.0, wood: None })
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
        s.clock = Some(folk.clock);
        s.known = folk.known.iter().map(|(w, l)| (*w, *l)).collect();
        s.known.sort_by_key(|k| k.0);
        s.gone = r.birds.borrow().iter().flat_map(|b| b.fauna.gone.iter().copied()).collect();
        s.gone.sort();
        s.scene(sc);
        s
    }
    // the part of it that the person and their things are
    fn scene(&mut self, sc: &Scene) {
        let at = world::to_abs2(sc.place);
        self.at = [at.x, at.y, sc.world_facing() as f64];
        self.high = Some(sc.act.ground());
        self.person = sc.text();
        self.hunger = Some(sc.hunger);
        let h = &sc.act.hands;
        let (keep, houses) = sc.stage.worth_keeping();
        self.houses = houses;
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
            Thing { name: name.into(), place, at: world::to_abs(it.at), rot: it.rot, still: it.still, wood }
        }).collect();
        self.things.extend(sc.stage.unread.iter().cloned());
        self.taken = sc.stage.taken.iter().map(|t| (t.slot, t.tag, t.cell)).collect();
    }
    pub fn text(&self) -> String {
        let mut o = format!("treeworld save {FORM}\nversion {}\nworld {}\nplayed {:.1}\nday {}\n", self.version, self.world, self.played, self.day);
        let list = |v: &[f32]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ");
        o += &format!("at {} {} {}\nlook {}\ntime {}\n", self.at[0], self.at[1], self.at[2], list(&self.look), list(&self.time));
        self.far.iter().for_each(|f| o += &format!("far {f}\n"));
        self.high.iter().for_each(|h| o += &format!("high {h}\n"));
        self.sets.iter().for_each(|(n, v)| o += &format!("set {n} {v}\n"));
        self.things.iter().for_each(|t| o += &t.text());
        self.houses.iter().for_each(|h| o += &format!("house {h}\n"));
        self.clock.iter().for_each(|c| o += &format!("clock {c:.4}\n"));
        self.known.iter().for_each(|(w, l)| o += &format!("known {w} {l:.3}\n"));
        self.hunger.iter().for_each(|h| o += &format!("hunger {} {}\n", h.kcal, h.starved));
        self.gone.chunks(12).for_each(|l| o += &format!("gone {}\n", l.iter().map(|i| format!("{i:x}")).collect::<Vec<_>>().join(" ")));
        self.taken.iter().for_each(|(s, t, c)| o += &format!("taken {s} {t} {} {}\n", c.x, c.y));
        self.person.lines().for_each(|l| o += &format!("person {l}\n"));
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
            match k {
                "version" => s.version = v.into(),
                "world" => s.world = v.into(),
                "played" => s.played = v.parse().ok()?,
                "day" => s.day = v.parse().ok()?,
                "at" => (s.at, placed) = (some(v)?, true),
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
                "taken" => s.taken.extend(some::<4>(v).map(|n| (n[0] as u32, n[1] as u32, glam::IVec2::new(n[2] as i32, n[3] as i32)))),
                "house" => s.houses.push(v.trim().parse().ok()?),
                "clock" => s.clock = v.trim().parse().ok().filter(|c: &f64| c.is_finite() && *c >= 0.0),
                "known" => s.known.extend(some::<2>(v).map(|n| (n[0] as u32, n[1] as f32))),
                "hunger" => s.hunger = some::<2>(v).map(|n| Hunger { kcal: n[0] as f32, starved: n[1] as f32 }),
                "gone" => s.gone.extend(v.split_whitespace().filter_map(|i| u64::from_str_radix(i, 16).ok())),
                "person" => s.person += &format!("{v}\n"),
                _ => {}
            }
        }
        (placed && !s.world.is_empty()).then_some(s)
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
        std::thread::spawn(move || self.put(&PathBuf::from(DIR).join(&self.id)))
    }
    // ---- back into the game
    pub fn params(&self, p: &mut Params) {
        for (n, v) in &self.sets {
            p.set(n, *v);
        }
    }
    // the person as saved. None: they were changed in the creator since then, and come as they are there
    pub fn person_now(&self) -> Option<String> {
        let changed = std::fs::metadata(PERSON).and_then(|m| m.modified()).ok();
        let later = matches!((changed, self.when), (Some(c), Some(w)) if c > w);
        (!later && !self.person.is_empty()).then(|| self.person.clone())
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
        sc.hunger = self.hunger.map_or(Hunger::default(), |h| Hunger::kept(h.kcal, h.starved));
    }
    // everything there was, to where it was. They have to stand there already
    pub fn things(&self, sc: &mut Scene) {
        self.touched(sc);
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
            (i.rot, i.shown, i.still) = (t.rot, (at, t.rot), t.still);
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
        assert!(t.sc.stage.lift(77).is_some());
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
    // every place a thing can be in is written and read again; a list that is damaged is refused whole, so that the save before it is taken
    #[test]
    fn saves_every_place() {
        let places = [Where::Loose, Where::Hand(0), Where::Hand(1), Where::Both, Where::Back, Where::Stands, Where::In(5)];
        let things: Vec<Thing> = places.iter().enumerate().map(|(k, p)| Thing { name: "Tin of beans".into(), place: *p, at: glam::DVec3::new(1234.5 + k as f64, 2.25, -77.125), rot: glam::Quat::IDENTITY, still: k % 2 == 0, wood: None }).collect();
        let s = Save { world: "42".into(), things, houses: vec![7, u32::MAX], ..Default::default() };
        let text = s.text();
        let b = Save::read(&text).expect("it can be read");
        assert_eq!((&b.things, &b.houses), (&s.things, &s.houses));
        // cut off, or with a thing that cannot be read (the numbers of all after it would shift)
        assert!(Save::read(text.trim_end().trim_end_matches("end")).is_none());
        assert!(Save::read(&text.replacen("thing Tin_of_beans left", "thing Tin_of_beans left x", 1)).is_none());
    }
}
