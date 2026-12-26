// The whole of it in words: `worldsim line <folder> play`. One line in, at most eight lines out. It calls what the game calls (line.rs) and knows
// nothing that somebody there could not know. Whatever is done is an act as it stands in a saved game: "works 312", "weds 99", "pays p99 0.5".
use super::line::{a_year, found, keeps, the_year, until, Heir, Line, Now, Stop};
use super::*;
use crate::people::book::{ad, crowns, date, CROWNS};
use crate::people::doings::cards;
use crate::people::living::Living;
use crate::people::trades::TRADES;
use std::path::PathBuf;

const HELP: &str = "day | week | month | year | years <how many> | wait (until something happens) | me | book | family | after me | who is near | who <name> | look for work | for sale | trades
works <nr> | quits | opens <trade> | buys <house> | moves <house> | sells <house> | buys-firm <nr> | sells-firm <nr> | puts/draws <nr> <crowns>
meets/helps/wrongs/weds/kills <nr> | child | takes-in <nr> | names <nr> [nr] [nr] | pays/borrows/repays p<nr> <crowns> | ways (to money, on both sides of the law)
takes <way> p<nr>|f<nr> <crowns> | does <way> [crowns you put into it] | leads <nr> (a business somebody has led for you)
how I live (what goes on while time passes) | evenings [nr] [nr] | money purse|houses|business | side <way>|nothing | often yes|no
heeds (do something about what threatens you) | go on as <nr> (the day after a death) | quit";
const MOST_LINES: usize = 8;
// for what time stops: everything, what nobody would let pass, or of that only what is about them and theirs
#[derive(Clone, Copy)]
pub(super) enum Tell { All, Loud, Own }

// how somebody stands to whoever is played
fn knows(tie: f32) -> &'static str {
    match tie { t if t > 0.6 => "loves you", t if t >= 0.3 => "likes you", t if t > 0.1 => "knows you", t if t < -0.4 => "hates you", t if t < -0.1 => "does not like you", 0.0 => "does not know you", _ => "hardly knows you" }
}
pub(super) struct Game<'a> {
    was: Sim<'a>,  // on the last New Year
    then: Sim<'a>, // the year that has begun, with everything done so far
    pub(super) line: Line,
    pub(super) today: i32,
    after: Vec<u32>, // who came after them yesterday
    pub(super) disk: Option<Disk>,
}
// where it is kept: the folder of the family, and which year of the world is in it (line.rs)
pub(super) struct Disk { pub living: Living, pub dir: PathBuf, pub year: i32 }
const TEXT: &str = "line.txt"; // the day, and the text of the line
impl<'a> Game<'a> {
    pub(super) fn begins(was: Sim<'a>, day: i32) -> Option<Game<'a>> {
        let mut line = Line::default();
        line.first(&was, (&[], &[]), 1, day);
        (!line.now.is_empty()).then(|| Game::on(was, line, day))
    }
    pub(super) fn on(was: Sim<'a>, mut line: Line, today: i32) -> Game<'a> {
        let then = until(&was, (&[], &[]), &mut line, today);
        let mut g = Game { was, then, line, today, after: vec![], disk: None };
        g.today_too();
        g.after = g.heirs().iter().map(|h| h.who).collect();
        g
    }
    // `then` is as of this morning: what has been done today has been done as well, and whoever is played since this morning is
    fn today_too(&mut self) {
        if self.line.acts.iter().any(|a| a.day == self.today) {
            self.then = a_year(&self.was, (&[], &[]), &self.line, self.today + 1);
        }
    }
    pub(super) fn me(&self) -> Option<u32> {
        match self.line.now[0] { Now::Plays(p) => Some(p), _ => None }
    }
    // everything as it is this morning
    fn now(&self) -> Sim<'a> {
        // (and what one has done oneself today)
        let day = self.today + self.line.acts.iter().any(|a| a.day == self.today) as i32;
        if day > self.then.now() { self.then.clone().morning(&self.was, day) } else { self.was.clone() }
    }
    fn heirs(&self) -> Vec<Heir> {
        self.me().map_or(vec![], |p| self.now().after(p, self.today))
    }
    // a year is over
    fn new_year(&mut self) {
        self.was = the_year(&self.was, (&[], &[]), &mut self.line);
        if let Some(d) = &mut self.disk {
            d.living.passed(&self.was, &mut |_| true);
        }
    }
    // so that it can go on from here
    pub(super) fn is_kept(&mut self) -> Result<(), End> {
        let Some(d) = &mut self.disk else { return Ok(()) };
        if d.living.year != self.was.year {
            (d.living.kept, d.living.year) = (self.was.keep(), self.was.year);
        }
        keeps(&d.living, &d.dir, &mut d.year)?;
        std::fs::write(d.dir.join("line.new"), format!("day {}\n{}", self.today, self.line))?;
        Ok(std::fs::rename(d.dir.join("line.new"), d.dir.join(TEXT))?)
    }
    // the family in that folder, if there is one
    pub(super) fn again(land: &'a Land, world: &Path, library: &Path, dir: &Path) -> Option<Game<'a>> {
        let t = std::fs::read_to_string(dir.join(TEXT)).ok()?;
        let (day, line) = t.split_once('\n')?;
        let (today, line): (i32, Line) = (day.strip_prefix("day ")?.trim().parse().ok()?, line.parse().map_err(|e| eprintln!("{}: {e}", dir.display())).ok()?);
        let (mut living, year) = found(dir, world, library, today)?;
        let (mut was, mut line) = (Sim::again(land, &living.kept)?, line);
        while was.year + 1 < book::year(today) {
            was = the_year(&was, (&[], &[]), &mut line);
            living.passed(&was, &mut |_| true);
        }
        (living.kept, living.year) = (was.keep(), was.year);
        let mut g = Game::on(was, line, today);
        g.disk = Some(Disk { living, dir: dir.into(), year });
        Some(g)
    }
    fn who(&self, p: u32) -> String {
        format!("{} ({p})", self.then.called(p))
    }

    // ---- One line
    pub(super) fn says(&mut self, said: &str) -> Vec<String> {
        let said = said.trim().to_lowercase();
        let w: Vec<&str> = said.split_whitespace().collect();
        let mut o = match w.as_slice() {
            [] => vec![],
            ["help" | "?"] => HELP.lines().map(|l| l.into()).collect(),
            ["day"] => self.passes(self.today + 1, Tell::All),
            ["week"] => self.passes(self.today + 7, Tell::Loud),
            ["month"] => self.passes(self.today + 30, Tell::Loud),
            ["year"] => self.passes(self.today + YEAR, Tell::Loud),
            ["years", n] | [n, "years"] => self.years(n.parse().unwrap_or(1)),
            // (nobody waits longer than two years: then it is a birthday)
            ["wait"] | ["until", "something"] => self.passes(self.today + 2 * YEAR, Tell::All),
            ["me"] => self.stands(),
            ["book"] => {
                let life = self.line.lives.len() - 1;
                let now = self.now();
                let mut o = wrap(now.tells_life(&self.line, life, self.today).trim_end());
                o.truncate(MOST_LINES);
                o
            }
            ["family"] => return self.now().family_book(&self.line, self.today).lines().map(|l| l.into()).collect(),
            ["after", "me"] | ["after"] => self.after_me(),
            ["who", "is", "near"] | ["near"] => self.near(None),
            ["who", rest @ ..] => self.near(Some(&rest.join(" "))),
            ["look", "for", "work"] | ["work"] => self.work(),
            ["for", "sale"] => self.for_sale(),
            ["trades"] => self.trades(),
            ["ways"] => self.ways(),
            ["how", "i", "live"] => self.habits(),
            ["evenings" | "money" | "side" | "often", ..] => self.lives_so(&w),
            ["go", "on", "as", n] => self.goes_on_as(n),
            _ => self.does(&said),
        };
        // (whoever needs more lines says it in more questions)
        o.truncate(MOST_LINES);
        o
    }
    // What there is no telling in words: how well it went, and what stayed behind. In the game that is what happened there
    fn done_by_chance(&self, p: u32, said: &str) -> String {
        let w: Vec<&str> = said.split_whitespace().collect();
        let left = |way: &str| self.then.stays_behind(p, cards::key(&way.replace('-', " ")), self.today);
        let mut d = self.then.dice(0x90e5, self.then.key(p), self.today);
        match w[..] {
            ["takes", way, _, _] => format!("{said} {}", left(way)),
            ["does", way, stake] => format!("does {way} {stake} {} {}", (d.f() * 255.0) as u8, left(way)),
            ["kills", q] => format!("kills {q} {} {}", How::Killed as u8, d.luck(0.4) as u16 | left("burglary")),
            _ => said.into(),
        }
    }
    fn ways(&self) -> Vec<String> {
        let l: Vec<String> = cards::ways().all.iter().filter(|w| w.there_in(self.then.year)).map(|w| format!("{}{}", w.way.replace(' ', "-"), if w.law > 0 { format!(" ({})", cards::LAWS[w.law]) } else { String::new() })).collect();
        wrap(&l.join(", "))
    }
    fn habits(&self) -> Vec<String> {
        let Some(p) = self.me() else { return vec![] };
        let h = self.line.habits(p, self.today);
        let with: Vec<String> = h.evenings.iter().filter(|q| **q != NONE).map(|q| self.who(*q)).collect();
        vec![
            format!("evenings: {}", if with.is_empty() { "at home".into() } else { with.join(", ") }),
            format!("money: {}", match h.money { Money::Purse => "purse (it is kept)", Money::Houses => "houses (one whenever there is enough)", Money::Business => "business (half of what is over goes into it)" }),
            format!("side: {}", cards::ways().by(h.side).map_or("nothing".into(), |w| format!("{}, {}", w.way, if h.often { "often" } else { "now and then" }))),
        ]
    }
    // "evenings 12 99", "money houses", "side burglary", "often yes"
    fn lives_so(&mut self, w: &[&str]) -> Vec<String> {
        let Some(p) = self.me() else { return vec![] };
        let mut h = self.line.habits(p, self.today);
        match w {
            ["evenings", l @ ..] => h.evenings = [0, 1].map(|k| l.get(k).and_then(|n| n.parse().ok()).filter(|q| (*q as usize) < self.then.all.len() && *q != p).unwrap_or(NONE)),
            ["money", m] => h.money = match *m { "houses" => Money::Houses, "business" => Money::Business, _ => Money::Purse },
            ["side", s] => h.side = Some(cards::key(&s.replace('-', " "))).filter(|k| cards::ways().by(*k).is_some()).unwrap_or(0),
            ["often", y] => h.often = *y == "yes",
            _ => return vec![format!("\"{}\"? (help)", w.join(" "))],
        }
        self.line.lives_so(p, h);
        self.habits()
    }
    // ---- What can be done
    fn does(&mut self, said: &str) -> Vec<String> {
        let Some(p) = self.me() else { return vec!["You are nobody. (wait)".into()] };
        // (a will has up to three names)
        // (people count in crowns, the books in years' pay)
        let mut w: Vec<String> = said.split_whitespace().map(|w| w.into()).collect();
        if let [verb, rest @ ..] = &mut w[..] {
            let at = match verb.as_str() { "puts" | "draws" | "pays" | "borrows" | "repays" | "does" => 1, "takes" => 2, _ => 9 };
            if let Some((t, v)) = rest.get_mut(at).and_then(|t| { let v = t.replace(',', "").parse::<f32>().ok()?; Some((t, v)) }) { *t = (v / CROWNS).to_string() }
            if verb == "does" && w.len() == 2 { w.push("0".into()) }
        }
        let said = &w.join(" ")[..];
        let said = if said.starts_with("names") { let mut w: Vec<String> = said.split_whitespace().map(|w| w.into()).collect(); w.resize(4, NONE.to_string()); w.join(" ") } else { self.done_by_chance(p, said) };
        let Ok(a) = format!("{} {p} {said}", self.today).parse::<Act>() else { return vec![format!("\"{said}\"? (help)")] };
        if matches!(a.what, What::Plays | What::Leaves) {
            return vec!["That is not for you to say.".into()];
        }
        // (what goes from hand to hand for it, not what the rest of the year will cost more or less now)
        let hand = |s: &Sim, day: i32| s.paid(p, day + 1).1 - s.paid(p, day).1;
        let before = hand(&self.then, self.today);
        let mut line = self.line.clone();
        line.does(a);
        let then = a_year(&self.was, (&[], &[]), &line, self.today + 1);
        if let Some((_, why)) = then.line.said.iter().find(|s| s.0 == a) {
            return vec![format!("No. {}.", why_not(a.what, why))];
        }
        (self.line, self.then) = (line, then);
        let paid = hand(&self.then, self.today) - before;
        let mut o = vec!["Done.".to_string()];
        if paid.abs() * CROWNS >= 0.5 && !matches!(a.what, What::Dies(_)) {
            o[0] = format!("Done. {} {}; you have {}.", if paid > 0.0 { "You got" } else { "It cost" }, crowns(paid.abs() * CROWNS), crowns(self.then.purse_on(p, self.today) * CROWNS));
        }
        if matches!(a.what, What::Works(_)) {
            o[0] = "Done. Food, rent and bills come off your pay; what is left over gathers in the purse, little by little.".into();
        }
        if let What::Meets(q) = a.what {
            o[0] = format!("An evening with {}, who {}.", self.who(q), knows(self.now().lives.minds.get(q as usize).map_or(0.0, |m| m.tie(p))));
        }
        if a.what == What::Heeds {
            o[0] = if self.then.signs(self.today).any(|x| x.who == p) { "You do what you can. It does not get better.".into() } else { "You see to it, and it passes.".into() };
        }
        let heirs: Vec<u32> = self.heirs().iter().map(|h| h.who).collect();
        if !matches!(a.what, What::Dies(_)) && (heirs.first() != self.after.first() || matches!(a.what, What::Names(_))) {
            o.push(self.after_line());
        }
        self.after = heirs;
        o
    }
    // ---- Time: some years, until something needs them: a threat, an empty purse, a child of age, a death
    fn years(&mut self, n: i32) -> Vec<String> {
        let (to, life) = (self.today + n.clamp(1, 50) * YEAR, self.line.lives.len());
        let mut o: Vec<String> = vec![];
        while self.today < to {
            let nobody = self.me().is_none();
            let mut l = self.passes(to, Tell::Own);
            if nobody || self.me().is_none() || self.line.lives.len() > life {
                o.truncate(MOST_LINES - 1 - l.len().min(MOST_LINES - 1));
                o.append(&mut l);
                return o;
            }
            let stop = l.iter().any(|t| ["Take care", "next to nothing", " is 18", " is 21", "prison", "free again"].iter().any(|w| t.contains(w)));
            o.extend(l.drain(1..).filter(|t| !t.starts_with("After you")));
            if stop { break }
        }
        let more = o.len().saturating_sub(MOST_LINES - 2);
        o.drain(..more);
        if more > 0 { o.insert(0, format!("... and {more} before that. (book)")) }
        o.insert(0, self.stands()[0].clone());
        o
    }
    // Until that day, or until something happens that is to be told
    pub(super) fn passes(&mut self, to: i32, tell: Tell) -> Vec<String> {
        // (what one did oneself today is no news, nor is a warning one has had)
        let done = self.today;
        let own = self.line.acts.iter().any(|a| a.day == done && !matches!(a.what, What::Plays | What::Dies(_)));
        let tells = |s: &Stop| (if s.text.starts_with("Take care") { s.day > done } else { !own || s.day != done || s.who == NONE }) && match tell { Tell::All => true, Tell::Loud => s.loud, Tell::Own => s.loud && s.who != NONE };
        let mut o = vec![];
        let long = to > self.today + 6;
        while self.today < to && o.is_empty() {
            let Some(p) = self.me() else { return self.years_pass() };
            let end = self.then.now() + YEAR;
            if long {
                self.line.goes_by(&self.was, p, self.today);
                self.then = a_year(&self.was, (&[], &[]), &self.line, end);
            }
            let next = self.then.halts(p, self.today).into_iter().find(|s| tells(s));
            // (a warning can be seen in the morning, everything else one knows on the next)
            let day = |s: &Stop| if s.text.starts_with("Take care") { s.day.max(self.today + 1) } else { s.day + 1 };
            let to = to.min(next.as_ref().map_or(i32::MAX, day)).min(end);
            let from = std::mem::replace(&mut self.today, to);
            o.extend(self.then.halts(p, from).into_iter().filter(|s| tells(s) && if s.text.starts_with("Take care") { s.day <= to && s.day >= from } else { s.day < to }).map(|s| format!("{}: {}.", date(s.day), s.text)));
            o.dedup();
            o.truncate(MOST_LINES - 3);
            if self.then.all[p as usize].died < to {
                return self.dies(p, o);
            }
            if to == end {
                self.new_year();
                self.then = until(&self.was, (&[], &[]), &mut self.line, self.today);
            }
        }
        if let Some(p) = self.me().filter(|_| long) {
            self.line.stays(p, self.today);
            self.then = a_year(&self.was, (&[], &[]), &self.line, self.today);
        }
        self.today_too();
        let head = self.stands();
        o.insert(0, head[0].clone());
        let heirs: Vec<u32> = self.heirs().iter().map(|h| h.who).collect();
        if heirs.first() != self.after.first() {
            o.push(self.after_line());
        }
        self.after = heirs;
        o
    }
    fn dies(&mut self, p: u32, mut o: Vec<String>) -> Vec<String> {
        let day = self.then.all[p as usize].died;
        self.line.stays(p, day + 1);
        self.then = until(&self.was, (&[], &[]), &mut self.line, day + 1);
        self.today = day + 1;
        self.today_too();
        let e = self.then.line.ends.iter().rev().find(|e| e.who == p).unwrap().clone();
        o.truncate(3);
        let had = format!("{}, {} and {}", crowns(e.purse * CROWNS), one_or(e.houses, "house"), one_or(e.firms, "business"));
        let to = e.to.iter().take(3).map(|k| self.who(*k)).collect::<Vec<_>>().join(", ");
        let nothing = e.purse * CROWNS < 1.0 && e.houses + e.firms == 0;
        o.push(if nothing { "There is nothing to leave.".into() } else { match e.goes { Goes::Nobody => format!("There is nobody. {had} go to the parish."), Goes::Law => format!("Nobody comes after you. {had} go to {to}."), _ => format!("{had} go to {to}.") } });
        match self.line.now[0] {
            Now::Plays(k) => {
                let mut others = self.others(p, day, k);
                o.push(format!("You go on as {}, {} years old.{}", self.who(k), self.then.age(k, self.today) as i32, if others.is_empty() { "" } else { " Or as:" }));
                others.truncate(2);
                o.append(&mut others);
            }
            Now::Waits(k) => o.push(format!("{} is {} and has to grow up first. Until then nobody touches it. (wait)", self.who(k), self.then.age(k, self.today) as i32)),
            Now::Unborn { .. } => o.push("Nothing is kept. Somewhere in the city a child will be born. (wait)".into()),
        }
        self.after = self.heirs().iter().map(|h| h.who).collect();
        o
    }
    // whom else one could have gone on as
    fn others(&self, p: u32, day: i32, but: u32) -> Vec<String> {
        let mut line = self.line.clone();
        line.acts.retain(|a| a.day < day);
        let s = a_year(&self.was, (&[], &[]), &line, day).morning(&self.was, day);
        s.after(p, day).into_iter().filter(|h| h.who != but && h.years >= AGE as f32).map(|h| format!("  go on as {}: {}, {}", h.who, self.then.called(h.who), h.years as i32)).collect()
    }
    fn goes_on_as(&mut self, n: &str) -> Vec<String> {
        let Ok(k) = n.parse::<u32>() else { return vec!["As whom? (their number)".into()] };
        let old = self.line.clone();
        let Some(l) = self.line.lives.iter().rev().find(|l| l.to != ALIVE).cloned().filter(|l| l.to + 1 == self.today) else { return vec!["Only on the day after a death.".into()] };
        if !self.others(l.who, l.to, NONE).iter().any(|t| t.starts_with(&format!("  go on as {k}:"))) || !self.line.goes_on_as(0, k, self.then.now()) {
            return vec!["They could not come after you.".into()];
        }
        let then = until(&self.was, (&[], &[]), &mut self.line, self.today);
        if self.line.now[0] != Now::Plays(k) {
            self.line = old;
            return vec!["They could not come after you.".into()];
        }
        self.then = then;
        self.today_too();
        self.after = self.heirs().iter().map(|h| h.who).collect();
        vec![format!("You go on as {}, {} years old, and everything is theirs.", self.who(k), self.then.age(k, self.today) as i32)]
    }
    // nobody can be played: the years go by, and a little is told of them
    fn years_pass(&mut self) -> Vec<String> {
        let from = ad(self.today);
        while self.me().is_none() {
            self.new_year();
        }
        self.today = self.was.now() + YEAR;
        self.then = until(&self.was, (&[], &[]), &mut self.line, self.today);
        self.today_too();
        let l = self.line.lives.len() - 1;
        let years = self.was.grew_up(&self.line, l);
        // half of a childhood, half of what was before
        let mut o: Vec<String> = vec![];
        let first = self.then.first_name(self.line.lives[l].who);
        let own = |t: &str| t.starts_with(&first);
        let (mine, others): (Vec<_>, Vec<_>) = years.into_iter().filter(|y| y.0 >= from && y.1 != "A quiet year.").partition(|y| own(&y.1));
        let some = |l: Vec<(i32, String)>, n: usize| { let step = (l.len() as f32 / n as f32).max(1.0); (0..n.min(l.len())).map(|k| l[(k as f32 * step) as usize].clone()).collect::<Vec<_>>() };
        let mut told = some(mine, 4);
        told.extend(some(others, 2));
        told.sort();
        o.extend(told.into_iter().map(|(y, t)| format!("{y}: {t}")));
        let p = self.line.lives[l].who;
        o.push(format!("{}. You are {}, {} years old.", date(self.today), self.who(p), self.then.age(p, self.today) as i32));
        o.push(self.after_line());
        self.after = self.heirs().iter().map(|h| h.who).collect();
        o
    }

    // ---- What one can see
    fn stands(&self) -> Vec<String> {
        let Some(p) = self.me() else { return vec![format!("{}. You are nobody. (wait)", date(self.today))] };
        let s = self.now();
        let q = &s.all[p as usize];
        let mut o = vec![format!("{}. {}, {}: {} in the purse{}.", date(self.today), self.who(p), s.age(p, self.today) as i32, crowns(self.then.purse_on(p, self.today) * CROWNS), if q.job == NONE { ", no work".into() } else if s.firms[q.job as usize].owner == p { format!(", leads {} ({})", s.firm(q.job), q.job) } else { format!(", works at {} ({})", s.firm(q.job), q.job) })];
        let h = &s.homes[q.home as usize];
        o.push(format!("You live in {}, {}{}.", s.places[h.place as usize].name, if h.owner == p { "in your own house".into() } else if h.owner == NONE { "in a house of the parish".into() } else if h.owner == q.partner { format!("in the house of {}", self.who(h.owner)) } else { format!("in a house of {}, for {} a year", self.who(h.owner), crowns(h.rent * CROWNS)) }, match h.who.len() { 1 => ", alone".into(), 2 => ", with one other".into(), n => format!(", with {} others", n - 1) }));
        // (or it looks as if nobody paid them)
        if q.job != NONE && q.purse * CROWNS < 100.0 {
            o.push("Food, rent and bills come off your pay, and there is hardly anything left over. Whatever is gathers in the purse, little by little.".into());
        }
        if q.partner != NONE || !q.kids.is_empty() {
            let kids: Vec<String> = q.kids.iter().filter(|k| s.all[**k as usize].died == ALIVE).map(|k| format!("{} {}", self.then.first_name(*k), s.age(*k, self.today) as i32)).collect();
            o.push(format!("Family: {}{}.", if q.partner != NONE { format!("married to {}", self.who(q.partner)) } else { "not married".into() }, if kids.is_empty() { String::new() } else { format!(", children: {}", kids.join(", ")) }));
        }
        if !q.owns.is_empty() {
            o.push(format!("Yours: {}.", q.owns.iter().take(6).map(|h| format!("house {h} in {}, worth {}{}", s.places[s.homes[*h as usize].place as usize].name, crowns(s.asked_for(*h) * CROWNS), if s.homes[*h as usize].rent > 0.0 { format!(", let for {}", crowns(s.homes[*h as usize].rent * CROWNS)) } else { String::new() })).collect::<Vec<_>>().join("; ")));
        }
        if s.in_debt(p) > 0.0 {
            o.push(format!("You owe {}.", crowns(s.in_debt(p) * CROWNS)));
        }
        let (at, of) = s.rank(p);
        o.push(format!("In all: {}.", s.stands_there(s.riches(p), at, of)));
        for x in self.then.signs(self.today).filter(|x| x.who == p) {
            o.push(format!("Take care: {} {}.{}", self.then.first_name(p), x.sign(), if x.tried { "" } else { " (heeds)" }));
        }
        o.push(self.after_line());
        o
    }
    fn after_line(&self) -> String {
        let Some(p) = self.me() else { return String::new() };
        let l = self.heirs();
        match l.first() {
            Some(h) => format!("After you: {}, {}{}.", self.who(h.who), if h.years < 1.0 { "a baby".into() } else { (h.years as i32).to_string() }, if h.years < AGE as f32 { ", who has to grow up first" } else { "" }),
            None => {
                let s = self.now();
                let to = s.next_of(p, s.all[p as usize].partner, self.today);
                format!("After you: nobody. {} would go to {}.", crowns(s.riches(p).max(0.0) * CROWNS), if to.is_empty() { "the parish".into() } else { to.iter().take(2).map(|k| self.who(*k)).collect::<Vec<_>>().join(" and ") })
            }
        }
    }
    fn after_me(&self) -> Vec<String> {
        let l = self.heirs();
        if l.len() < 2 {
            return vec![self.after_line()];
        }
        l.iter().take(MOST_LINES).enumerate().map(|(k, h)| format!("{}. {}, {}, {}", k + 1, self.who(h.who), h.years as i32, match h.by { Goes::Will => "by your will", Goes::Partner => "to whom you are married", _ => "your child" })).collect()
    }
    // people within reach; those of about one's age first, and whom one knows
    fn near(&self, name: Option<&str>) -> Vec<String> {
        let Some(p) = self.me() else { return vec![] };
        let s = self.now();
        let (place, a, me) = (s.place(p), s.age(p, self.today), &s.all[p as usize]);
        let tie = |q: u32| s.lives.minds.get(q as usize).map_or(0.0, |m| m.tie(p));
        let mut l: Vec<u32> = s.living.iter().copied().filter(|q| *q != p && s.age(*q, self.today) >= 18.0 && match name { Some(n) => s.called(*q).to_lowercase().contains(n), None => s.place(*q) == place }).collect();
        let fits = |q: u32| { let x = &s.all[q as usize]; x.partner == NONE && x.same == me.same && (x.woman != me.woman) != me.same && !s.kin(p, q) };
        let order = |q: u32| -tie(q).abs() * 3.0 + (s.age(q, self.today) - a).abs() * 0.05 - if fits(q) && me.partner == NONE { 0.6 } else { 0.0 };
        l.sort_by(|a, b| order(*a).total_cmp(&order(*b)).then(a.cmp(b)));
        l.iter().take(MOST_LINES).map(|q| {
            let x = &s.all[*q as usize];
            let knows = knows(tie(*q));
            let work = if x.job == NONE { "no work".into() } else if s.firms[x.job as usize].owner == *q { format!("leads {}", s.firm(x.job)) } else { format!("at {}", s.firm(x.job)) };
            format!("{}, {} {}, {}, {work}, {knows}{}", self.who(*q), if x.woman { "f" } else { "m" }, s.age(*q, self.today) as i32, if x.partner == NONE { "single" } else { "married" }, if x.purse > 3.0 { ", well off" } else { "" })
        }).collect()
    }
    fn work(&self) -> Vec<String> {
        let Some(p) = self.me() else { return vec![] };
        let s = self.now();
        let at = s.places[s.place(p) as usize].at;
        let mut l: Vec<(f32, u32)> = (0..s.firms.len() as u32).filter(|f| { let g = &s.firms[*f as usize]; g.to == ALIVE && g.place != NONE && g.owner != NONE && (g.staff.len() as f32) < g.size.round() + 0.5 && s.all[p as usize].job != *f }).map(|f| (far(s.places[s.firms[f as usize].place as usize].at, at), f)).filter(|f| f.0 <= s.reach()).collect();
        // (near ones first, and not always the same)
        l.sort_by_key(|f| ((f.0 / 500.0) as i32, hash2(f.1 as i32, self.today / 30, p)));
        let o: Vec<String> = l.iter().take(MOST_LINES).map(|(d, f)| { let g = &s.firms[*f as usize]; format!("works {f}: {}, {} people{}", s.firm(*f), g.staff.len(), if *d > 100.0 { format!(", {:.1} km away", d / 1000.0) } else { String::new() }) }).collect();
        if o.is_empty() { vec!["Nobody takes anybody on.".into()] } else { o }
    }
    fn for_sale(&self) -> Vec<String> {
        let Some(p) = self.me() else { return vec![] };
        let (s, purse) = (&self.then, self.then.purse_on(p, self.today));
        let place = s.place(p);
        let mut l: Vec<(f32, u32)> = (0..s.homes.len() as u32).filter(|h| { let x = &s.homes[*h as usize]; x.place == place && x.to == ALIVE && x.from <= self.today }).filter_map(|h| s.price_asked(h, p, self.today).ok().map(|v| (v, h))).collect();
        // those one can pay, the best first, and the cheapest of the others
        l.sort_by(|a, b| (a.0 > purse).cmp(&(b.0 > purse)).then(if a.0 > purse { a.0.total_cmp(&b.0) } else { b.0.total_cmp(&a.0) }).then(a.1.cmp(&b.1)));
        let mut o: Vec<String> = l.iter().take(5).map(|(v, h)| format!("buys {h}: a house for {}, {}{}", crowns(v * CROWNS), match s.homes[*h as usize].who.len() { 0 => "empty".into(), 1 => "one in it".into(), n => format!("{n} people in it") }, if *v > purse { " (too dear)" } else { "" })).collect();
        let mut f: Vec<(f32, u32)> = (0..s.firms.len() as u32).filter(|f| { let g = &s.firms[*f as usize]; g.place == place && s.leader(*f, self.today).is_ok_and(|q| q != p && !s.ours(q)) }).map(|f| (s.price_of(f) * 1.1, f)).collect();
        f.sort_by(|a, b| (a.0 > purse).cmp(&(b.0 > purse)).then(if a.0 > purse { a.0.total_cmp(&b.0) } else { b.0.total_cmp(&a.0) }).then(a.1.cmp(&b.1)));
        o.extend(f.iter().take(3).map(|(v, f)| format!("buys-firm {f}: {}, about {}, if they want to sell{}", s.firm(*f), crowns(v * CROWNS), if *v > purse { " (too dear)" } else { "" })));
        o
    }
    fn trades(&self) -> Vec<String> {
        let Some(p) = self.me() else { return vec![] };
        let (s, place) = (&self.was, self.then.place(p) as usize);
        let mut l: Vec<(f32, usize)> = tales::kinds(self.then.year).filter(|k| s.places[place].suits[*k] > 0.3).map(|k| (s.places[place].market.price[TRADES[k].ware] * s.places[place].suits[k], k)).collect();
        l.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        l.iter().take(MOST_LINES).map(|(v, k)| format!("opens {k}: {}{}", TRADES[*k].name[0], if *v > 1.15 { ", which is short here" } else if *v < 0.9 { ", of which there is enough" } else { "" })).collect()
    }
}
fn one_or(n: u32, what: &str) -> String {
    match n { 0 => format!("no {what}"), 1 => format!("one {what}"), _ if what == "business" => format!("{n} businesses"), _ => format!("{n} {what}s") }
}
// lines one can read
fn wrap(t: &str) -> Vec<String> {
    let mut o = vec![String::new()];
    for w in t.split([' ', '\n']) {
        if o.last().unwrap().len() + w.len() > 150 {
            o.push(String::new());
        }
        let l = o.last_mut().unwrap();
        *l += if l.is_empty() { "" } else { " " };
        *l += w;
    }
    o
}
// `play [file with lines] [name]`: lines from the keyboard, or from a file. What is played from the keyboard, or has a name, is kept in the folder of
// the world, and goes on the next time
pub(super) fn command(dir: &Path, a: &[String]) -> i32 {
    let library = std::env::var("LIBRARY").unwrap_or("../library".into());
    let (file, rest) = match a.split_first() { Some((f, rest)) if Path::new(f).is_file() => (Some(f), rest), _ => (None, a) };
    let name = rest.first().map(|n| n.as_str()).or(if file.is_none() { Some("family") } else { None });
    let family = name.map(|n| dir.join("families").join(n.replace(['/', '\\', '.'], "")));
    println!("The world is being read ...");
    let Ok(land) = Land::read(dir, library.as_ref()) else {
        eprintln!("{}: no world there", dir.display());
        return 1;
    };
    let mut g = match family.as_ref().and_then(|f| Game::again(&land, dir, library.as_ref(), f)) {
        Some(g) => g,
        None => {
            // (a spring day: DAY says another one, counted from New Year)
            let day = std::env::var("DAY").ok().and_then(|d| d.parse().ok()).unwrap_or(95).clamp(0, YEAR - 1);
            let Some(living) = Living::read(dir, library.as_ref()) else {
                eprintln!("{}: no people there who live on", dir.display());
                return 1;
            };
            let Some(mut g) = Sim::again(&land, &living.kept).and_then(|s| { let start = s.now() + YEAR; Game::begins(s, start + day) }) else { return 1 };
            println!("Nobody here is made up for you: you are one of {}. (help)", thousands(g.then.living.len()));
            g.disk = family.map(|dir| Disk { living, dir, year: 0 });
            g
        }
    };
    g.stands().iter().for_each(|l| println!("{l}"));
    let lines: Box<dyn Iterator<Item = String>> = match file {
        Some(f) => match std::fs::read_to_string(f) {
            Ok(t) => Box::new(t.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).map(|l| l.to_string()).collect::<Vec<_>>().into_iter()),
            Err(e) => {
                eprintln!("{f}: {e}");
                return 1;
            }
        },
        None => Box::new(std::io::stdin().lines().map_while(|l| l.ok())),
    };
    for l in lines {
        if file.is_some() {
            println!("\n> {l}");
        }
        if matches!(l.trim(), "quit" | "exit") {
            break;
        }
        let (day, many) = (g.today, g.line.acts.len());
        g.says(&l).iter().for_each(|l| println!("{l}"));
        if (day, many) != (g.today, g.line.acts.len()) {
            if let Err(e) = g.is_kept() {
                eprintln!("it could not be written down: {e:?}");
            }
        }
    }
    println!("\n{}", g.now().family_book(&g.line, g.today));
    0
}
