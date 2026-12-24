# weaves ties.rs into the rest
S='/tmp/claude-0/s/046816329543/scratchpad/city'
D=S+'/work-life/p2/worldsim/src/household/'
class F:
    def __init__(s,n): s.p=D+n; s.t=open(s.p).read()
    def sub(s,a,b,n=1):
        assert a in s.t,(s.p,a); s.t=s.t.replace(a,b,n); return s
    def end(s): open(s.p,'w').write(s.t)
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
