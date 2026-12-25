// How the days of many households come out, in numbers: how the hours are spent, what is done how often, and what must never happen.
use super::books::Town;
use super::*;

pub struct Sums {
    pub people: usize,
    pub days: i32,
    pub hours: [f32; 16],   // of everybody, on an average day
    pub works: [f32; 16],   // of those who have work, on a day on which they work
    pub free: [f32; 16],    // and on one on which they do not
    pub slept: Vec<f32>,    // hours a day, of everybody
    pub times: Vec<f32>,    // how often a person does each offer in a day
    pub mins: Vec<f32>,     // and for how long
    pub hungry: f32,        // the share of all hours in which somebody starves
    pub hunger: Vec<f32>,   // and what they were at
    pub worst: Vec<(f32, u32)>, // who starves most
    pub silly: f32,         // of those, with something to eat in the house
    pub sillies: Vec<f32>,
    pub dirty: f32,
    pub tired: f32,
    pub stuck: Vec<String>, // who was at something for longer than there is
    pub late: f32,          // of all shifts
    pub shifts: usize,
    pub missed: usize,
    pub idle: f32,          // hours a day with nothing to do
    pub neglected: f32,     // the share of hours in which a small child has had nothing for a long time
    pub mood: f32,
    pub ways: Vec<f32>,     // minutes to work, the shortest first
    pub far: f32,           // the share of those for whom it is farther than anybody goes
    pub ms: f32,            // for a day of 1,000 people
}
// Seconds this thread has worked so far. Where the system says so without the time it had to wait for others
pub fn busy() -> f64 {
    let said = std::fs::read_to_string("/proc/thread-self/schedstat").ok().and_then(|s| s.split(' ').next()?.parse::<f64>().ok());
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    said.map_or_else(|| START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64(), |n| n / 1e9)
}
pub fn count(l: &mut Life, days: i32) -> Sums {
    let n = l.souls.len();
    let mut s = Sums { ways: vec![], far: 0.0, people: n, days, hours: [0.0; 16], works: [0.0; 16], free: [0.0; 16], slept: vec![], times: vec![0.0; cards().offers.len()], mins: vec![0.0; cards().offers.len()], hungry: 0.0, hunger: vec![0.0; cards().offers.len()], sillies: vec![0.0; cards().offers.len()], worst: l.souls.iter().map(|q| (0.0, q.who)).collect(), silly: 0.0, dirty: 0.0, tired: 0.0, stuck: vec![], late: 0.0, shifts: 0, missed: 0, idle: 0.0, neglected: 0.0, mood: 0.0, ms: 0.0 };
    let (start, mut took) = (l.now, 0.0f64);
    let (mut worked, mut off, mut looks, mut kids) = (0usize, 0usize, 0.0f32, 0.0f32);
    let idle = cards().idle;
    for d in 0..days {
        let was: Vec<[f32; 16]> = l.souls.iter().map(|s| s.spent).collect();
        for h in 0..24 {
            let t0 = busy();
            l.run(start + d * DAY + (h + 1) * 60);
            took += busy() - t0;
            for i in 0..n {
                let q = &l.souls[i];
                let (o, by) = (q.doing.step.offer as usize, (l.now - q.at) as f32);
                let need: [f32; N] = std::array::from_fn(|k| (q.need[k] + q.rate[k] * by).clamp(0.0, 1.0));
                s.mins[o] += 60.0;
                looks += 1.0;
                s.idle += (o == idle) as u32 as f32;
                s.mood += q.mood(l.now);
                if need[FOOD] < 0.04 && !l.asleep(i) {
                    s.hungry += 1.0;
                    s.hunger[o] += 1.0;
                    s.worst[i].0 += 1.0;
                    if l.at_home(i) && (l.home(i).stock[GROCERIES] > 1.0 || l.home(i).meal(l.now).is_some()) {
                        (s.silly, s.sillies[o]) = (s.silly + 1.0, s.sillies[o] + 1.0);
                    }
                }
                s.dirty += (need[WASH] < 0.1) as u32 as f32;
                s.tired += (need[SLEEP] < 0.04) as u32 as f32;
                if (q.doing.till - q.doing.from > 14 * 60 || q.next < l.now) && s.stuck.len() < 20 {
                    s.stuck.push(format!("{} at {}: {} from {} to {}", q.who, tell::clock(l.now), cards().offers[o].id, tell::clock(q.doing.from), tell::clock(q.doing.till)));
                }
            }
            for c in l.homes.iter().flat_map(|h| &h.children) {
                let mut c = c.clone();
                c.settle(l.now);
                kids += 1.0;
                s.neglected += (c.need[0] < 0.05) as u32 as f32;
            }
        }
        for (i, was) in was.iter().enumerate() {
            let q = &l.souls[i];
            let by: [f32; 16] = std::array::from_fn(|k| (q.spent[k] - was[k]) / 60.0);
            (0..16).for_each(|k| s.hours[k] += by[k]);
            s.slept.push(by[0]);
            if let Some((w, _)) = q.job.as_ref().filter(|_| q.skip < l.now - DAY) {
                let into = if w.shift.on(l.now.div_euclid(DAY) - 1).is_some() { worked += 1; s.missed += (by[1] < 1.0) as usize; &mut s.works } else { off += 1; &mut s.free };
                (0..16).for_each(|k| into[k] += by[k]);
            }
        }
    }
    let all = (n * days as usize).max(1) as f32;
    s.hours.iter_mut().for_each(|h| *h /= all);
    s.works.iter_mut().for_each(|h| *h /= worked.max(1) as f32);
    s.free.iter_mut().for_each(|h| *h /= off.max(1) as f32);
    s.times = l.did.iter().map(|d| *d as f32 / all).collect();
    s.mins.iter_mut().for_each(|m| *m /= all);
    (s.hungry, s.silly, s.dirty, s.tired, s.idle, s.mood, s.neglected) = (s.hungry / looks, s.silly / looks, s.dirty / looks, s.tired / looks, s.idle / looks * 24.0, s.mood / looks, s.neglected / kids.max(1.0));
    (s.shifts, s.late) = (worked, l.souls.iter().map(|q| q.late).sum::<f32>() / worked.max(1) as f32);
    s.ms = (took * 1000.0 / days as f64 / n as f64 * 1000.0) as f32;
    let ways: Vec<f32> = (0..n).filter_map(|i| l.souls[i].job.as_ref().map(|j| { let w = l.goes_by(i, l.home(i).spot, j.1); w.0.min(w.1) })).collect();
    s.far = ways.iter().filter(|w| **w > super::FAR).count() as f32 / ways.len().max(1) as f32;
    s.ways = ways.iter().map(|w| w.min(super::FAR)).collect();
    s.ways.sort_by(f32::total_cmp);
    s.slept.sort_by(f32::total_cmp);
    s.worst.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    s
}
impl Sums {
    pub fn text(&self) -> String {
        let c = cards();
        let mut o = format!("{} grown-ups, {} days. A day of 1,000 people takes {:.1} ms on one thread.\n\nHours a day      everybody  on a working day  on a day off\n", self.people, self.days, self.ms);
        for (k, u) in USES.iter().enumerate() {
            o += &format!("{u:16} {:9.2} {:17.2} {:13.2}\n", self.hours[k], self.works[k], self.free[k]);
        }
        let at = |p: f32| self.slept[((self.slept.len() - 1) as f32 * p) as usize];
        o += &format!("\nSleep: {:.1} h in the middle, one in ten less than {:.1} and one in ten more than {:.1}\n", at(0.5), at(0.1), at(0.9));
        let w = |p: f32| self.ways.get((self.ways.len() as f32 * p) as usize).copied().unwrap_or(0.0);
        o += &format!("Way to work: {:.0} min in the middle, one in ten more than {:.0}. Too far to be seen on it: {:.1} %\n", w(0.5), w(0.9), self.far * 100.0);
        o += &format!("Starving: {:.3} % of all waking looks, {:.4} % with food in the house. Dirty: {:.2} %. Dead tired: {:.2} %. Small children hungry: {:.2} %\n", self.hungry * 100.0, self.silly * 100.0, self.dirty * 100.0, self.tired * 100.0, self.neglected * 100.0);
        o += &format!("Shifts: {}, late for {:.1} %, missed {:.1} %. Idle: {:.2} h a day. Mood: {:.2}\n", self.shifts, self.late * 100.0, self.missed as f32 / self.shifts.max(1) as f32 * 100.0, self.idle, self.mood);
        let most = |by: &[f32]| {
            let mut l: Vec<usize> = (0..c.offers.len()).filter(|k| by[*k] > 0.0).collect();
            l.sort_by(|a, b| by[*b].total_cmp(&by[*a]));
            l.iter().take(6).map(|k| format!("{} {:.0} %", c.offers[*k].id, by[*k] / by.iter().sum::<f32>() * 100.0)).collect::<Vec<_>>().join(", ")
        };
        o += &format!("Starving while: {}\nWith food in the house: {}\n", most(&self.hunger), most(&self.sillies));
        o += &format!("Who starves most, hours: {}\n", self.worst.iter().take(6).map(|w| format!("{} {:.0}", w.1, w.0)).collect::<Vec<_>>().join(", "));
        self.stuck.iter().for_each(|w| o += &format!("STUCK {w}\n"));
        o += "\nHow often a person does it in a day, and minutes a day:\n";
        let mut l: Vec<usize> = (0..c.offers.len()).collect();
        l.sort_by(|a, b| self.times[*b].total_cmp(&self.times[*a]));
        l.iter().for_each(|k| o += &format!("{:24} {:6.3} {:6.1}\n", c.offers[*k].id, self.times[*k], self.mins[*k]));
        o
    }
}
// `homes` of the households of a world, from its largest place on
pub fn many(b: &crate::people::book::Book, homes: usize) -> Town {
    let mut l: Vec<u32> = (0..b.places.len() as u32).collect();
    l.sort_by_key(|p| std::cmp::Reverse(b.places[*p as usize].pop));
    let mut all: Vec<u32> = vec![];
    for p in l {
        all.extend(Town::place(b, p));
        if all.len() >= homes {
            break;
        }
    }
    all.truncate(homes);
    Town::of(b, &all)
}
