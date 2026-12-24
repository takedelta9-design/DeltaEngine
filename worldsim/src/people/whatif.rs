// What if? The same world twice, two years long, with one thing changed for one person: how many live differently then, and how near they are to
// where it began. What comes to one should reach those around them and leave strangers alone. For whoever works on it: `WHATIF=1`, in the report.
use super::lives::{thing, JOY};
use super::*;

type Life = (i32, u8, u32, u32, u32, usize);
impl Sim<'_> {
    // how it stands with everybody, by their key, for the numbers of who comes later are not the same in both
    fn lots(&self) -> HashMap<u32, Life> {
        self.all.iter().map(|p| (p.key, (p.died, p.cause as u8, self.key(p.partner), if p.job == NONE { NONE } else { self.firms[p.job as usize].key }, self.homes[p.home as usize].place, p.kids.len()))).collect()
    }
    fn told(&self, from: i32) -> HashMap<(u32, i32, String), u32> {
        let l = self.lives.past.iter().filter(|h| h.day >= from);
        l.map(|h| ((self.key(h.who), h.day, self.lives.texts[h.text as usize].clone()), h.place)).collect()
    }
}
// read again from its file, does it go on the same? How much is built in the years after those of history, and does anything move or stand in the way
pub fn goes_on(s: &Sim, dir: &Path) {
    let clock = std::time::Instant::now();
    let Some(living::Living { kept, laid, view, .. }) = living::Living::read(dir, Path::new(".")) else { return println!("WHATIF living.bin cannot be read") };
    let Some(mut x) = Sim::again(s.land, &kept) else { return println!("WHATIF what was kept cannot be read again") };
    let b = clock.elapsed().as_secs_f32();
    let plots = |s: &Sim| s.places.iter().map(|p| p.plots).collect::<Vec<u32>>();
    let (mut y, before, kept_free) = (x.clone(), plots(s), laid.plans.iter().map(|p| p.plots.len() as u32).collect::<Vec<_>>());
    println!("WHATIF living.bin {:.1} MB, read in {b:.1} s", std::fs::metadata(dir.join("living.bin")).map_or(0, |m| m.len()) as f32 / 1e6);
    let mut l = laid.clone();
    for _ in 0..4 {
        let was = x.clone();
        let clock = std::time::Instant::now();
        x.goes_on();
        let t = clock.elapsed().as_secs_f32();
        y.goes_on();
        let same = x.keep() == y.keep();
        let clock = std::time::Instant::now();
        l = l.later(&x);
        let u = clock.elapsed().as_secs_f32();
        // the morning after the last day has to show all of the year
        let show = |s: &Sim, laid: &town::Laid, day: i32| columns(s, laid, view, day);
        let (all, end) = (show(&x, &l, x.now() + YEAR), show(&x.clone().morning(&was, x.now() + YEAR), &l, x.now() + YEAR));
        let clock = std::time::Instant::now();
        let mid = x.clone().morning(&was, x.now() + 165);
        let v_ = clock.elapsed().as_secs_f32();
        for day in [1, 40, 165, 300, YEAR] {
            let m = if day == 165 { mid.clone() } else { x.clone().morning(&was, x.now() + day) };
            println!("WHATIF the city on day {day}: {:?}", m.plan_wrong(x.now() + day).iter().map(|w| w.1).collect::<Vec<_>>());
        }
        let b = living::Living::shown(&mid, &l, view, x.now() + 165);
        // the words among the numbers by their names, the rest one by one
        let parts = |o: &[u32]| -> (serde_json::Value, Vec<u32>) { let n = 16 + o[9] as usize / 4; (serde_json::from_slice(&o[16..n].iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap(), o[n..].to_vec()) };
        let ((v, d), (v2, d2)) = (parts(&all), parts(&end));
        let words: Vec<String> = v.as_object().unwrap().iter().filter(|(k, w)| v2[k.as_str()] != **w).map(|(k, w)| { let (a, b) = (w.as_array(), v2[k.as_str()].as_array()); let i = a.zip(b).and_then(|(a, b)| a.iter().zip(b).position(|x| x.0 != x.1)).unwrap_or(0); format!("{k} {i}: {} | {}", w[i], v2[k.as_str()][i]) }).collect();
        let (np, first) = (x.all.len(), d.iter().zip(&d2).position(|a| a.0 != a.1));
        println!("WHATIF the last morning shows all of the year: {} of {} numbers differ, the first {first:?} (of {np} people), and {words:?}; a morning in {v_:.2} s, to be read in {:.2} s: {}", d.iter().zip(&d2).filter(|a| a.0 != a.1).count() + d.len().abs_diff(d2.len()), d.len(), clock.elapsed().as_secs_f32() - v_, b.is_some());
        let now = plots(&x);
        let more: Vec<(u32, u32)> = before.iter().zip(&now).map(|(a, b)| (b - a, *a)).filter(|m| m.0 > 0).collect();
        let out = now.iter().zip(&kept_free).map(|(a, b)| a.saturating_sub(*b)).sum::<u32>();
        let moved = laid.homes.iter().zip(&l.homes).chain(laid.firms.iter().zip(&l.firms)).filter(|(a, b)| a.at != b.at || a.way != b.way || a.half != b.half).count();
        let streets: Vec<_> = l.plans.iter().flat_map(|p| p.streets.iter().copied()).collect();
        println!("WHATIF year {} in {t:.1} s, twice the same: {same}; {} live; laid out in {u:.1} s; plots since year {}: {} more in {} places, at most {:?}, {out} more than were kept free; {moved} buildings of before stand elsewhere; {:?}", x.year, x.living.len(), s.year, more.iter().map(|m| m.0).sum::<u32>(), more.len(), more.iter().max(), town::faults(s.land, &l.today(&x), &streets, &l.roads));
    }
}
pub fn tell(s: &Sim) {
    let start = s.now();
    let mut s = s.clone();
    s.old = [s.all.len(), s.homes.len(), s.firms.len()]; // as after the end of history
    let s = &s;
    let on = |mut x: Sim| -> Vec<(HashMap<u32, Life>, HashMap<(u32, i32, String), u32>)> { (0..2).map(|_| { x.count(); x.year(); x.year += 1; (x.lots(), x.told(start)) }).collect() };
    let usual = on(s.clone());
    // somebody in the middle of life, with a family and work, with something put aside and with nothing, from the largest place, from a middling one and from a small one
    let mut l: Vec<usize> = (0..s.places.len()).filter(|p| s.places[*p].to == ALIVE && s.places[*p].pop > 60).collect();
    l.sort_by_key(|p| std::cmp::Reverse(s.places[*p].pop));
    for (place, poor) in [(l[0], false), (l[0], true), (l[l.len() / 4], false), (l[l.len() / 4], true), (l[l.len() - 1], false)] {
        let Some(p) = s.living.iter().copied().find(|p| { let q = &s.all[*p as usize]; s.place(*p) as usize == place && q.partner != NONE && q.job != NONE && !q.kids.is_empty() && q.ill < start && (!poor || q.purse < 0.03) && (28.0..50.0).contains(&s.age(*p, start)) }) else { continue };
        let what: [(&str, &dyn Fn(&mut Sim)); 4] = [
            ("nothing", &|_| {}),
            ("somebody has a good day", &|x| { x.mark(p, JOY, thing("family"), 0.5, start, NONE, "had a good day", NONE); }),
            ("somebody finds half a year's pay", &|x| x.all[p as usize].purse += 0.5),
            ("somebody dies", &|x| x.die(p, start, Cause::Accident)),
        ];
        for (name, f) in what {
            let mut x = s.clone();
            f(&mut x);
            let then = on(x);
            let row = (0..2).map(|y| {
                let ((a, b), (c, d)) = (&usual[y], &then[y]);
                let other: Vec<u32> = a.iter().filter(|(k, v)| c.get(*k) != Some(*v)).map(|(_, v)| v.4).chain(c.iter().filter(|(k, _)| !a.contains_key(*k)).map(|(_, v)| v.4)).collect();
                let near = |p: u32| far(s.places[p as usize % s.places.len()].at, s.places[place].at) < 12_000.0;
                let say: Vec<u32> = b.iter().filter(|(k, _)| !d.contains_key(*k)).chain(d.iter().filter(|(k, _)| !b.contains_key(*k))).map(|(_, p)| *p).collect();
                format!("after {} live {} differently, {} of them nearby, {} there; {} things to tell of {} have gone or come, {} of them nearby", if y == 0 { "a year" } else { "two" }, other.len(), other.iter().filter(|p| near(**p)).count(), other.iter().filter(|p| **p as usize == place).count(), say.len(), b.len(), say.iter().filter(|p| near(**p)).count())
            }).collect::<Vec<_>>();
            println!("WHATIF {} ({}{}): {name}: {}", s.places[place].name, s.places[place].pop, if poor { ", poor" } else { "" }, row.join("; "));
        }
    }
}
