// The people's side of it: where they hunt, and the animals they keep. The settlers bring the first ones by ship; whoever founds a new place takes
// some along from the old one. As many are kept as the people of the place want (`heads` in gen_kinds.py): below that they breed, what is too
// many is slaughtered, the males, the old and those that give least first. Who has too few, or no bull, buys from the nearest place that has some.
use super::*;
use crate::people::trades::over;

const FARM: usize = NB - 7; // the kinds from here on are kept by people: gen_kinds.py puts them last
pub const MONTH: i32 = 28;
struct Head { tile: usize, slot: u32, id: u64, mother: u64, father: u64, male: bool, born: i32, young: i32, bred: i32, gives: u8, his: [u8; 6] }
pub struct Farms {
    places: Vec<io::Place>,
    near: Vec<Vec<u32>>, // the other places, the nearest first
    began: Vec<bool>,
    used: Vec<usize>, // patches with people or farms in them
    seed: u32,
    made: u64,
    ago: i32,
}
impl Farms {
    pub fn new(places: Vec<io::Place>, seed: u32, ago: i32) -> Farms {
        let far = |a: &io::Place, b: &io::Place| away(a.x, b.x as i32).pow(2) + away(a.y, b.y as i32).pow(2);
        let near = places.iter().enumerate().map(|(i, a)| {
            let mut l: Vec<u32> = (0..places.len() as u32).filter(|j| *j as usize != i).collect();
            l.sort_by_key(|j| (far(a, &places[*j as usize]), *j));
            l
        }).collect();
        Farms { near, began: vec![false; places.len()], used: vec![], seed, made: 0, places, ago }
    }
    fn folk(&self, p: usize, year: i32) -> f32 {
        let l = &self.places[p].folk;
        // (the animals live on a little longer than the books of the people go)
        l.get((year as usize).min(l.len()).wrapping_sub(1)).copied().unwrap_or(0) as f32
    }
    // where the people live this year, and how much is hunted around them
    pub fn year(&mut self, year: i32, patches: &mut [Patch], tiles: &[Tile], press: &mut [f32]) {
        for q in self.used.drain(..) {
            (patches[q].folk, patches[q].yards) = (0.0, 0.0);
        }
        let day = (year - 1) * YEAR;
        let mut on = vec![0.0f32; T * T];
        for (i, p) in self.places.iter().enumerate() {
            let n = self.folk(i, year);
            if n <= 0.0 {
                continue;
            }
            let there = |s: &&io::Spot| s.2 < day + YEAR && s.3 > day;
            let homes: Vec<_> = p.homes.iter().filter(there).map(|s| (s.0, s.1)).collect();
            let homes = if homes.is_empty() { vec![(p.x, p.y)] } else { homes };
            for h in &homes {
                let q = at(h.0 as usize, h.1 as usize);
                patches[q].folk += n / homes.len() as f32;
                self.used.push(q);
            }
            for f in p.farms.iter().filter(there) {
                let q = at(f.0 as usize, f.1 as usize);
                patches[q].yards += 1.0;
                self.used.push(q);
            }
            on[tile_of(p.x as usize, p.y as usize)] += n;
        }
        for q in &self.used {
            // chickens, geese and bees come with the people
            let p = &mut patches[*q];
            for (k, c) in SMALL_KINDS.iter().enumerate().filter(|c| c.1.farm) {
                if p.small[k] < 0.5 {
                    p.small[k] = 0.3 * (p.folk * c.person + p.yards * c.yard);
                }
            }
        }
        // bows, then muskets, then rifles
        let arms = over(&[0.8, 1.0, 1.3, 1.3], 1.0, 300.0, year);
        let far = [1.0, 0.35, 0.1, 0.03];
        for (i, v) in press.iter_mut().enumerate() {
            let n: f32 = if tiles[i].land { (0..4).map(|r| Sim::tiles_at(i, r).map(|j| on[j]).sum::<f32>() * far[r as usize]).sum() } else { 0.0 };
            *v = 0.8 * arms * (1.0 - (-n / 250.0).exp());
        }
    }
    // a patch somebody of this place keeps such an animal at
    fn yard(&self, p: usize, kind: usize, day: i32, r: &mut Dice) -> (u16, u16) {
        let p = &self.places[p];
        let house = match KINDS[kind].name { "cat" => 0.7, "dog" => 0.6, "goat" | "pig" => 0.3, "horse" => 0.2, _ => 0.0 };
        let (a, b) = if r.f() < house { (&p.homes, &p.farms) } else { (&p.farms, &p.homes) };
        for l in [a, b] {
            let n = l.iter().filter(|s| s.2 <= day && s.3 > day).count();
            if n > 0 {
                let s = l.iter().filter(|s| s.2 <= day && s.3 > day).nth(r.below(n)).unwrap();
                return (s.0, s.1);
            }
        }
        (p.x, p.y)
    }
    unsafe fn give(&self, sim: &Sim, h: &mut Head, p: usize, kind: usize, r: &mut Dice) {
        let (x, y) = self.yard(p, kind, sim.day, r);
        let b = &mut sim.t.at(h.tile).beasts[h.slot as usize];
        (b.herd, b.hx, b.hy) = (io::herd_of(p as u32), x, y);
        (h.tile, h.slot) = sim.carry(h.tile, h.slot, x, y);
    }
    pub unsafe fn month(&mut self, sim: &Sim) {
        let (day, year) = (sim.day, sim.day / YEAR + 1);
        // everybody's animals
        let mut have: Vec<[Vec<Head>; NB - FARM]> = self.places.iter().map(|_| Default::default()).collect();
        for i in 0..T * T {
            let t = sim.t.at(i);
            for (s, b) in t.beasts.iter().enumerate().filter(|(_, b)| b.alive && b.kind as usize >= FARM) {
                have[b.herd as u32 as usize][b.kind as usize - FARM].push(Head { tile: i, slot: s as u32, id: b.id, mother: b.mother, father: b.father, male: b.male, born: b.born, young: b.young, bred: b.bred, gives: b.traits[YIELD], his: b.traits });
            }
        }
        // after a hard winter without enough hay fewer are kept
        let thin = 1.0 - 0.25 * ((severity(self.seed, 0x5e0e, (day + YEAR / 2) / YEAR, 0) - 0.6) * 2.5).clamp(0.0, 1.0);
        let want = |s: &Farms, p: usize, j: usize| s.folk(p, year) * over(&KINDS[FARM + j].heads, 1.0, 300.0, (year - s.ago).max(1)) * thin;
        for p in 0..self.places.len() {
            let mut r = Dice::new(self.seed as u64 ^ 0xfa53 ^ (p as u64) << 32, day as u64);
            let lived = self.folk(p, year) > 0.0;
            if !lived {
                // nobody is left: the neighbours take the animals
                let Some(to) = self.near[p].iter().map(|q| *q as usize).find(|q| self.folk(*q, year) > 0.0) else { continue };
                for j in 0..NB - FARM {
                    for mut h in std::mem::take(&mut have[p][j]) {
                        self.give(sim, &mut h, to, FARM + j, &mut r);
                    }
                }
                continue;
            }
            if self.places[p].from > day {
                continue;
            }
            if !self.began[p] {
                self.began[p] = true;
                for j in 0..NB - FARM {
                    let n = (want(self, p, j) * 0.6).ceil().max(3.0) as usize;
                    match self.places[p].mother {
                        None => for i in 0..n {
                            let (x, y) = self.yard(p, FARM + j, day, &mut r);
                            self.made += 1;
                            let id = mix((self.seed as u64) << 32 ^ self.made ^ 0x5419 << 48);
                            let traits = std::array::from_fn(|_| (128 + r.about(30) + r.about(30)) as u8);
                            let k = &KINDS[FARM + j];
                            let t = sim.t.at(tile_of(x as usize, y as usize));
                            t.counts[FARM + j][CAME] += 1;
                            let age = k.first + r.below((k.life - k.first) as usize / 2) as i32;
                            sim.put(t, Beast { id, mother: 0, father: 0, herd: io::herd_of(p as u32), mate: 0, due: day * STEPS + r.below(STEPS as usize) as i32, last: day * STEPS, born: day - age, young: 0, bred: 0, prev: NONE, next: NONE, x, y, hx: x, hy: y, food: 0.9, health: 100.0, kind: (FARM + j) as u8, male: i % 5 == 1, alive: true, orphan: false, kin: false, traits, his: [0; 6], seeds: [0; 6] });
                        },
                        Some(m) => {
                            let l = &mut have[m][j];
                            let n = n.min(l.len() / 3);
                            let mut took: Vec<Head> = vec![];
                            for i in 0..n {
                                // every fifth a male, if there are enough
                                let q = l.iter().position(|h| h.male == (i % 5 == 1)).unwrap_or(0);
                                took.push(l.swap_remove(q));
                            }
                            took.iter_mut().for_each(|h| self.give(sim, h, p, FARM + j, &mut r));
                        }
                    }
                }
                continue; // what they have is counted next month
            }
            for j in 0..NB - FARM {
                let k = &KINDS[FARM + j];
                let full = want(self, p, j);
                let grown = |h: &Head| day - h.born >= k.first;
                // buys what it lacks
                let lacks_male = !have[p][j].iter().any(|h| h.male && grown(h));
                let lacks_female = !have[p][j].iter().any(|h| !h.male && grown(h));
                if full >= 1.5 && ((have[p][j].len() as f32) < full * 0.4 || lacks_male || lacks_female) {
                    let from = self.near[p].iter().take(60).map(|q| *q as usize).find(|q| {
                        let l = &have[*q][j];
                        l.len() >= 5 && l.len() as f32 > want(self, *q, j) * 0.6 && (!lacks_male || l.iter().filter(|h| h.male && grown(h)).count() > 1)
                    });
                    if let Some(q) = from {
                        for i in 0..3 {
                            let male = lacks_male && i == 0;
                            if let Some(i) = have[q][j].iter().position(|h| h.male == male && grown(h)) {
                                let mut h = have[q][j].swap_remove(i);
                                self.give(sim, &mut h, p, FARM + j, &mut r);
                            }
                        }
                    }
                }
                let l = &mut have[p][j];
                let pets = matches!(k.name, "dog" | "cat" | "horse");
                // slaughters what is too much
                let most = ((full * if pets { 1.2 } else { 1.08 }).ceil() as usize).max(3);
                if l.len() > most {
                    // the best stay for breeding: as many mothers as it takes to have so many young again, and a male for every dozen
                    let mothers = (full * (0.9 / (k.litter * k.per_year)).clamp(0.12, 0.5)).ceil().max(2.0) as usize;
                    let males = 1 + mothers / if pets { 3 } else { 12 };
                    let mut stay = vec![false; l.len()];
                    for (male, n) in [(false, mothers), (true, males)] {
                        let mut best: Vec<(i32, usize)> = l.iter().enumerate().filter(|(_, h)| h.male == male).map(|(i, h)| {
                            let age = day - h.born;
                            let v = if age * 4 > k.life * 3 { 0 } else if age >= k.first { 2000 } else { 1000 + 500 * age / k.first };
                            (-v - h.gives as i32 * 2 - (h.young > 0) as i32 * 100, i)
                        }).collect();
                        best.sort();
                        best.iter().take(n).for_each(|b| stay[b.1] = true);
                    }
                    let mut order: Vec<(i32, usize)> = l.iter().enumerate().map(|(i, h)| {
                        let age = day - h.born;
                        let v = 128 - h.gives as i32 + 60 * age / k.life + h.male as i32 * 100 - (age < 120) as i32 * 150 - stay[i] as i32 * 1000;
                        (-v, i)
                    }).collect();
                    order.sort();
                    let mut gone: Vec<usize> = order.iter().take(l.len() - most).map(|o| o.1).collect();
                    gone.sort();
                    for i in gone.into_iter().rev() {
                        let h = l.swap_remove(i);
                        sim.dies(sim.t.at(h.tile), h.slot, Why::People, 0.0);
                    }
                }
                // breeds
                if (l.len() as f32) < full * 1.05 {
                    let bulls: Vec<usize> = (0..l.len()).filter(|i| l[*i].male && grown(&l[*i])).collect();
                    if !bulls.is_empty() {
                        let tries = k.per_year.ceil() as i32;
                        let turn = YEAR / tries;
                        for h in l.iter().filter(|h| !h.male && h.young == 0 && grown(h) && day - h.bred > 40) {
                            let date = if k.birth >= 0 { k.birth - k.carry + (h.id % 60) as i32 } else { (h.id % YEAR as u64) as i32 };
                            if (day - date).rem_euclid(turn) >= MONTH || r.f() > k.per_year / tries as f32 {
                                continue;
                            }
                            let kin = |f: &Head| f.id == h.father || f.mother != 0 && (f.mother == h.mother || f.mother == h.id) || f.father != 0 && f.father == h.father;
                            let from = r.below(bulls.len());
                            let pick = (0..bulls.len()).map(|i| &l[bulls[(from + i) % bulls.len()]]).find(|f| !kin(f)).unwrap_or(&l[bulls[from]]);
                            let b = &mut sim.t.at(h.tile).beasts[h.slot as usize];
                            (b.young, b.mate, b.his, b.kin) = (day + k.carry, pick.id, pick.his, kin(pick));
                        }
                    }
                }
                // farms come and go, and the animals with them
                for h in l.iter_mut() {
                    if r.next() % 40 == 0 {
                        self.give(sim, h, p, FARM + j, &mut r);
                    }
                }
            }
        }
    }
    pub fn strays(&self, all: &[&Beast]) -> usize {
        let last = self.places.first().map_or(0, |p| p.folk.len() as i32);
        all.iter().filter(|b| b.kind as usize >= FARM && (last == 0 || b.herd >> 32 != io::herd_of(0) >> 32 || self.places.get(b.herd as u32 as usize).is_none())).count()
    }
}
