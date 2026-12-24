# weaves ties.rs into the rest
S='/tmp/claude-0/s/046816329543/scratchpad/city'
D=S+'/work-life/p2/worldsim/src/household/'
class F:
    def __init__(s,n): s.p=D+n; s.t=open(s.p).read()
    def sub(s,a,b,n=1):
        assert a in s.t,(s.p,a); s.t=s.t.replace(a,b,n); return s
    def end(s): open(s.p,'w').write(s.t)
# ---- mod.rs
m=F('mod.rs')
m.sub("//   run.rs    beginning,","//   ties.rs   what people think of one another, and what they say\n//   run.rs    beginning,")
m.sub("pub mod tell;\n","pub mod tell;\npub mod ties;\n")
m.sub("use std::cmp::Reverse;","use ties::*;\nuse std::cmp::Reverse;")
m.sub("Again, Bed, Wait(u32), With(u32) }","Again, Bed, Wait(u32), With(u32), Date, Talk(u8) }")
m.sub("pub mins: f32, pub done: f32, pub why: Why }","pub mins: f32, pub done: f32, pub why: Why, pub with: u32 }")
m.sub("Broke, Mended(bool) }","Broke, Mended(bool), Said(u16, u32, bool), Waited(u32) }")
m.sub("    pub wed: u32, // in Life::souls\n","    pub wed: u32, // in Life::souls\n    pub loves: bool, // women\n")
m.sub("    skip: T,       // no work until then\n","    skip: T,       // no work until then\n    pub knows: Vec<Tie>,\n    pub lived: Vec<Lived>, // what there is to tell, their own and what they have heard\n    pub dates: Vec<Date>,\n    promise: [T; 2], // until when they take care to do their share, and to be quiet\n")
m.sub("    pub did: Vec<u32>, // how often everything was begun\n","    pub did: Vec<u32>, // how often everything was begun\n    pub said: Vec<u32>, // and said\n    pub pairs: Vec<(i32, u32, u32)>, // who became a couple, and on which day\n    pub quarrels: Vec<(i32, u32, u32)>,\n")
m.sub("did: vec![0; c.offers.len()] };","did: vec![0; c.offers.len()], said: vec![0; c.says.len()], pairs: vec![], quarrels: vec![] };")
m.sub("        l.town = c.offers.iter()","        l.meet_first(town);\n        l.town = c.offers.iter()")
m.sub("done: 0.0, why: Why::Bed };","done: 0.0, why: Why::Bed, with: NONE };")
m.sub("wed: p.wed, bed,","wed: p.wed, loves: !p.woman, bed,")
m.sub("skip: T::MIN, spent","skip: T::MIN, knows: vec![], lived: vec![], dates: vec![], promise: [T::MIN; 2], spent")
m.end()
# ---- books.rs
b=F('books.rs')
b.sub("    pub wed: u32,\n","    pub wed: u32,\n    pub kin: Vec<u32>, // parents, children, brothers and sisters\n")
b.sub("wed: b.wed(p).unwrap_or(NONE), purse","wed: b.wed(p).unwrap_or(NONE), kin: b.kin(p), purse")
b.sub("wed, purse: v(30)","wed, kin: vec![], purse: v(30)")
b.end()
# ---- home.rs
h=F('home.rs')
h.sub("    pub near: Vec<u32>,","    pub beside: Vec<u32>, // whom one hears through the wall: homes, in Life::homes\n    pub near: Vec<u32>,")
h.end()
# ---- choose.rs
c=F('choose.rs')
c.sub("pub struct Due { pub from: T, pub till: T, pub spot: u32, pub first: bool }","pub struct Due { pub from: T, pub till: T, pub spot: u32, pub first: bool, pub date: Option<Date> }")
c.sub("    // the next thing they have to be at, or the one that is on\n    pub fn due(","""    // the next thing they have to be at, or the one that is on: work, or somebody who waits
    pub fn due(&self, i: usize, t: T) -> Option<Due> {
        let work = self.shift(i, t);
        let date = self.souls[i].dates.iter().filter(|d| d.till > t + 5).min_by_key(|d| d.from).map(|d| Due { from: d.from, till: d.till, spot: d.spot, first: false, date: Some(*d) });
        match (work, date) { (Some(w), Some(d)) => Some(if d.from < w.from { d } else { w }), (w, d) => w.or(d) }
    }
    pub fn shift(""")
c.sub("first: true }, Due { from: noon + 40, till: b, spot: *spot, first: false }]","first: true, date: None }, Due { from: noon + 40, till: b, spot: *spot, first: false, date: None }]")
c.sub("if let Some(d) = self.due(i, t).filter(|d| d.first || d.from <= t).or_else(|| self.due(i, t + 240)) {","if let Some(d) = self.shift(i, t).filter(|d| d.first || d.from <= t).or_else(|| self.shift(i, t + 240)) {")
c.sub("let care = (0.75 + 0.35 * s.mind[2]) * turn;","// (whoever has promised to do more does, for a while)\n        let care = (0.75 + 0.35 * s.mind[2]) * turn * if s.promise[0] > t { 1.5 } else { 1.0 };\n        // how much it bothers them to be loud now: somebody sleeps here, or next door\n        let night = !(390.0..1320.0).contains(&minute);\n        let hush = (0.5 + 0.4 * s.mind[1] - 0.2 * s.mind[4] + if s.promise[1] > t { 0.8 } else { 0.0 }).max(0.1) * if h.who.iter().any(|j| *j != i as u32 && self.asleep(*j as usize)) { 0.9 } else if night { 0.35 } else { 0.0 };")
c.sub("            if s.ill.is_some() && (x.strain > 0.1 || !own) {","            if x.noise > 0.0 && own {\n                add(-x.noise * hush, Why::Nothing);\n            }\n            if s.ill.is_some() && (x.strain > 0.1 || !own) {")
c.sub("        let (w, o, spot) = best.unwrap_or(","        if let Some((score, j, mins, o, why)) = self.talk_to(i, t, now[COMPANY], at_home.leave.min(place(here).leave), &mut dice) {\n            if best.is_none_or(|b| score > b.0.score) {\n                return Step { offer: o as u16, thing: TOWN, spot: here, what: 0, mins, done: 0.0, why, with: j };\n            }\n        }\n        let (w, o, spot) = best.unwrap_or(")
c.sub("what: 0, mins, done: 0.0, why };\n        if !x.what","what: 0, mins, done: 0.0, why, with: match why { Why::With(j) => j, _ => NONE } };\n        if !x.what")
c.sub("As::Way | As::Work | As::Wait)","As::Way | As::Work | As::Wait | As::Talk | As::Phone)")
c.end()
# ---- run.rs
r=F('run.rs')
r.t=r.t.replace("done: 0.0, why: Why::Bed }","done: 0.0, why: Why::Bed, with: NONE }").replace("done: 0.0, why: Why::Duty }","done: 0.0, why: Why::Duty, with: NONE }").replace("done: 0.0, why: step.why };","done: 0.0, why: step.why, with: NONE };").replace("done: 0.0, why: Why::Nothing };","done: 0.0, why: Why::Nothing, with: NONE };")
r.sub("        self.changes(h, o, did);","        self.changes(h, o, did);\n        if matches!(x.does, As::Talk | As::Phone) {\n            self.talk_ends(i, d, t);\n        }")
r.sub("            As::Work if over => self.leaves_work(i, t),","            As::Work if over => self.leaves_work(i, t),\n            // whoever had to wait for the bathroom does not forget it at once\n            As::Wait if over && mins > 8.0 => if let Why::Wait(j) = d.step.why { if j != NOBODY { self.holds(i, j as usize, Grudge::Door, 0.03, t) } },")
r.sub("        if over {\n            for (k, w) in x.wrong","        if over && d.step.why == Why::Date {\n            self.met(i, d.step, t);\n        } else if over && mins > 7.0 && !x.shuts && matches!(x.does, As::Plain | As::Eat | As::Work) {\n            self.mixes(i, o, mins, t);\n        }\n        if over {\n            for (k, w) in x.wrong")
r.sub("        l.push(Mood { by, at: t, half: hours * 60.0, of });","        l.push(Mood { by, at: t, half: hours * 60.0, of });\n        // (what one has said oneself is no news)\n        if by.abs() > 0.045 && !matches!(of, Cause::Slept(_)) {\n            self.remembers(i, Lived { who: i as u32, what: of, at: t, by });\n        }")
r.sub("                let work = cards().work as u16;","""                if let Some(w) = d.date {
                    self.souls[i].dates.retain(|x| *x != w);
                    let step = self.step(i, w.offer as usize, TOWN, w.spot, (d.till - d.from) as f32, Why::Date, t);
                    return self.begin(i, Step { mins: (d.till - d.from) as f32, with: w.with, ..step }, t);
                }
                let work = cards().work as u16;""")
r.sub("        self.did[step.offer as usize] +=","        if step.done == 0.0 && x.does == As::Sleep && step.mins > 180.0 && step.spot == self.homes[h].spot {\n            self.thinks_it_over(i, t);\n        }\n        if x.noise > 0.25 && step.spot == self.homes[h].spot {\n            self.is_loud(i, x.noise, t);\n        }\n        self.did[step.offer as usize] +=")
r.sub("        self.tells(i);\n    }\n    // how long the night","        self.tells(i);\n        if matches!(x.does, As::Talk | As::Phone) && !matches!(step.why, Why::With(_)) {\n            self.talk_begins(i, step, t);\n        }\n    }\n    // how long the night")
r.sub("            let g = match (x.does, k) { (As::Eat, FOOD) => 0.72,","            let g = match (x.does, k) { (As::Eat, FOOD) => 0.72, (As::Talk | As::Phone, COMPANY) => x.gives[k] * (0.6 + 0.6 * s.likes(step.with)),")
r.sub("home.chores[self.souls[i].nth] += mins;\n        }","home.chores[self.souls[i].nth] += mins;\n        }\n        // (whoever earns the money has done something for the house as well)\n        if x.does == As::Work {\n            home.chores[self.souls[i].nth] += mins * 0.15;\n        }")
r.end()
# ---- tell.rs
t=F('tell.rs')
t.sub("pub dull: bool, pub kind: Kind }","pub dull: bool, pub kind: Kind, pub with: u32 }")
t.sub("Did, Note, Bed, Up, Walk }","Did, Note, Said, Bed, Up, Walk }")
t.sub("        t = t.replace(\"to {place}\"","        if t.contains(\"{other}\") {\n            t = t.replace(\"{other}\", self.souls.get(step.with as usize).map_or(\"somebody\", |s| s.name.as_str()));\n        }\n        t = t.replace(\"to {place}\"")
t.sub("            Why::With(j) => format!(\"{} is doing it too\", name(j)),","            Why::With(j) => format!(\"{} is doing it too\", name(j)),\n            Why::Date => format!(\"has arranged it with {}\", name(d.step.with)),\n            Why::Talk(k) => [\"likes to talk\", \"has something on the mind\", \"wants to say sorry\", \"sees that something is wrong\", \"has something to tell\", \"likes to be near them\"][k as usize].into(),")
t.sub("Why::Bed => self.due(i, d.from)","Why::With(_) => matches!(x.does, As::Talk | As::Phone), Why::Talk(k) => k == 0 || k > 3, Why::Bed => self.due(i, d.from)")
t.sub("dull, kind };\n        self.told.push(line);","dull, kind, with: d.step.with };\n        self.told.push(line);")
t.sub("weight, dull: true, kind });\n        }\n    }","""weight, dull: true, kind, with: NONE });
        }
    }
    // something said between two: told once, if anybody follows the life of one of them
    pub(super) fn talked(&mut self, i: usize, j: usize, t: T, text: String, weight: f32) {
        if self.watched[i] || self.watched[j] {
            self.told.push(Line { at: t, till: t, who: i as u32, offer: 0, text, why: String::new(), weight, dull: true, kind: Kind::Said, with: j as u32 });
        }
    }""")
t.sub("            Cause::Broke =>","            Cause::Said(k, j, well) => { let x = &cards().says[k as usize]; if well { &x.feel } else { &x.sting }.as_ref().map_or(String::new(), |f| f.says.replace(\"{who}\", &name(j))) }\n            Cause::Waited(j) => format!(\"{} never came\", name(j)),\n            Cause::Broke =>")
t.sub("filter(|x| only.is_none_or(|w| w == x.who))","filter(|x| only.is_none_or(|w| w == x.who || x.kind == Kind::Said && w == x.with))")
t.sub("            let name = if only.is_some() {","            if x.kind == Kind::Said {\n                // (of a talk between two of the household once is enough)\n                o += &format!(\"           {}{}\\n\", if only == Some(x.who) { String::new() } else { format!(\"{} \", self.souls[x.who as usize].name) }, x.text);\n                k += 1;\n                continue;\n            }\n            let name = if only.is_some() {")
t.sub("matches!(x.kind, Kind::Note | Kind::Up | Kind::Bed)","matches!(x.kind, Kind::Note | Kind::Up | Kind::Bed | Kind::Said)")
t.end()
