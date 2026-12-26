// A world, made the way worlds are: plates that drift and collide, rivers and ice that wear the land down, trees that come back after the
// cold. The game runs it on threads of its own and shows what happens (src/making.rs there); `cargo run --release <seed>` makes one without.
pub mod city;
pub mod climate;
pub mod fine;
pub mod flow;
pub mod grid;
pub mod beasts;
pub mod ground;
pub mod household;
pub mod ice;
pub mod laid;
pub mod lanes;
pub mod life;
pub mod look;
pub mod names;
pub mod people;
pub mod plates;
pub mod water;
use grid::*;
use look::{Moment, Part, Tape, Watch};
use plates::*;
use rayon::prelude::*;
use std::path::Path;

pub const N: usize = 512; // cells of 512 m
// the same with each of them, several at a time (for the game, which has no other use for rayon)
pub fn each<T: Send>(l: &mut [T], f: impl Fn(&mut T) + Sync + Send) {
    l.par_iter_mut().with_max_len(1).for_each(f);
}
pub fn both(a: impl FnOnce() + Send, b: impl FnOnce() + Send) {
    rayon::join(a, b);
}
pub fn threads(n: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new().num_threads(n).build().expect("threads")
}
const STEPS: usize = 250; // of 2 million years
#[derive(Debug)]
pub enum End {
    Stopped,
    Broke(String),
}
impl From<std::io::Error> for End {
    fn from(e: std::io::Error) -> End {
        use std::io::ErrorKind::{QuotaExceeded, StorageFull};
        End::Broke(if matches!(e.kind(), StorageFull | QuotaExceeded) { format!("{FULL} ({e})") } else { e.to_string() })
    }
}
// How such an error begins. It is not the fault of the world: what is missing for it can be made another time
const FULL: &str = "the disk is full";
// library: the folder with `trees` and `plants`. out: where the world goes. What is done so far is kept there too, so that a world that was
// stopped goes on where it was; a finished one has a world.json, which is written last.
// how much of the time the land takes, and the people; the rest are the animals
const LAND: f32 = 0.40;
const FOLK: f32 = 0.07;
pub fn make(seed: u32, library: &Path, out: &Path, watch: &dyn Watch) -> Result<(), End> {
    make_until(seed, people::TODAY, library, out, watch)
}
// `today`: the year on whose first day the game begins there
pub fn make_until(seed: u32, today: i32, library: &Path, out: &Path, watch: &dyn Watch) -> Result<(), End> {
    std::fs::create_dir_all(out)?;
    let (state, land, whole) = (out.join("state.part"), out.join("land.part"), out.join("world.part"));
    if !whole.exists() {
        grow(seed, library, out, &Part(watch, 0.0, LAND), &state, &land)?;
    }
    // the pictures of the land, in one file; here, so that it is made good if the disk was full
    Tape::join(out, 3)?;
    // a world without people is still a world: whatever goes wrong with them does not take it away
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| people::until(out, library, today, &Part(watch, LAND, FOLK)))) {
        Ok(Err(End::Stopped)) => return Err(End::Stopped),
        Ok(Err(End::Broke(s))) if s.starts_with(FULL) => return Err(End::Broke(s)),
        Ok(Err(End::Broke(s))) => eprintln!("no people: {s}"),
        Ok(Ok(s)) => println!("{s}"),
        Err(_) => eprintln!("no people: see above"),
    }
    // nor without animals: the game then puts some where the land suits them
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| beasts::make(out, &Part(watch, LAND + FOLK, 1.0 - LAND - FOLK)))) {
        Ok(Err(End::Stopped)) => return Err(End::Stopped),
        Ok(Err(End::Broke(s))) if s.starts_with(FULL) => return Err(End::Broke(s)),
        Ok(Err(End::Broke(s))) => eprintln!("no animals: {s}"),
        Ok(Ok(r)) => println!("{}", r.summary),
        Err(_) => eprintln!("no animals: see above"),
    }
    std::fs::rename(whole, out.join("world.json"))?;
    let _ = std::fs::remove_file(state);
    let _ = std::fs::remove_file(land);
    Ok(())
}
// the land and what grows on it
fn grow(seed: u32, library: &Path, out: &Path, watch: &dyn Watch, state: &Path, land: &Path) -> Result<(), End> {
    if let Some(what) = life::missing(library) {
        return Err(End::Broke(what));
    }
    let (f, level) = match load(N, NF + 1, state) {
        Some(s) => s,
        None => {
            let s = history(seed, watch, Tape::new(out, 0)?)?;
            save(&s.0, s.1, state)?;
            s
        }
    };
    let n = 4096;
    let (h, level) = match load(n, 1, land) {
        Some((mut h, l)) => (h.remove(0), l),
        None => {
            let (h, l) = fine::finish(f.clone(), level, seed, watch, Tape::new(out, 1)?)?;
            let h = [h];
            save(&h, l, land)?;
            let [h] = h;
            (h, l)
        }
    };
    life::run(f, h, level, seed, library, out, watch, Tape::new(out, 2)?)?;
    Ok(())
}
// how easily the rock gives: loose stuff quickly, what was deep down slowly
pub fn softness(f: &[Field], seed: u32) -> Field {
    let n = f[SED].n;
    Field::make(n, |x, y| {
        let i = y * n + x;
        let sed = step(0.0, 600.0, f[SED].v[i]);
        let hard = step(1500.0, 9000.0, f[WORN].v[i]);
        let (fx, fy) = (x as f32 / n as f32, y as f32 / n as f32);
        0.95 * (1.0 + 1.2 * sed) * (1.0 - 0.45 * hard) * (1.2 * fbm(fx, fy, 22, 4, 0.6, seed + 400)).exp()
    })
}
// what works on the land: rain that runs off, and frost where it is cold or dry
pub fn works(c: &climate::Climate, n: usize) -> Field {
    Field { n, v: c.run.to(n).v.iter().map(|r| (r.max(0.0) + 190.0) / 560.0).collect() }
}
fn save(f: &[Field], level: f32, path: &Path) -> Result<(), End> {
    let b: Vec<u8> = [level].iter().chain(f.iter().flat_map(|f| &f.v)).flat_map(|x| x.to_le_bytes()).collect();
    let new = path.with_extension("new");
    std::fs::write(&new, b)?;
    std::fs::rename(new, path)?;
    Ok(())
}
fn load(n: usize, many: usize, path: &Path) -> Option<(Vec<Field>, f32)> {
    let b = std::fs::read(path).ok()?;
    if b.len() != (n * n * many + 1) * 4 {
        return None;
    }
    let x: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    Some((x[1..].chunks(n * n).map(|c| Field { n, v: c.to_vec() }).collect(), x[0]))
}
// half a billion years of drifting plates; what it leaves: the fields of the crust, then how fast the ground rises
fn history(seed: u32, watch: &dyn Watch, mut tape: Tape) -> Result<(Vec<Field>, f32), End> {
    let n = N;
    let mut w = Crust::new(n, seed);
    let mut level = 0.0f32;
    let mut lift = Field::new(n, 0.0);
    let mut c = climate::climate(&w.f[HIGH], level, 0.5, 0.0, seed, n, None);
    for k in 0..STEPS {
        w.step();
        lift.v.iter_mut().zip(&w.rose.v).for_each(|(l, r)| *l = *l * 0.9 + r * 0.1);
        // the sea: as much water as there is room for
        let want = w.f[HIGH].share(0.44);
        level += (want - level) * if k == 0 { 1.0 } else { 0.12 };
        let sea = flow::ocean(&w.f[HIGH], level, 0.004);
        if k % 4 == 0 {
            c = climate::climate(&w.f[HIGH], level, 0.5, 0.0, seed, n, Some(&c));
        }
        let before = w.f[HIGH].clone();
        let f = flow::flow(&w.f[HIGH], &sea, level, 0.7, k as u32);
        let q = f.gather(&works(&c, n));
        let soft = softness(&w.f, seed);
        let h = &mut w.f[HIGH];
        let out = flow::carve(h, &f, &q, &soft, &sea, 1.7);
        flow::creep(h, 0.06, |_| true);
        flow::delta(h, &sea, level, out, 20);
        let mut gone = Field { n, v: before.v.iter().zip(&h.v).map(|(a, b)| a - b).collect() };
        gone.v.iter_mut().zip(&sea).for_each(|(g, s)| if *s { *g = g.min(0.0) });
        w.unload(&gone);
        let warm = &c.warm;
        for i in 0..n * n {
            let z = w.f[HIGH].v[i] - level;
            if sea[i] && z > -70.0 && warm.v[i] > 15.0 {
                w.f[LIME].v[i] += 22.0;
            } else if !sea[i] && z < 60.0 && c.rain.v[i] > 1100.0 && gone.v[i] < 0.0 {
                w.f[COAL].v[i] += 3.0;
            } else if !sea[i] && c.run.v[i] < 25.0 && f.fill.v[i] > w.f[HIGH].v[i] + 1.0 {
                w.f[SALT].v[i] += 5.0;
            }
        }
        watch.part(k as f32 / STEPS as f32 * 0.30);
        if watch.stop() {
            return Err(End::Stopped);
        }
        let m = look::M;
        let h = w.f[HIGH].to(m);
        let fine = Field::make(m, |x, y| {
            let (a, b) = h.slope(x as i32, y as i32);
            let s = a.hypot(b);
            let z = h.v[y * m + x] + (s * 130.0 + 2.0) * fbm(x as f32 / m as f32, y as f32 / m as f32, 128, 3, 0.6, seed);
            let i = (y / 2) * n + x / 2;
            if w.f[CONT].v[i] < 0.4 && w.f[VOLC].v[i] < 0.5 { z.min(level - 30.0) } else { z }
        });
        // plants come to the land in the middle of the story
        let t = k as f32 / STEPS as f32;
        let green = smooth((t - 0.28) / 0.3);
        let (warm, rain, wide) = (c.warm.to(m), c.rain.to(m), q.to(m));
        let ground: Vec<look::Rgb> = (0..m * m).into_par_iter().map(|i| {
            let (a, b) = fine.slope((i % m) as i32, (i / m) as i32);
            let g = look::land(warm.v[i], rain.v[i], a.hypot(b), green);
            look::mix(g, [0.035, 0.11, 0.19], step(250.0, 2200.0, wide.v[i]) * 0.85)
        }).collect();
        let px = look::draw(&look::Scene { high: &fine, level, ground: &ground, ice: None, lava: Some(&w.f[VOLC]), edge: Some(&w.edge) });
        let what = if t < 0.25 { "Plates drift on the hot rock below. Where they collide, the land folds up." } else if t < 0.5 { "Where plates tear apart, new sea floor wells up between them." } else if t < 0.75 { "Plants have reached the land." } else { "Continents tear and grow together again." };
        let moment = Moment { px, when: look::ago((STEPS - k) as f32 * DT + fine::LONG_AGO), what: what.into() };
        watch.show(&moment);
        if k % 4 == 0 {
            tape.add(&moment)?;
        }
    }
    let mut f = w.f;
    f.push(lift);
    Ok((f, level))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_full_disk_is_told_apart_from_a_broken_world() {
        let End::Broke(full) = End::from(std::io::Error::from(std::io::ErrorKind::StorageFull)) else { panic!() };
        let End::Broke(other) = End::from(std::io::Error::from(std::io::ErrorKind::NotFound)) else { panic!() };
        assert!(full.starts_with(FULL) && !other.starts_with(FULL), "{full} / {other}");
    }
}
