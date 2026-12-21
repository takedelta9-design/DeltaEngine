// worldsim <seed>: makes a world into ../worlds/<seed>, or into the folder given after it
// worldsim tell <folder> [world | work | ills | place, person, business, home or sickness and its number | anything to look for]
// worldsim people <folder> [<folder for pictures>]: people for a world that is there already. Nothing else in it changes. The pictures are what
// somebody sees who watches, as bare points (1024 x 1024 x 4 bytes)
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
    if a.get(1).is_some_and(|s| s == "people") {
        let t = std::time::Instant::now();
        let dir = a.get(2).expect("the folder of a world");
        let r = worldsim::threads(4).install(|| worldsim::people::run(dir.as_ref(), "../library".as_ref(), &Say(t, a.get(3).map(|d| d.into()), Default::default())));
        match r { Ok(s) => println!("\n{s}\n{:.1} s", t.elapsed().as_secs_f32()), Err(e) => println!("\n{e:?}") }
        return;
    }
    if a.get(1).is_some_and(|s| s == "tell") {
        use worldsim::people::book::{Book, To};
        let b = Book::read(a.get(2).expect("the folder of a world").as_ref()).expect("no people.bin there that can be read");
        let n: u32 = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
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
    let out = a.get(2).cloned().unwrap_or_else(|| format!("../worlds/{seed}"));
    let threads = std::env::var("THREADS").ok().and_then(|s| s.parse().ok()).unwrap_or(8);
    let pool = worldsim::threads(threads);
    let r = pool.install(|| worldsim::make(seed, "../library".as_ref(), out.as_ref(), &Say(std::time::Instant::now(), None, Default::default())));
    println!("\n{out}: {r:?}");
}
