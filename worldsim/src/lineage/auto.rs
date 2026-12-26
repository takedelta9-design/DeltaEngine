// Somebody who plays by simple rules, to see whether it all holds: `worldsim line`. On every New Year's Day they look at the books and decide what to do
// that year; when a warning comes, the careful do something about it.
use super::line::{a_year, Line, Now};
use super::tales::kinds;
use super::*;
use crate::people::trades::TRADES;

#[derive(Clone, Copy, Debug)]
pub(super) struct Ways { family: bool, careful: bool, business: bool, houses: bool, steals: bool, side: u32 }
impl Ways {
    // one of all there are
    pub(super) fn of(k: u32) -> Ways {
        let b = |i: u32| hash(k.wrapping_mul(0x9E37_79B9) ^ i.wrapping_mul(7919)) % 100;
        Ways { family: b(1) < 72, careful: b(2) < 60, business: b(3) < 55, houses: b(4) < 60, steals: b(5) < 30, side: crate::people::doings::cards::key(["burglary", "robbery", "trade with a cart", "untaxed spirits"][b(6) as usize % 4]) }
    }
}
impl Sim<'_> {
    // what somebody means to do in the year that begins tomorrow
    pub(super) fn means_to(&self, p: u32, w: Ways) -> Vec<Act> {
        use What::*;
        let start = self.now() + YEAR;
        let q = &self.all[p as usize];
        let mut d = self.dice(0xa070, self.key(p), start);
        let mut o = vec![];
        let mut on = |day: i32, what: What| o.push(Act::new(start + day, p, what));
        let place = self.place(p);
        let near: Vec<u32> = self.living.iter().copied().filter(|x| *x != p && self.place(*x) == place).collect();
        let tie = |a: u32| self.lives.minds.get(a as usize).map_or(0.0, |m| m.tie(p));
        if self.line.omens.iter().any(|x| x.who == p && !x.tried) && w.careful { on(1, Heeds) }
        // ---- a family
        let a = self.age(p, start);
        if w.family && q.partner == NONE && a < 60.0 {
            let fits = |x: u32| { let y = &self.all[x as usize]; y.partner == NONE && y.same == q.same && (y.woman != q.woman) != q.same && self.age(x, start) >= 18.5 && (self.age(x, start) - a).abs() < 4.0 + a * 0.15 && !self.holds(x) && !self.kin(p, x) };
            let like = |x: u32| tie(x) * 3.0 - q.traits.iter().zip(self.all[x as usize].traits).map(|(a, b)| (*a as f32 - b as f32).abs()).sum::<f32>() / 80.0;
            if let Some(x) = near.iter().copied().filter(|x| fits(*x)).max_by(|a, b| like(*a).total_cmp(&like(*b)).then(b.cmp(a))) {
                (0..4).for_each(|k| on(20 + k * 30, Meets(x)));
                on(150 + d.below(60) as i32, Weds(x));
            }
        } else if w.family && q.partner != NONE && q.kids.iter().filter(|k| self.all[**k as usize].died == ALIVE).count() < 4 {
            on(10, Child);
        }
        // ---- a will: the children first, then whoever they are married to
        let mut l = self.heirs_of_body(p, start);
        l.sort_by_key(|k| (self.age(*k, start) < AGE as f32) as u32);
        l.truncate(2);
        l.push(q.partner);
        l.resize(3, NONE);
        let l = [l[0], l[1], l[2]];
        if l != self.line.wills.iter().find(|w| w.0 == p).map_or([NONE; 3], |w| w.1) && w.careful { on(3, Names(l)) }
        // ---- work
        let leads = q.job != NONE && self.firms[q.job as usize].owner == p;
        if let Some(t) = self.line.trust.iter().find(|t| t.1 == p).filter(|_| !leads) { on(2, Leads(t.0)) }
        if w.business && !leads && q.purse > 0.62 && a < 60.0 {
            // what is short here, and can be made from this land
            let m = &self.places[place as usize].market;
            if let Some(k) = kinds(self.year + 1).filter(|k| self.places[place as usize].suits[*k] > 0.5).max_by(|a, b| { let v = |k: usize| m.price[TRADES[k].ware] * self.places[place as usize].suits[k]; v(*a).total_cmp(&v(*b)) }) {
                on(60, Opens(k as u8));
            }
        } else if q.job == NONE && a < 68.0 {
            let open: Vec<u32> = (0..self.firms.len() as u32).filter(|f| { let g = &self.firms[*f as usize]; g.to == ALIVE && g.place == place && (g.staff.len() as f32) < g.size.round() + 0.5 }).collect();
            for k in 0..open.len().min(3) { on(5 + k as i32, Works(open[d.below(open.len())])) }
        }
        // ---- a roof of their own, then houses to let
        let mine = self.homes[q.home as usize].owner;
        let cheap = |most: f32, empty: bool| (0..self.homes.len() as u32).filter(|h| { let x = &self.homes[*h as usize]; x.place == place && x.to == ALIVE && x.owner != p && (!empty || x.who.is_empty()) }).filter_map(|h| self.price_asked(h, p, start).ok().filter(|v| *v <= most).map(|v| (v, h))).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
        if mine != p && mine != q.partner || mine == NONE {
            if let Some((_, h)) = cheap(q.purse * 0.9, true) {
                on(90, Buys(h));
                on(100, Moves(h));
            }
        }
        if w.business && !leads && q.purse > 0.2 && self.in_debt(p) == 0.0 && !w.careful {
            if let Some(x) = near.iter().copied().filter(|x| self.all[*x as usize].purse > 1.0).max_by(|a, b| tie(*a).total_cmp(&tie(*b)).then(b.cmp(a))) { on(30, Borrows(Side::Person(x), 0.4)) }
        }
        if !near.is_empty() && !w.steals { on(250, Helps(near[d.below(near.len())])) }
        // ---- and what they do every year, like everybody whose time passes
        let own = mine == p || mine == q.partner && mine != NONE;
        let h = Habits { money: if w.houses && own && a < 75.0 { Money::Houses } else if leads && w.business { Money::Business } else { Money::Purse }, side: if w.steals { w.side } else { 0 }, ..Habits::default() };
        o.extend(self.by_habit(p, h, start, start + YEAR));
        o
    }
}
// What cannot be, after a year in which somebody was played: nothing, if all is well
pub(super) fn wrong(line: &Line, was: &Sim, then: &Sim) -> Vec<String> {
    let (mut o, l, day) = (vec![], &then.line, then.now() + YEAR);
    let mut no = |yes: bool, t: String| if yes { o.push(t) };
    for p in &l.held {
        let q = &then.all[*p as usize];
        no(q.died != ALIVE, format!("{p} is played and dead"));
        no(then.age(*p, day) < AGE as f32, format!("{p} is played, and {} years old", then.age(*p, day)));
        no(line.now.iter().filter(|n| **n == Now::Plays(*p)).count() != 1, format!("{p} is played by nobody, or twice"));
        no(q.job != NONE && then.firms[q.job as usize].owner != *p && then.age(*p, day) > 69.0, format!("{p} is employed at {}", then.age(*p, day)));
        no(!q.purse.is_finite() || q.purse < 0.0, format!("{p} has {} in the purse", q.purse));
    }
    // (whoever comes of age on New Year is played from then on)
    let begun = |p: u32| line.lives.iter().rev().find(|l| l.who == p).is_some_and(|l| l.from < day);
    no(l.held.len() != line.now.iter().filter(|n| matches!(n, Now::Plays(p) if begun(*p))).count(), format!("{} are played, but {:?}", l.held.len(), line.now));
    no(l.odd > then.may_be_odd(), format!("{} came from nowhere or went nowhere", l.odd));
    no(then.ledger.odd > was.ledger.odd, "the money of the year does not add up".into());
    for (what, n) in then.homes_wrong().into_iter().filter(|w| w.1 > 0) {
        no(was.homes_wrong().iter().all(|w| w.0 != what || w.1 < n), format!("{what}: {n}"));
    }
    for e in l.ends.iter().filter(|e| e.day >= then.now()) {
        let q = &then.all[e.who as usize];
        no(q.died != e.day, format!("{} died on another day", e.who));
        no(q.purse != 0.0 || !q.owns.is_empty() || l.debts.iter().any(|d| d.who == e.who) || then.trade.loans.iter().any(|l| l.who == e.who) || then.trade.parts.iter().any(|x| x.who == e.who), format!("{} still has something", e.who));
        no(e.next != NONE && then.all[e.next as usize].died <= e.day, format!("{} comes after them and is dead", e.next));
        no(line.lives.iter().filter(|x| x.who == e.who).count() > 1, format!("{} was played twice", e.who));
    }
    for (k, x) in line.lives.iter().enumerate() {
        no(x.to < x.from, format!("life {k} ended before it began"));
        no(then.age(x.who, x.from) < AGE as f32, format!("life {k} began too early"));
    }
    for t in &l.trust { no(then.all[t.1 as usize].died != ALIVE, format!("business {} is kept for somebody dead", t.0)) }
    for d in &l.debts { no(!d.much.is_finite() || d.much < 0.0, format!("{} owes {}", d.who, d.much)) }
    no(then.living.iter().any(|p| then.homes[then.all[*p as usize].home as usize].to != ALIVE), "somebody lives in a house that is gone".into());
    no(then.living.iter().any(|p| { let q = &then.all[*p as usize]; q.partner != NONE && then.all[q.partner as usize].partner != *p }), "somebody is married to somebody who is not".into());
    no(then.living.iter().any(|p| { let q = &then.all[*p as usize]; q.job != NONE && !then.firms[q.job as usize].staff.contains(p) }), "somebody works where nobody knows them".into());
    no(then.firms.iter().any(|f| f.to == ALIVE && f.owner != NONE && !f.staff.contains(&f.owner)), "a business is led by somebody who is not there".into());
    o
}
// So many years, played by these ways, one player after the other. `s`: the evening before; what is wrong is said at once
pub(super) fn plays(s: Sim, ways: &[Ways], years: i32, say: &mut dyn FnMut(&Sim, &Line)) -> (Line, usize, Vec<u8>) {
    let (mut s, mut line, mut bad) = (s, Line::default(), 0);
    let first = s.now() + YEAR;
    line.first(&s, (&[], &[]), ways.len(), first);
    let mut refused: HashMap<&'static str, usize> = HashMap::new();
    for _ in 0..years {
        let start = s.now() + YEAR;
        for k in 0..line.now.len() {
            if let Now::Plays(p) = line.now[k] {
                s.means_to(p, ways[k]).into_iter().for_each(|a| line.does(a));
            }
        }
        // Whoever is warned does something about it: then the year is another one, and somebody may not have died after all
        let (base, mut heeds) = (line.clone(), Vec::<Act>::new());
        let then = 'year: loop {
            line = base.clone();
            heeds.iter().for_each(|a| line.does(*a));
            loop {
                let then = a_year(&s, (&[], &[]), &line, start + YEAR);
                let again = line.settles(&then, start + YEAR);
                let new: Vec<Act> = then.line.warned.iter().filter(|w| !w.tried && (start..start + YEAR - 1).contains(&w.warns) && line.lives.iter().rev().find(|l| l.who == w.who).is_some_and(|l| ways[l.player].careful)).map(|w| Act::new((w.warns + 1).min(w.day), w.who, What::Heeds)).filter(|a| !heeds.contains(a)).collect();
                if !new.is_empty() {
                    heeds.extend(new);
                    continue 'year;
                }
                if !again {
                    break 'year then;
                }
            }
        };
        for t in wrong(&line, &s, &then) {
            println!("WRONG in {}: {t}", then.year + FIRST - 1);
            bad += 1;
        }
        then.line.said.iter().for_each(|x| *refused.entry(x.1).or_default() += 1);
        s = then;
        line.counts(&s);
        line.new_year(&s);
        say(&s, &line);
    }
    if std::env::var_os("REFUSED").is_some() {
        let mut l: Vec<_> = refused.into_iter().collect();
        l.sort_by_key(|x| (std::cmp::Reverse(x.1), x.0));
        l.iter().for_each(|(w, n)| println!("refused {n} x {w}"));
    }
    println!("{}", s.family_book(&line, s.now() + YEAR));
    let kept = s.keep();
    (line, bad, kept)
}
// worldsim line <folder> [which ways] [years] [players], or worldsim line <folder> play (play.rs)
pub fn command(a: &[String]) -> i32 {
    let n = |i: usize, usual: u32| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(usual);
    let (Some(dir), way, years, many) = (a.first(), n(1, 1), n(2, 60) as i32, n(3, 1).clamp(1, MOST as u32)) else {
        eprintln!("Which world? worldsim line <folder of a world with people> [seed of the player] [years] [players]");
        return 2;
    };
    if a.get(1).is_some_and(|w| w == "play") {
        return play::command(Path::new(dir), &a[2..]);
    }
    let (dir, t) = (Path::new(dir), std::time::Instant::now());
    let library = std::env::var("LIBRARY").unwrap_or("../library".into());
    let (Ok(land), Some(l)) = (Land::read(dir, library.as_ref()), living::Living::read(dir, library.as_ref())) else {
        eprintln!("{}: no world with people there that goes on", dir.display());
        return 1;
    };
    let Some(s) = Sim::again(&land, &l.kept) else { return 1 };
    let ways: Vec<Ways> = (0..many).map(|k| Ways::of(way + k * 1000)).collect();
    println!("{ways:?}\n");
    let (line, bad, kept) = plays(s, &ways, years, &mut |_, _| {});
    println!("{} lives, {} acts, {bad} things wrong, {} bytes, {:.1} s", line.lives.len(), line.acts.len(), kept.len(), t.elapsed().as_secs_f32());
    if let Ok(to) = std::env::var("OUT") {
        let _ = std::fs::create_dir_all(&to);
        let _ = std::fs::write(Path::new(&to).join("line.txt"), line.to_string()).and_then(|_| std::fs::write(Path::new(&to).join("kept.bin"), &kept));
    }
    (bad > 0) as i32
}
