// worldsim <seed>: makes a world into ../worlds/<seed>, or into the folder given after it
// worldsim tell <folder> stories [how many] | job <name> [how many]: the longest chains of what came from what; what came of one job
// worldsim tell <folder> [world | work | ills | place, person, business, home or sickness and its number | anything to look for]
// worldsim page <folder> [<another folder>]: people.html once more, for a world that is there already; in the other folder the same for the net
// worldsim jobs: the cards there are, and which titles have none. JOBS=<folder> before any command: the cards of that folder instead
// worldsim people <folder> [<folder for pictures>]: people for a world that is there already. Nothing else in it changes. The pictures are what
// somebody sees who watches, as bare points (1024 x 1024 x 4 bytes)
// TODAY=1800 before `people` or a seed: the year in which the game begins there. If nothing is said it is people::TODAY, or for `people` the one it had
// worldsim on <folder> <year>: a world with people lives on until New Year of that year, as it does while it is played, and is written anew
// worldsim animals <folder> [years]: the animals for a world that has its people. RAYON_NUM_THREADS says on how many threads (12)
// worldsim beasts <folder>: what is in its animals.bin
// worldsim line <folder> [which way of playing] [years] [players]: somebody is played there by simple rules, life after life, and it is told
// worldsim line <folder> play [file]: play yourself, in words
// worldsim live <folder> <person> [days]: what somebody and their household do all day (docs/MODERN_CITY_PLAN.md, lane 4)
// worldsim plan <folder> [<folder for the pictures>]: the plan of its city from above, plan.png and plan_middle.png, out of city.bin. With
// `rough <year>` after both: no people are needed, a town by rough numbers grows on the land until then, in seconds
struct Say(std::time::Instant, Option<std::path::PathBuf>, std::sync::atomic::AtomicUsize);
impl worldsim::look::Watch for Say {
    fn looks(&self) -> bool {
        self.1.is_some()
    }
    fn show(&self, m: &worldsim::look::Moment) {
        let Some(d) = &self.1 else { return };
        let k = self.2.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if m.what.contains(" ill, ") {
            let _ = std::fs::write(d.join(format!("{k:04}.raw")), m.px.concat());
            println!("\r{k:04} {}: {}", m.when, m.what);
        }
    }
    fn part(&self, p: f32) {
        use std::io::Write;
        print!("\r{:5.1} %  {:.0} s ", p * 100.0, self.0.elapsed().as_secs_f32());
        let _ = std::io::stdout().flush();
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    // JOBS=<folder>: the cards in it instead of those in the program, so that a card can be tried without building anything
    if let Ok(d) = std::env::var("JOBS") {
        match worldsim::people::jobs::Cards::folder(d.as_ref()) {
            Ok(c) => worldsim::people::jobs::take(c),
            Err(w) => {
                eprintln!("{}", w.join("\n"));
                std::process::exit(2);
            }
        }
    }
    let today = std::env::var("TODAY").ok().map(|s| s.parse().unwrap_or_else(|_| { eprintln!("TODAY={s} is no year"); std::process::exit(2) }));
    if a.get(1).is_some_and(|s| s == "jobs") {
        let c = worldsim::people::jobs::cards();
        c.all.iter().for_each(|k| println!("{:24} {} works, {} dangers: {}", k.job, k.works.len(), k.dangers.len(), k.titles.iter().map(|t| t.0.as_str()).collect::<Vec<_>>().join(", ")));
        println!("{} titles without a card: {}", c.bare().len(), c.bare().join(", "));
        c.waits.iter().for_each(|w| println!("not there yet: {w}"));
        return;
    }
    if a.get(1).is_some_and(|s| s == "plan") {
        let dir: &std::path::Path = a.get(2).expect("the folder of a world").as_ref();
        let to: &std::path::Path = a.get(3).map_or(dir, |s| s.as_ref());
        let rough = a.get(4).is_some_and(|s| s == "rough").then(|| a.get(5).and_then(|s| s.parse().ok()).unwrap_or(2026));
        match worldsim::threads(4).install(|| worldsim::city::draw::plan(dir, "../library".as_ref(), to, rough)) {
            Ok(s) => println!("{s}"),
            Err(e) => {
                eprintln!("{}: {e}", dir.display());
                std::process::exit(1);
            }
        }
        return;
    }
    if a.get(1).is_some_and(|s| s == "line") {
        std::process::exit(worldsim::threads(2).install(|| worldsim::people::lineage::command(&a[2..])));
    }
    if a.get(1).is_some_and(|s| s == "live") {
        std::process::exit(worldsim::household::command(&a[2..]));
    }
    if a.get(1).is_some_and(|s| s == "people" || s == "on") {
        let t = std::time::Instant::now();
        let (dir, library): (&std::path::Path, &std::path::Path) = (a.get(2).expect("the folder of a world").as_ref(), "../library".as_ref());
        let r = worldsim::threads(4).install(|| {
            let say = |d: Option<&String>| Say(t, d.map(|d| d.into()), Default::default());
            match (a[1].as_str(), today) {
                ("on", _) => worldsim::people::on(dir, library, a.get(3).and_then(|y| y.parse().ok()).expect("until which year"), &say(None)),
                (_, Some(y)) => worldsim::people::until(dir, library, y, &say(a.get(3))),
                _ => worldsim::people::run(dir, library, &say(a.get(3))),
            }
        });
        match r {
            Ok(s) => println!("\n{s}\n{:.1} s", t.elapsed().as_secs_f32()),
            Err(e) => {
                println!("\n{e:?}");
                std::process::exit(1);
            }
        }
        return;
    }
    if a.get(1).is_some_and(|s| s == "animals") {
        let t = std::time::Instant::now();
        let dir = a.get(2).expect("the folder of a world");
        let years: i32 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(worldsim::beasts::YEARS);
        let full: f32 = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(0.8);
        let threads = std::env::var("RAYON_NUM_THREADS").ok().and_then(|s| s.parse().ok()).unwrap_or(12);
        let r = worldsim::threads(threads).install(|| worldsim::beasts::run(dir.as_ref(), years, full, &Say(t, None, Default::default())));
        match r {
            Ok(rep) => {
                println!("\n{}\n{:.1} s", rep.summary, t.elapsed().as_secs_f32());
                if !rep.ok {
                    std::process::exit(1);
                }
            }
            Err(e) => {
                println!("\n{e:?}");
                std::process::exit(1);
            }
        }
        return;
    }
    if a.get(1).is_some_and(|s| s == "beasts") {
        use worldsim::beasts::{io, kinds::{KINDS, NB, NS, SMALL_KINDS}};
        let Some(f) = io::read(a.get(2).expect("the folder of a world").as_ref()) else { return println!("no animals.bin there that can be read") };
        println!("seed {}, year {}, {} animals", f.seed, f.years, f.beasts.len());
        for k in 0..NB {
            let l: Vec<_> = f.beasts.iter().filter(|b| b.kind as usize == k).collect();
            let grown = l.iter().filter(|b| f.years * 365 - b.born >= KINDS[k].first).count();
            println!("{:14} {:6} alive, {:6} grown, {:6} male, {:5} herds, died out {}", KINDS[k].name, l.len(), grown, l.iter().filter(|b| b.male).count(), l.iter().map(|b| b.herd).collect::<std::collections::HashSet<_>>().len(), f.died_out[k]);
        }
        for k in 0..NS {
            let l: Vec<u64> = f.small.iter().map(|p| p[k] as u64).filter(|n| *n > 0).collect();
            println!("{:14} {:10} in {:6} patches, at most {}", SMALL_KINDS[k].name, l.iter().sum::<u64>(), l.len(), l.iter().max().unwrap_or(&0));
        }
        return;
    }
    if a.get(1).is_some_and(|s| s == "page") {
        let dir = a.get(2).expect("the folder of a world");
        if let Err(e) = worldsim::people::book::page::again(dir.as_ref(), a.get(3).map(|s| s.as_ref())) {
            eprintln!("{dir}: {e}");
            std::process::exit(1);
        }
        return println!("{dir}/people.html");
    }
    if a.get(1).is_some_and(|s| s == "tell") {
        use worldsim::people::book::{Book, To};
        let stop = |why: String| -> ! {
            eprintln!("{why}");
            std::process::exit(2)
        };
        let Some(dir) = a.get(2) else { stop("Which world? worldsim tell <folder of a world>".into()) };
        let Some(b) = Book::read(dir.as_ref()) else { stop(format!("{dir}: no people.bin there that can be read")) };
        let most = |i: usize, usual: usize| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(usual);
        if a.get(3).is_some_and(|s| s == "stories") {
            return println!("{}", b.stories(most(4, 15)));
        }
        if a.get(3).is_some_and(|s| s == "job") {
            return println!("{}", b.job_tales(a.get(4).map_or("", |s| s.as_str()), most(5, 15)));
        }
        // a page that is one of many is asked for by its number
        let many = match a.get(3).map_or("", |s| s.as_str()) {
            "place" => Some(b.places.len()),
            "person" => Some(b.people),
            "business" => Some(b.firms),
            "home" => Some(b.homes),
            "sickness" => Some(b.strains.len()),
            _ => None,
        };
        let n: u32 = match (many, a.get(4)) {
            (Some(many), given) => match given.map_or(Ok(0), |s| s.parse::<u32>()) {
                Ok(n) if (n as usize) < many => n,
                _ => stop(format!("There is no {} {}: this world has {many}, counted from 0.", a[3], given.map_or("0", |s| s.as_str()))),
            },
            _ => 0,
        };
        let to = match a.get(3).map_or("world", |s| s.as_str()) {
            "world" => To::World,
            "work" => To::Work,
            "ills" => To::Ills,
            "place" => To::Place(n),
            "person" => To::Person(n),
            "business" => To::Firm(n),
            "home" => To::Home(n),
            "sickness" => To::Strain(n),
            t => return b.search(t, 40).iter().for_each(|r| println!("{:30} {:30} {:?}", r.0, r.1, r.2)),
        };
        println!("{}", b.page(to).plain());
        return;
    }
    let seed: u32 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(42);
    // a word that is no command must not make world 42, least of all into the folder of another world
    if let Some(word) = a.get(1).filter(|s| s.parse::<u32>().is_err()) {
        eprintln!("`{word}` is neither a command nor a seed. Commands: people, on, animals, beasts, live, page, jobs, tell. A seed is a whole number up to {}.", u32::MAX);
        std::process::exit(2);
    }
    let out = a.get(2).cloned().unwrap_or_else(|| format!("../worlds/{seed}"));
    let threads = std::env::var("THREADS").ok().and_then(|s| s.parse().ok()).unwrap_or(8);
    let pool = worldsim::threads(threads);
    let r = pool.install(|| worldsim::make_until(seed, today.unwrap_or(worldsim::people::TODAY), "../library".as_ref(), out.as_ref(), &Say(std::time::Instant::now(), None, Default::default())));
    println!("\n{out}: {r:?}");
    if r.is_err() {
        std::process::exit(1);
    }
}
