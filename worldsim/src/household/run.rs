// Beginning something, breaking it off, taking it up again, finishing it, and what comes of it for them, for the home and for the others in it.
use super::choose::{Due, FALLS, PORTION};
use super::home::Meal;
use super::*;

const LATELY: f32 = 9.0 * 1440.0; // after so many minutes a third of the housework somebody did is still remembered
impl Life {
    // Everything that happens until then
    pub fn run(&mut self, until: T) {
        while let Some(Reverse((t, i))) = self.queue.peek().copied().filter(|q| q.0 .0 < until) {
            self.queue.pop();
            if self.souls[i as usize].next == t {
                self.now = t;
                self.turn(i as usize, t);
            }
        }
        self.now = until;
    }
    // at the start: most lie in bed, some are at work
    pub(super) fn wakes_up_in_it(&mut self, i: usize) {
        let (t, home) = (self.now, self.home(i).spot);
        self.souls[i].plan.clear();
        match self.due(i, t).filter(|d| d.from <= t) {
            Some(d) => {
                self.souls[i].need = [0.7, 0.55, 0.7, 0.7, 0.6, 0.5, 0.6, 0.6];
                self.souls[i].up = t - 700;
                self.souls[i].here = d.spot;
                self.spots[d.spot as usize].here.push(i as u32);
                self.goes_on(i, t);
            }
            None => {
                self.spots[home as usize].here.push(i as u32);
                let (c, bed) = (cards(), self.souls[i].bed);
                self.souls[i].up = t - 240;
                self.begin(i, Step { offer: c.sleep as u16, thing: bed, spot: home, what: 0, mins: 0.0, done: 0.0, why: Why::Bed }, t);
            }
        }
    }
    // somebody has finished, or something has become urgent
    fn turn(&mut self, i: usize, t: T) {
        let h = self.souls[i].home as usize;
        let empty = self.spots[self.homes[h].spot as usize].here.is_empty();
        self.homes[h].settle(t, empty);
        self.settle(i, t);
        let over = t >= self.souls[i].doing.till;
        if self.souls[i].ill.is_some() && t >= self.souls[i].skip {
            self.souls[i].ill = None;
        }
        // (the baby that would have woken them has been fed by somebody else meanwhile)
        if over && self.asleep(i) && !(300..1200).contains(&t.rem_euclid(DAY)) && self.souls[i].need[SLEEP] < 0.75 && self.home(i).children.iter().any(|k| k.age == 0) {
            // (and nobody sleeps the clock round for it)
            let more = self.night(i, t).min((660 + self.souls[i].doing.from - t) as f32);
            if more > 60.0 {
                (self.souls[i].doing.till, self.souls[i].next) = (t + more as T, t + more as T);
                self.queue.push(Reverse((t + more as T, i as u32)));
                return;
            }
        }
        let rest = self.stop(i, t, over);
        if !over {
            let urgent = self.choose(i, t);
            self.souls[i].plan.extend(rest);
            self.begin(i, urgent, t);
        } else {
            self.goes_on(i, t);
        }
    }
    // needs, up to now
    pub(super) fn settle(&mut self, i: usize, t: T) {
        let s = &mut self.souls[i];
        let n = (t - s.at) as f32;
        if n > 0.0 {
            (0..N).for_each(|k| s.need[k] = (s.need[k] + s.rate[k] * n).clamp(0.0, 1.0));
            s.spent[cards().offers[s.doing.step.offer as usize].counts] += n;
            s.at = t;
        }
    }
    // the thing they are at becomes free, and what they have done of it counts. What is left of it, if it can be taken up again
    pub(super) fn stop(&mut self, i: usize, t: T, over: bool) -> Option<Step> {
        let c = cards();
        let d = self.souls[i].doing;
        let (o, x) = (d.step.offer as usize, &c.offers[d.step.offer as usize]);
        let h = self.souls[i].home as usize;
        let part = if d.till > d.from { (t - d.from) as f32 / (d.till - d.from) as f32 } else { 1.0 };
        let did = part * (1.0 - d.step.done);
        let done = d.step.done + did;
        let (mut broke, mut luck) = (None, self.dice(0xb8ea ^ (d.step.thing as u64) << 16, i, t));
        if d.step.thing != TOWN {
            let home = &mut self.homes[h];
            let q = &mut home.things[d.step.thing as usize];
            q.used.retain(|j| *j != i as u32);
            let room = &mut home.rooms[q.room as usize];
            if room.shut == i as u32 {
                room.shut = NOBODY;
            }
            if over && x.runs > 0.0 {
                (q.until, q.runs) = (t + x.runs as T, o as u16);
            }
            // things wear out with the years, and old ones break more often
            let (card, days) = (&c.all[q.card as usize], (t - q.last).max(0) as f32 / 1440.0);
            (q.worn, q.last) = ((q.worn + days / (365.0 * card.lasts)).min(1.0), t);
            if card.breaks > 0.0 && !q.broken && x.does != As::Mend && luck.luck(card.breaks * (0.4 + 1.2 * q.worn) * days / 365.0) {
                q.broken = true;
                broke = Some(card.name.clone());
            }
        }
        if let Some(what) = broke {
            self.feels(i, -0.08, 6.0, Cause::Broke, t);
            self.note(i, t, format!("finds that the {what} is broken"), 0.9);
        }
        // ---- in the home
        let away = d.step.spot != self.homes[h].spot;
        self.changes(h, o, did);
        let mins = (t - d.from) as f32;
        let home = &mut self.homes[h];
        home.money -= x.costs * self.dear * did;
        if matches!(USES[x.counts], "cooking" | "housework" | "shopping" | "children") {
            let left = (-((t - home.at_chores) as f32) / LATELY).exp();
            home.chores.iter_mut().for_each(|c| *c *= left);
            home.at_chores = t;
            home.chores[self.souls[i].nth] += mins;
        }
        if x.tends != [0.0; 4] && d.step.thing != TOWN {
            let kid = home.things[d.step.thing as usize].child as usize;
            for k in 0..home.children.len() {
                // (what is made for one of them is there for the others too)
                if k == kid || x.kids && home.gets_along(kid, k, x, t) {
                    let c = &mut home.children[k];
                    c.settle(t);
                    (0..4).for_each(|n| c.need[n] = (c.need[n] + x.tends[n] * did).min(1.0));
                    home.stock[GROCERIES] = (home.stock[GROCERIES] + if k == kid { 0.0 } else { x.home[GROCERIES] * did }).max(0.0);
                }
            }
        }
        // the children eat along
        if over && x.kids && !away && x.gives[FOOD] > 0.3 {
            for k in home.children.iter_mut().filter(|k| k.age > 0 && !k.away(t) && !k.asleep(t)) {
                k.settle(t);
                if k.need[0] < 0.75 {
                    home.stock[GROCERIES] = (home.stock[GROCERIES] - k.eats() * 0.6).max(0.0);
                    k.need[0] = 1.0;
                }
            }
        }
        match x.does {
            As::Cook => {
                home.cooks = NOBODY;
                if over { self.cooked(i, d.step, t) }
            }
            As::Eat => if let Some(m) = self.souls[i].plate.take() {
                // what is still on the plate goes back into the pot
                let (fresh, by, back) = (m.fresh(t), m.by, m.left * (1.0 - part));
                home.stock[DISHES] += 1.2 * m.left * part;
                match home.meals.iter_mut().find(|x| (x.made, x.by, x.offer) == (m.made, m.by, m.offer)) { Some(x) => x.left += back, None => home.meals.push(home::Meal { left: back, ..m }) }
                home.meals.retain(|m| m.left > 0.2 && t - m.made < 4 * DAY);
                if over && (fresh > 0.72 || fresh < 0.3) {
                    self.feels(i, if fresh > 0.7 { 0.08 } else { -0.05 }, 3.0, if by == i as u32 { Cause::Ate(fresh > 0.7) } else { Cause::Shared(by) }, t);
                }
            },
            As::Shop => {
                let more = home.bags() * did;
                home.stock[GROCERIES] += more;
                home.money -= more * PORTION * self.dear;
            }
            As::Mend => if over && d.step.thing != TOWN {
                let q = &mut home.things[d.step.thing as usize];
                // (whoever is paid for it can do it)
                if x.skill.is_none() || self.souls[i].skill[1] * 0.9 + 0.25 > unit(hash(t as u32 ^ self.souls[i].key)) {
                    (q.broken, q.worn) = (false, (q.worn - 0.1).max(0.0));
                    self.feels(i, 0.08, 6.0, Cause::Mended(true), t);
                } else {
                    self.feels(i, -0.08, 6.0, Cause::Mended(false), t);
                    self.note(i, t, "has not got it to work".into(), 0.8);
                }
            },
            _ => {}
        }
        // ---- in themselves
        let s = &mut self.souls[i];
        if let Some(k) = x.skill {
            s.skill[k] = (s.skill[k] + x.learns * mins / 60.0 * (1.0 - s.skill[k])).min(1.0);
        }
        s.to[o].fed = s.fed(o, t) + mins / 80.0;
        if over {
            s.to[o].last = t;
            s.to[o].which = d.step.what;
            if x.once { self.homes[h].did(o, t) }
            // at which hour they usually do it
            let at = (d.from.rem_euclid(DAY) / 6) as f32;
            let [old, much] = s.to[o].habit.map(|v| v as f32);
            let off = (at - old + 120.0).rem_euclid(240.0) - 120.0;
            s.to[o].habit = if much < 1.0 || off.abs() > 20.0 { [if much < 60.0 { at } else { old } as u8, (much - 25.0).max(12.0) as u8] } else { [(old + off * 0.25).rem_euclid(240.0) as u8, (much + 22.0).min(255.0) as u8] };
            if let Some(f) = x.feel.as_ref().filter(|f| self.dice(0xfee1 ^ (o as u64) << 16, i, t).luck(f.p)) {
                self.feels(i, f.by, f.hours, Cause::Did(o as u16), t);
            }
        }
        match x.does {
            As::Sleep => self.wakes(i, t, over),
            As::Way => self.arrives(i, d.step.spot),
            As::Work if over => self.leaves_work(i, t),
            _ => {}
        }
        if over {
            for (k, w) in x.wrong.iter().enumerate() {
                if self.dice(0xbad ^ (k as u64) << 8 ^ (o as u64) << 16, i, t).luck(self.chance(w, i, t, x.skill)) {
                    self.goes_wrong(i, d.step, k, t);
                }
            }
            if let Some(next) = x.then.filter(|n| !(c.offers[*n].does == As::Eat && self.homes[h].meal(t).is_none())) {
                // (with a thing of its own, unless it is done in the same place)
                let spot = if away && c.card(next).town { d.step.spot } else { self.homes[h].spot };
                let thing = if c.card(next).town { Some(TOWN) } else { self.homes[h].offers.iter().find(|x| x.0 as usize == next).map(|x| x.1) };
                if let Some(thing) = thing {
                    let n = &c.offers[next];
                    let step = self.step(i, next, thing, spot, (n.takes.0 + n.takes.1) * 0.5, Why::Again, t, f32::MAX);
                    self.souls[i].plan.push(step);
                }
            }
        }
        let left = d.step.mins * (1.0 - part);
        (!over && left > 6.0 && !matches!(x.does, As::Wait | As::Idle | As::Way)).then_some(Step { mins: left, done, why: Why::Again, ..d.step })
    }
    // what it does to the home
    fn changes(&mut self, h: usize, o: usize, part: f32) {
        let x = &cards().offers[o];
        let home = &mut self.homes[h];
        for k in 0..M {
            // (what a machine gives it gives when it has run)
            home.stock[k] = if x.all[k] { home.stock[k] * (1.0 - part) } else if x.runs > 0.0 && x.home[k] > 0.0 { home.stock[k] } else { (home.stock[k] + x.home[k] * part).max(0.0) };
        }
        home.stock[DIRT] = home.stock[DIRT].min(1.3);
        home.stock[RUBBISH] = home.stock[RUBBISH].min(1.3);
    }
    pub(super) fn feels(&mut self, i: usize, by: f32, hours: f32, of: Cause, t: T) {
        let l = &mut self.souls[i].moods;
        // the same again is not twice as much
        l.retain(|m| m.of != of && m.now(t).abs() > 0.015);
        l.push(Mood { by, at: t, half: hours * 60.0, of });
    }
    fn goes_wrong(&mut self, i: usize, step: Step, k: usize, t: T) {
        let c = cards();
        let w = &c.offers[step.offer as usize].wrong[k];
        let h = self.souls[i].home as usize;
        (0..M).for_each(|k| self.homes[h].stock[k] = (self.homes[h].stock[k] + w.home[k]).max(0.0));
        (0..N).for_each(|k| self.souls[i].need[k] = (self.souls[i].need[k] + w.gives[k]).clamp(0.0, 1.0));
        if w.breaks && step.thing != TOWN {
            self.homes[h].things[step.thing as usize].broken = true;
        }
        self.feels(i, w.feel, w.hours, Cause::Wrong(step.offer, k as u8), t);
        self.note(i, t, w.says.clone(), 0.9);
    }
    // a meal is ready: who is at home and could eat is called
    fn cooked(&mut self, i: usize, step: Step, t: T) {
        let c = cards();
        let h = self.souls[i].home as usize;
        let (x, w) = (&c.offers[step.offer as usize], &c.offers[step.offer as usize].what[step.what as usize]);
        let skill = x.skill.map_or(0.5, |k| self.souls[i].skill[k]);
        let good = (w.good * 0.5 + 0.15 + 0.45 * (skill - w.hard * 0.7) + 0.2 * (self.dice(0xf00d, i, t).f() - 0.5)).clamp(0.05, 1.0);
        let thrifty = self.souls[i].mind[2] > 0.0 && self.dice(0x1ef7, i, t).luck(0.5);
        let home = &mut self.homes[h];
        home.children.iter_mut().for_each(|k| k.settle(t));
        let kids: f32 = home.children.iter().filter(|k| !k.away(t) && !k.asleep(t)).map(|k| k.eats()).sum();
        let here = home.who.iter().filter(|j| self.souls[**j as usize].here == home.spot || self.souls[**j as usize].need[FOOD] < 0.6).count() as f32;
        // what is left over is for tomorrow, if they are the ones to think of it
        let more = if thrifty { home.who.len() as f32 } else { 0.0 };
        let much = (here.max(1.0) + kids + more).min(home.stock[GROCERIES] / w.groceries);
        home.stock[GROCERIES] = (home.stock[GROCERIES] - much * w.groceries).max(0.0);
        home.meals.push(Meal { offer: step.offer, what: step.what, left: much, good, made: t, by: i as u32 });
        let ate = kids.min((much - 1.0).max(0.0));
        if ate > 0.0 {
            home.meals.last_mut().unwrap().left -= ate;
            home.stock[DISHES] += home.children.len() as f32;
            home.children.iter_mut().filter(|k| !k.away(t) && !k.asleep(t)).for_each(|k| k.need[0] = (k.need[0] + ate / kids).min(1.0));
        }
        // (one of the portions is the cook's)
        let mut left = much - ate - 1.0;
        let (all, eat) = (home.who.clone(), c.eat);
        for j in all.into_iter().filter(|j| *j != i as u32) {
            let s = &self.souls[j as usize];
            let doing = &c.offers[s.doing.step.offer as usize];
            if left > 0.4 && s.here == self.homes[h].spot && !doing.whole && doing.does != As::Sleep && s.need[FOOD] < 0.8 {
                left -= 1.0;
                let Some(thing) = self.homes[h].offers.iter().find(|x| x.0 as usize == eat).map(|x| x.1) else { continue };
                let step = self.step(j as usize, eat, thing, self.homes[h].spot, 25.0, Why::Called(i as u32), t, f32::MAX);
                self.interrupt(j as usize, step, t);
            }
        }
    }
    // something else first, and then they go on with what they were at
    pub(super) fn interrupt(&mut self, i: usize, step: Step, t: T) {
        self.settle(i, t);
        let rest = self.stop(i, t, false);
        self.souls[i].plan.extend(rest);
        self.souls[i].plan.push(step);
        self.goes_on(i, t);
    }
    fn wakes(&mut self, i: usize, t: T, over: bool) {
        let s = &mut self.souls[i];
        if !over {
            return;
        }
        let (rest, woken) = (s.need[SLEEP], std::mem::take(&mut s.woken));
        let slept = t - std::mem::replace(&mut s.up, t);
        self.says_so(i, t, format!("gets up after {} of sleep", tell::long(slept as f32)), 0.3, tell::Kind::Up);
        if rest < 0.72 || woken > 1.5 {
            self.feels(i, -0.10 - 0.2 * (0.72 - rest).max(0.0), 5.0, Cause::Slept(false), t);
        } else if rest > 0.96 && woken < 0.5 {
            self.feels(i, 0.07, 4.0, Cause::Slept(true), t);
        }
    }
    fn arrives(&mut self, i: usize, spot: u32) {
        self.souls[i].here = spot;
        self.spots[spot as usize].here.push(i as u32);
    }
    // how the day was: skill, mood and luck
    fn leaves_work(&mut self, i: usize, t: T) {
        let s = &self.souls[i];
        let r = self.dice(0xda1, i, t).f() + s.mood(t) * 0.15 + s.mind[2] * 0.05;
        if r > 0.86 {
            self.feels(i, 0.10, 5.0, Cause::Day(true), t);
        } else if r < 0.12 {
            self.feels(i, -0.13, 5.0, Cause::Day(false), t);
        }
    }
    // the next thing: what was planned, what they are due at, or whatever is best
    pub(super) fn goes_on(&mut self, i: usize, t: T) {
        let due = self.due(i, t);
        let leaves = |l: &Life, d: Due, from: u32| d.from - l.way(i, from, d.spot).ceil() as T;
        if let Some(d) = due {
            if t >= leaves(self, d, self.souls[i].here) - 2 {
                // (whatever they had in mind waits; what they were eating they eat up)
                self.souls[i].plan.retain(|p| p.why == Why::Order);
                let work = cards().work as u16;
                return self.begin(i, Step { offer: work, thing: TOWN, spot: d.spot, what: 0, mins: (d.till - t) as f32, done: 0.0, why: Why::Duty }, t);
            }
        }
        while let Some(mut p) = self.souls[i].plan.pop() {
            let left = due.map_or(f32::MAX, |d| (leaves(self, d, p.spot) - t) as f32 - self.way(i, self.souls[i].here, p.spot));
            if self.at_it(i, p.offer as usize) { continue }
            // there is no time for it any more, or it was so long ago that nobody thinks of it
            if p.mins > left {
                if cards().offers[p.offer as usize].whole || left < 5.0 { continue }
                p.mins = left;
            }
            return self.begin(i, p, t);
        }
        let step = self.choose(i, t);
        self.begin(i, step, t);
    }
    pub(super) fn begin(&mut self, i: usize, mut step: Step, t: T) {
        let c = cards();
        let h = self.souls[i].home as usize;
        let here = self.souls[i].here;
        // ---- they are not there yet, or somebody else is at it
        if step.spot != here {
            self.souls[i].plan.push(step);
            step = Step { offer: c.walk as u16, thing: TOWN, spot: step.spot, what: self.by(i, here, step.spot), mins: self.way(i, here, step.spot), done: 0.0, why: step.why };
            self.spots[here as usize].here.retain(|j| *j != i as u32);
        }
        let mut x = &c.offers[step.offer as usize];
        if x.does == As::Work {
            if let Some(d) = self.due(i, t).filter(|d| d.from <= t + 30) {
                step.mins = (d.till - t).max(1) as f32;
                if d.first && t > d.from + 6 {
                    self.souls[i].late += 1.0;
                    self.feels(i, -0.10, 3.0, Cause::Late, t);
                }
            }
        }
        if step.thing != TOWN {
            let home = &self.homes[h];
            // another one of its kind will do
            let card = home.things[step.thing as usize].card;
            let child = c.all[card as usize].each == Each::Child;
            let free = |k: usize| {
                let (q, r) = (&home.things[k], &home.rooms[home.things[k].room as usize]);
                (q.broken == (x.does == As::Mend)) && q.until <= t && (r.shut == NOBODY || r.shut == i as u32) && (x.does == As::Sleep || child || q.used.len() <= x.join as usize)
            };
            let first = step.thing as usize;
            let other = if free(first) { Some(first) } else if matches!(x.does, As::Sleep | As::Mend) || child { None } else { (0..home.things.len()).find(|k| home.things[*k].card == card && free(*k)) };
            match other {
                Some(k) => step.thing = k as u16,
                None => {
                    let q = &home.things[first];
                    let shut = home.rooms[q.room as usize].shut;
                    let by = if shut != NOBODY { shut } else { q.used.first().copied().unwrap_or(NOBODY) };
                    let mins = if by != NOBODY { self.souls[by as usize].doing.till - t } else { q.until - t };
                    // who has waited once does not wait again
                    if q.broken != (x.does == As::Mend) || mins > 25 || c.offers[self.souls[i].doing.step.offer as usize].does == As::Wait {
                        let other = Step { offer: c.idle as u16, thing: TOWN, spot: here, what: 0, mins: 8.0, done: 0.0, why: Why::Nothing };
                        return self.begin(i, if step.why == Why::Nothing { other } else { let w = self.choose(i, t); if w.offer == step.offer { other } else { w } }, t);
                    }
                    self.souls[i].plan.push(step);
                    step = Step { offer: c.wait as u16, thing: TOWN, mins: (mins + 1).max(1) as f32, done: 0.0, why: Why::Wait(by), ..step };
                    x = &c.offers[step.offer as usize];
                }
            }
        }
        if x.does == As::Eat {
            // their portion is theirs from here on. If there is none, somebody else has had the last
            let home = &mut self.homes[h];
            let Some(k) = home.meal(t) else {
                let other = self.choose(i, t);
                return self.begin(i, other, t);
            };
            let much = home.meals[k].left.min(1.0 - step.done);
            home.meals[k].left -= much;
            self.souls[i].plate = Some(home::Meal { left: much, ..home.meals[k] });
        }
        if step.thing != TOWN {
            let home = &mut self.homes[h];
            home.things[step.thing as usize].used.push(i as u32);
            if x.shuts {
                let r = home.room_of(step.thing as usize);
                home.rooms[r].shut = i as u32;
            }
            if x.does == As::Cook {
                home.cooks = i as u32;
            }
        }
        if x.does == As::Sleep {
            step.mins = self.night(i, t);
            if step.done == 0.0 && self.souls[i].doing.step.why != Why::Bed { self.souls[i].up = t }
        }
        let till = t + step.mins.round().max(1.0) as T;
        let rate = self.rates(i, x, &step);
        let s = &mut self.souls[i];
        (s.doing, s.rate, s.next, s.at) = (Doing { step, from: t, till }, rate, till, t);
        // nobody goes on for long with something that cannot wait
        if !x.whole && x.does != As::Work {
            for k in [TOILET, FOOD] {
                let (n, least) = (s.need[k], if k == FOOD { 0.15 } else { 0.10 });
                if rate[k] < 0.0 && n > least && x.gives[k] <= 0.0 && !(k == FOOD && x.does == As::Sleep) {
                    s.next = s.next.min(t + ((n - least) / -rate[k]).ceil().max(1.0) as T);
                }
            }
        }
        self.did[step.offer as usize] += (step.done == 0.0) as u32;
        self.queue.push(Reverse((self.souls[i].next, i as u32)));
        self.tells(i);
    }
    // how long the night will be: until they are rested, or have to get up
    fn night(&self, i: usize, t: T) -> f32 {
        let s = &self.souls[i];
        let need = (1.0 - s.need[SLEEP]) / 0.87 * s.sleeps() * 60.0;
        let mut d = self.dice(0x5ee, i, t);
        // whoever wakes up too early turns over once more
        let evening = (t - 240).div_euclid(DAY) * DAY + (s.late_bird() * 60.0) as T;
        let morning = (evening - t) as f32 + s.sleeps() * 60.0 - 45.0;
        let mut mins = need.max(if (120.0..620.0).contains(&morning) { morning } else { 0.0 }) + 5.0 + 20.0 * d.f() + (-s.mood(t)).max(0.0) * 50.0;
        let seven = t.div_euclid(DAY) * DAY + 400 + if t.rem_euclid(DAY) > 600 { DAY } else { 0 };
        if self.home(i).children.iter().any(|k| k.small()) && (150..660).contains(&(seven - t)) {
            // children wake up early
            mins = mins.min((seven - t) as f32 + 50.0 * d.f());
        }
        let next = self.home(i).turn(s.nth) >= 1.0;
        for k in self.home(i).children.iter().filter(|k| k.small() && !k.away(t)) {
            // whoever sleeps by day sleeps until one of them is hungry, and at night the baby wakes the one whose turn it is
            match (k.asleep(t), k.age) {
                (false, _) => mins = mins.min((k.need[0] - 0.12) * 500.0).max(45.0),
                (true, 0) if next => mins = mins.min((k.need[0] - 0.12) * 850.0).max(45.0),
                _ => {}
            }
        }
        if let Some(d) = self.due(i, t).filter(|d| d.first) {
            let up = d.from - self.way(i, self.home(i).spot, d.spot) as T - self.ready(i);
            mins = mins.min((up - t) as f32).max(20.0);
        }
        mins
    }
    fn rates(&self, i: usize, x: &Offer, step: &Step) -> [f32; N] {
        let s = &self.souls[i];
        let mut r: [f32; N] = std::array::from_fn(|k| -FALLS[k] * self.pace(i, k));
        let others = self.spots[s.here as usize].here.iter().filter(|j| **j != i as u32 && !self.asleep(**j as usize)).count() as f32;
        // (alone it is quiet, and it gets lonely)
        r[QUIET] = if others == 0.0 { 0.10 } else { -0.02 * others.min(4.0) * (1.0 - 0.4 * s.mind[1]) } / 60.0;
        r[COMPANY] += others.min(3.0) * 0.008 / 60.0;
        match x.does {
            As::Sleep => {
                r[FOOD] *= 0.32;
                r[TOILET] *= 0.30;
                r[WASH] *= 0.5;
                (r[COMPANY], r[FUN]) = (0.0, 0.0);
                (r[SLEEP], r[COMFORT], r[QUIET]) = (0.87 / s.sleeps() / 60.0, 0.12 / 60.0, 0.10 / 60.0);
                return r;
            }
            As::Work => {
                let hard = s.job.as_ref().map_or(0.2, |j| j.0.hard);
                (r[TOILET], r[COMPANY], r[QUIET]) = ((0.65 - s.need[TOILET]).max(0.0) / 60.0, 0.03 / 60.0, -0.04 / 60.0);
                r[COMFORT] -= (0.01 + 0.05 * hard) / 60.0;
                r[WASH] -= 0.04 * hard / 60.0;
                r[SLEEP] -= 0.006 * hard / 60.0;
                r[FOOD] -= 0.015 * hard / 60.0;
            }
            _ => {}
        }
        (r[COMFORT], r[WASH], r[SLEEP], r[FOOD]) = (r[COMFORT] - 0.15 * x.strain / 60.0, r[WASH] - 0.35 * x.strain / 60.0, r[SLEEP] - 0.03 * x.strain / 60.0, r[FOOD] - 0.08 * x.strain / 60.0);
        let whole = (step.mins / (1.0 - step.done).max(0.05)).max(1.0);
        let good = if step.thing == TOWN { 0.5 } else { self.homes[s.home as usize].things[step.thing as usize].good };
        for k in 0..N {
            let g = match (x.does, k) { (As::Eat, FOOD) => 0.72 * s.plate.map_or(1.0, |m| m.left / (1.0 - step.done).max(0.05)), _ => x.gives[k] * if k == COMFORT { 0.75 + 0.5 * good } else { 1.0 } };
            if g != 0.0 {
                r[k] = g / whole + r[k] * 0.3;
            }
        }
        r
    }
}
impl Soul {
    // how much of it they have had lately
    pub(super) fn fed(&self, o: usize, t: T) -> f32 {
        self.to[o].fed / (1.0 + (t - self.to[o].last).max(0) as f32 / 900.0)
    }
}
