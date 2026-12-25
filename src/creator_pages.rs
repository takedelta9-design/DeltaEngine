// The pages of the character creator, laid out like Humanoit's editor: one for each part of the body, sliders in cm, mm and per cent beside what the
// tape says, its starting faces, a search through everything, and numbers that can be typed.
use super::*;

pub(super) const ROOMS: [&str; 6] = ["Body", "Face", "Hands", "Feet", "Skin", "Pose"];
const FOLDS: usize = 300; // the sections of a page fold by themselves: FOLDS + 40 * page + section

// Humanoit's starting faces, as its own sliders say them (src/head/catalog.js there, MIT). They are a millimetre or two apart, hardly to be told from
// each other: a button should do more, so they are worn stronger than written
const STRONGER: f32 = 2.5;
#[rustfmt::skip]
pub(super) const FACES: [(&str, &[(&str, f32)]); 8] = [
    ("Neutral", &[]),
    ("Iris", &[("Proportions/Temple width", -8.0), ("Brows/Brow height", 19.0), ("Brows/Arch", 12.0), ("Eyes/Eye size", 24.0), ("Eyes/Eye spacing", 8.0), ("Eyes/Outer tilt", 18.0), ("Nose/Bridge", -17.0), ("Nose/Nostril width", -24.0), ("Nose/Length", -15.0), ("Nose/Tip angle", 12.0), ("Cheeks/Cheekbone prominence", 31.0), ("Cheeks/Cheek fullness", 6.0), ("Mouth/Width", -4.0), ("Mouth/Upper lip fullness", 26.0), ("Mouth/Lower lip fullness", 21.0), ("Jaw and chin/Jaw width", -31.0), ("Jaw and chin/Chin length", -11.0), ("Jaw and chin/Chin width", -14.0)]),
    ("Lena", &[("Proportions/Face width", 17.0), ("Proportions/Forehead height", 9.0), ("Eyes/Eye spacing", -12.0), ("Eyes/Outer tilt", -16.0), ("Eyes/Opening", 14.0), ("Nose/Nostril width", 11.0), ("Nose/Length", -26.0), ("Cheeks/Cheek fullness", 38.0), ("Cheeks/Cheekbone prominence", 13.0), ("Mouth/Width", 20.0), ("Mouth/Upper lip fullness", 13.0), ("Mouth/Lower lip fullness", 17.0), ("Mouth/Mouth assembly height", 5.0), ("Jaw and chin/Chin length", -26.0), ("Jaw and chin/Jaw width", -8.0)]),
    ("Mira", &[("Proportions/Temple width", 9.0), ("Brows/Brow height", 18.0), ("Brows/Arch", 18.0), ("Eyes/Eye size", 12.0), ("Eyes/Eye spacing", 21.0), ("Eyes/Outer tilt", 31.0), ("Nose/Nostril width", 36.0), ("Nose/Bridge", -32.0), ("Nose/Length", -8.0), ("Nose/Projection", -20.0), ("Nose/Tip angle", 11.0), ("Cheeks/Cheekbone prominence", 28.0), ("Cheeks/Cheek fullness", 11.0), ("Mouth/Width", 28.0), ("Mouth/Upper lip fullness", 37.0), ("Mouth/Lower lip fullness", 31.0), ("Jaw and chin/Chin projection", 19.0), ("Jaw and chin/Jaw width", -7.0)]),
    ("Noa", &[("Proportions/Face width", -21.0), ("Proportions/Forehead height", 8.0), ("Proportions/Temple width", -13.0), ("Brows/Brow height", -5.0), ("Eyes/Eye size", 7.0), ("Eyes/Outer tilt", 9.0), ("Eyes/Eye depth", -18.0), ("Nose/Nostril width", -18.0), ("Nose/Bridge", 18.0), ("Nose/Length", 16.0), ("Nose/Projection", 14.0), ("Cheeks/Cheekbone prominence", 14.0), ("Cheeks/Cheek fullness", -17.0), ("Mouth/Lower lip fullness", 9.0), ("Mouth/Width", -11.0), ("Jaw and chin/Jaw width", -8.0), ("Jaw and chin/Chin projection", 9.0), ("Jaw and chin/Chin length", 19.0)]),
    ("Orion", &[("Proportions/Face width", 22.0), ("Proportions/Temple width", 19.0), ("Brows/Brow height", -22.0), ("Brows/Brow projection", 35.0), ("Brows/Arch", -11.0), ("Eyes/Eye size", -6.0), ("Eyes/Eye spacing", -7.0), ("Eyes/Eye depth", -16.0), ("Nose/Bridge", 23.0), ("Nose/Nostril width", 17.0), ("Nose/Projection", 22.0), ("Nose/Length", 16.0), ("Cheeks/Cheekbone prominence", 7.0), ("Cheeks/Cheek fullness", -21.0), ("Jaw and chin/Jaw width", 36.0), ("Jaw and chin/Jaw angle", -26.0), ("Jaw and chin/Chin length", 15.0), ("Jaw and chin/Chin width", 27.0), ("Jaw and chin/Chin projection", 25.0), ("Mouth/Width", 11.0)]),
    ("Kai", &[("Proportions/Face width", 11.0), ("Brows/Brow height", -18.0), ("Brows/Arch", -21.0), ("Eyes/Eye size", 5.0), ("Eyes/Outer tilt", 19.0), ("Eyes/Opening", -14.0), ("Eyes/Eye spacing", 17.0), ("Nose/Nostril width", 9.0), ("Nose/Bridge", -22.0), ("Cheeks/Cheekbone prominence", 24.0), ("Cheeks/Cheek fullness", -7.0), ("Mouth/Width", 10.0), ("Mouth/Lower lip fullness", 13.0), ("Jaw and chin/Chin width", 18.0), ("Jaw and chin/Jaw width", 22.0), ("Jaw and chin/Chin length", 10.0)]),
    ("Ari", &[("Proportions/Face width", -4.0), ("Proportions/Temple width", -9.0), ("Brows/Brow height", -13.0), ("Brows/Brow projection", 19.0), ("Eyes/Eye spacing", 3.0), ("Eyes/Opening", -14.0), ("Nose/Bridge", 21.0), ("Nose/Length", 32.0), ("Nose/Projection", 26.0), ("Nose/Tip angle", -14.0), ("Cheeks/Cheekbone prominence", 24.0), ("Cheeks/Cheek fullness", -13.0), ("Mouth/Width", 13.0), ("Jaw and chin/Chin width", 12.0), ("Jaw and chin/Chin length", 7.0), ("Jaw and chin/Chin projection", 24.0), ("Ears/Ear size", 13.0)]),
];

pub(super) enum Part {
    Bars(Vec<(Id, String)>),
    Chips(usize, Vec<(Id, String)>),
    Title(String),
}
use Part::*;
pub(super) struct Section {
    pub title: String,
    about: Option<usize>, // the part of the body (PARTS) that can have a shape of its own; none: the whole person
    pub parts: Vec<Part>,
}

fn fine(d: &Data, group: &str) -> Part {
    Bars(d.sliders.iter().enumerate().filter(|s| s.1.group == group).map(|(i, s)| (Id::Fine(i), s.name.clone())).collect())
}
fn named(names: &[&str], from: usize, id: impl Fn(usize) -> Id) -> Vec<(Id, String)> {
    names.iter().enumerate().map(|(i, n)| (id(from + i), n.to_string())).collect()
}
// everything one page holds. A group of sliders nobody thought of here lands at the end of the first page: none can get lost
pub(super) fn sections(s: &Scene, room: usize) -> Vec<Section> {
    sections_of(&s.d, &s.tapes, room)
}
fn sections_of(d: &Data, tapes: &[marks::Tape], room: usize) -> Vec<Section> {
    let mut o: Vec<Section> = Vec::new();
    let mut add = |title: &str, about: Option<usize>, parts: Vec<Part>| {
        if parts.iter().any(|p| matches!(p, Bars(l) | Chips(_, l) if !l.is_empty())) {
            o.push(Section { title: title.into(), about, parts });
        }
    };
    let groups = |first: &str| -> Vec<String> {
        let mut l: Vec<String> = Vec::new();
        for g in d.sliders.iter().map(|s| &s.group).filter(|g| g.strip_prefix(first).is_some_and(|r| r.starts_with(" · "))) {
            if !l.contains(g) {
                l.push(g.clone());
            }
        }
        l
    };
    let short = |g: &str| g.split(" · ").nth(1).unwrap_or(g).to_string();
    // slices of a limb, one under the other
    let slices = |first: &str| groups(first).iter().flat_map(|g| [Title(short(g)), fine(d, g)]).collect::<Vec<_>>();
    match room {
        0 => {
            add("Person", None, vec![Bars(MACROS.iter().enumerate().take(9).map(|(i, m)| (Id::Macro(i), m.0.to_string())).collect())]);
            let tape = |l: &[&str]| Title(tapes.iter().filter(|t| l.contains(&t.name)).map(|t| format!("{} {:.0}", t.name, t.cm)).collect::<Vec<_>>().join("    ") + " cm");
            let mut l = if tapes.is_empty() { vec![] } else { vec![tape(&["chest", "waist", "hips", "neck"]), tape(&["upper arm", "wrist", "thigh", "calf"])] };
            for g in ["Upper Torso", "Lower Torso", "Neck", "Arms", "Legs"] {
                l.extend([Title(g.into()), fine(d, g)]);
            }
            add("Measurements", None, l);
            add("Proportions", None, vec![fine(d, "Proportions")]);
            add("Joint placement", None, vec![fine(d, "Joint placement")]);
            add("Muscles", None, vec![Bars(named(&DETAIL[8..], 8, Id::Detail))]);
            add("Soft tissue", None, vec![Bars(named(&SOFT, 0, Id::Soft))]);
            add("Chest", Some(1), vec![Bars(vec![(Id::Macro(9), "size".into()), (Id::Macro(10), "firmness".into())]), fine(d, "Chest shape")]);
            add("Glutes", Some(1), vec![fine(d, "Glutes")]);
            add("Back and shoulders", Some(1), vec![fine(d, "Back & shoulders")]);
            add("Outline of the torso", Some(1), slices("Torso"));
            add("Outline of the arms", Some(2), slices("Arm"));
            add("Outline of the legs", Some(4), slices("Leg"));
            add("Sculpt", None, vec![fine(d, "Sculpt")]);
            add("From real people", Some(1), vec![fine(d, "scan_body")]);
            add("Survivor", None, vec![Bars(vec![(Id::Strength, "strength".into())]), Chips(2, named(&["left-handed", "right-handed"], 0, Id::Handed))]);
            add("Change one part only", None, vec![Chips(4, std::iter::once("whole").chain(PARTS).enumerate().map(|(i, p)| (Id::Part(i), p.to_string())).collect())]);
            let known = ["Upper Torso", "Lower Torso", "Neck", "Arms", "Legs", "Proportions", "Joint placement", "Chest shape", "Glutes", "Back & shoulders", "Sculpt", "scan_body", "Teeth", "expression", "scan_face"];
            let mut rest: Vec<&str> = d.sliders.iter().map(|s| s.group.as_str()).filter(|g| !known.contains(g) && !["Torso", "Arm", "Leg", "Face", "Hands", "Feet"].iter().any(|f| g.strip_prefix(f).is_some_and(|r| r.starts_with(" · ")))).collect();
            rest.dedup();
            for g in rest {
                add(g, human::belongs(g), vec![fine(d, g)]);
            }
        }
        1 => {
            add("Starting faces", Some(0), vec![Chips(4, FACES.iter().enumerate().map(|(i, f)| (Id::Face(i), f.0.to_string())).collect())]);
            for g in groups("Face") {
                let first = match short(&g).as_str() {
                    "Eyes" => vec![(Id::Pick(1), "colour".to_string()), (Id::Pick(3), "lashes".to_string())],
                    "Brows" => vec![(Id::Pick(2), "brows".to_string())],
                    _ => vec![],
                };
                add(&short(&g), Some(0), vec![Bars(first), fine(d, &g)]);
            }
            add("Teeth", Some(0), vec![fine(d, "Teeth")]);
            add("Expression", Some(0), vec![Bars(vec![(Id::Look(4), "smile".into())]), fine(d, "expression")]);
            add("From real people", Some(0), vec![fine(d, "scan_face")]);
        }
        2 | 3 => {
            for g in groups(ROOMS[room]) {
                add(&short(&g), human::belongs(&g), vec![fine(d, &g)]);
            }
        }
        4 => {
            add("Skin", None, vec![Bars(vec![(Id::Pick(0), "skin".into()), (Id::Look(0), "tone".into())]), Bars(named(&DETAIL[..8], 0, Id::Detail))]);
            add("Hair", None, vec![Bars(vec![(Id::Pick(4), "haircut".into())]), Bars(named(&LOOKS[1..4], 1, Id::Look))]);
        }
        _ => {
            add("Movement", None, vec![Chips(4, MOVES.iter().enumerate().map(|(i, m)| (Id::Move(i), m.to_string())).collect()), Chips(1, vec![(Id::Drive, "Walk them around   G".into())])]);
            add("Shown over the picture", None, vec![Chips(4, marks::SHOW.iter().enumerate().map(|(i, m)| (Id::Show(i), m.to_string())).collect())]);
        }
    }
    o
}

impl Panel {
    pub(super) fn fold_of(room: usize, section: usize) -> usize {
        FOLDS + 40 * room + section
    }
    // at the start only the first section of every page is open
    pub(super) fn folds() -> impl Iterator<Item = usize> {
        (0..ROOMS.len()).flat_map(|r| (1..40).map(move |k| Self::fold_of(r, k)))
    }
    pub(super) fn sees_tapes(&self) -> bool {
        !self.hair && self.room == 0 && self.find.is_empty() && !self.folded.contains(&Self::fold_of(0, 1))
    }
    pub(super) fn room_rows(&self, s: &Scene) -> Vec<Row> {
        let mut l = Layout { rows: vec![], y: TOP - self.scroll };
        l.chips(4, ROOMS.iter().enumerate().map(|(i, r)| (Id::Room(i), r.to_string())).chain([(Id::Hair, "Hair   H".into())]));
        l.chips(6, named(&SEES, 0, Id::See));
        l.chips(4, [(Id::Do(0), "Undo"), (Id::Do(1), "Redo"), (Id::Act(0), "Random  R"), (Id::Act(1), "Mix parts"), (Id::Act(4), "Save   F5"), (Id::Act(5), "Load   F9"), (Id::Act(3), "Start anew"), if s.c.own.iter().any(|o| o.is_some()) { (Id::Act(2), "Parts off") } else { (Id::Even, "Both sides") }].map(|(i, n)| (i, n.to_string())));
        l.bar(Id::Find, "find".into());
        l.y += 6.0;
        if self.part > 0 {
            l.chips(1, [(Id::Part(0), format!("Only the {} changes. Click: everything again", PARTS[self.part - 1]))]);
        }
        let words: Vec<String> = self.find.to_lowercase().split_whitespace().map(String::from).collect();
        // a search goes through all pages, and so does the choice of one part
        let rooms = if words.is_empty() && self.part == 0 { self.room..self.room + 1 } else { 0..ROOMS.len() };
        let top = l.rows.len();
        for r in rooms {
            for (k, sec) in sections(s, r).into_iter().enumerate() {
                let own = sec.about.map_or(r == 0 && k < 1, |p| p + 1 == self.part);
                if self.part > 0 && !own {
                    continue;
                }
                if words.is_empty() {
                    let g = Self::fold_of(r, k);
                    l.rows.push((Id::Fold(g), [6.0, l.y, ui::PW as f32 - 6.0, l.y + 22.0], sec.title));
                    l.y += 26.0;
                    if self.folded.contains(&g) {
                        continue;
                    }
                    for p in sec.parts {
                        match p {
                            Title(t) => l.title(t),
                            Chips(n, c) => l.chips(n, c),
                            Bars(b) => b.into_iter().for_each(|(id, n)| l.bar(id, n)),
                        }
                    }
                    l.y += 6.0;
                    continue;
                }
                let mut under = String::new();
                let mut told = String::new();
                for p in sec.parts {
                    let list = match p {
                        Title(t) => {
                            under = t;
                            continue;
                        }
                        Chips(..) => continue,
                        Bars(b) => b,
                    };
                    let head = if under.is_empty() { format!("{} · {}", ROOMS[r], sec.title) } else { format!("{} · {}", sec.title, under) };
                    let all = head.to_lowercase();
                    for (id, n) in list {
                        let name = n.to_lowercase();
                        if words.iter().all(|w| all.contains(w.as_str()) || name.contains(w.as_str())) {
                            if told != head {
                                l.title(head.clone());
                                told = head.clone();
                            }
                            l.bar(id, n);
                        }
                    }
                }
            }
        }
        if l.rows.len() == top && !words.is_empty() {
            l.title("nothing by that name");
        }
        l.rows
    }
    // what a value is in its own measure
    pub(super) fn say(s: &Scene, id: Id, v: f32) -> Option<String> {
        Some(match id {
            Id::Fine(i) => {
                let f = &s.d.sliders[i];
                let by = f.says(v) - f.ends[1];
                match f.unit.as_str() {
                    u if v.abs() < 0.001 => format!("0 {u}"),
                    "%" => format!("{by:+.0} %"),
                    "" => format!("{v:+.2}"),
                    u => format!("{by:+.1} {u}"),
                }
            }
            Id::Macro(0) => match v {
                v if v < 0.005 => "female".into(),
                v if v > 0.995 => "male".into(),
                v => format!("{:.0} %", v * 100.0),
            },
            Id::Macro(1) => format!("{v:.0} yrs"),
            Id::Macro(4) => format!("{:.0} cm", s.rest.height * 100.0),
            Id::Macro(_) | Id::Soft(_) | Id::Detail(_) | Id::Fiber(_) | Id::Look(_) | Id::Brush(1) => format!("{:.0} %", v * 100.0),
            Id::Strength => format!("{v:.1}"),
            _ => return None,
        })
    }
    // and back: what was typed, as the slider's value
    pub(super) fn hear(s: &Scene, id: Id, x: f32) -> Option<f32> {
        let (lo, hi, _) = Self::range(&s.d, id);
        let v = match id {
            Id::Fine(i) => {
                let f = &s.d.sliders[i];
                let [a, mid, b] = f.ends;
                let far = if x < 0.0 { mid - a } else { b - mid };
                if f.unit.is_empty() { x } else if far > 0.0 { x / far } else { 0.0 }
            }
            Id::Macro(1) | Id::Strength => x,
            Id::Macro(4) => {
                // the height comes out of all sliders together: halve the way until the tape agrees
                let mut c = s.c.clone();
                let (mut a, mut b) = (lo, hi);
                for _ in 0..12 {
                    let m = 0.5 * (a + b);
                    c.base.m[4] = m;
                    if s.d.rest(&c).height * 100.0 < x { a = m } else { b = m }
                }
                0.5 * (a + b)
            }
            Id::Macro(_) | Id::Soft(_) | Id::Detail(_) | Id::Fiber(_) | Id::Look(_) => x / 100.0,
            _ => return None,
        };
        Some(v.clamp(lo, hi))
    }
    // one of the starting faces: the sliders of the face as it has them, everything else of the face at rest
    pub(super) fn start_face(&mut self, s: &mut Scene, i: usize) {
        for k in 0..s.d.sliders.len() {
            let f = &s.d.sliders[k];
            let name = match f.group.strip_prefix("Face · ") {
                Some(g) => format!("{g}/{}", f.name),
                None if f.group == "scan_face" => String::new(),
                None => continue,
            };
            let v = FACES[i].1.iter().find(|f| f.0 == name).map_or(0.0, |f| f.1 * STRONGER);
            let v = Self::hear(s, Id::Fine(k), v).unwrap_or(0.0);
            self.set(&mut s.c, Id::Fine(k), v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // every slider of the file stands on exactly one page, and every starting face uses sliders there are. Needs the people file
    #[test]
    fn every_slider_has_a_page() {
        if !std::path::Path::new("assets/humans/body.bin").exists() {
            return;
        }
        let d = Data::load("assets/humans/body.bin");
        let mut seen = vec![0; d.sliders.len()];
        let known: Vec<String> = d.sliders.iter().filter_map(|s| Some(format!("{}/{}", s.group.strip_prefix("Face · ")?, s.name))).collect();
        for r in 0..ROOMS.len() {
            for p in sections_of(&d, &[], r).into_iter().flat_map(|s| s.parts) {
                if let Bars(l) = p {
                    l.iter().for_each(|(id, _)| if let Id::Fine(i) = id { seen[*i] += 1 });
                }
            }
        }
        let bad: Vec<String> = d.sliders.iter().zip(&seen).filter(|s| *s.1 != 1).map(|(s, n)| format!("{} {n}", s.key())).collect();
        assert!(bad.is_empty(), "not on one page: {bad:?}");
        for (face, l) in FACES {
            l.iter().for_each(|(n, v)| assert!(known.contains(&n.to_string()) && v.abs() <= 100.0, "{face}: {n}"));
        }
    }
}

// rows of the panel, one under the other
pub(super) struct Layout {
    pub rows: Vec<Row>,
    pub y: f32,
}
impl Layout {
    pub fn title(&mut self, text: impl Into<String>) {
        self.rows.push((
            Id::Caption,
            [9.0, self.y, ui::PW as f32 - 9.0, self.y + 24.0],
            text.into(),
        ));
        self.y += 29.0;
    }
    pub fn bar(&mut self, id: Id, name: String) {
        self.rows.push((id, [8.0, self.y, ui::PW as f32 - 8.0, self.y + ROW], name));
        self.y += ROW;
    }
    pub fn chips(&mut self, n: usize, labels: impl IntoIterator<Item = (Id, String)>) {
        let width = (ui::PW as f32 - 16.0) / n as f32;
        let mut lines = 0;
        for (i, (id, label)) in labels.into_iter().enumerate() {
            let x = 8.0 + (i % n) as f32 * width;
            let y = self.y + (i / n) as f32 * 27.0;
            self.rows
                .push((id, [x + 1.5, y, x + width - 1.5, y + 23.0], label));
            lines = i / n + 1;
        }
        self.y += lines as f32 * 27.0 + 5.0;
    }
}
