//! Clothing workspace. The drawing and hit-testing code use the same rows.
use super::{cloth, ui, Id, Panel, Row, Scene, MOVES, ROW, TOP};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Desk {
    pub open: bool,
    pub layer: usize,
    pub page: usize,
    pub files: Vec<PathBuf>,
}

pub(super) const TABS: [&str; 5] = ["Pattern", "Fabric", "Details", "Library", "Shape"];
pub(super) const SWATCHES: [[f32; 3]; 10] = [
    [0.62, 0.11, 0.34],
    [0.58, 0.35, 0.81],
    [0.48, 0.42, 0.82],
    [0.35, 0.29, 0.70],
    [0.10, 0.72, 0.82],
    [0.052, 0.55, 0.86],
    [0.99, 0.42, 0.86],
    [0.88, 0.57, 0.52],
    [0.08, 0.88, 0.18],
    [0.0, 1.0, 0.0],
];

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
    fn buttons(&mut self, n: usize, names: &[&str], id: impl Fn(usize) -> Id) {
        self.chips(
            n,
            names
                .iter()
                .enumerate()
                .map(|(i, name)| (id(i), name.to_string())),
        );
    }
    fn bars(&mut self, g: cloth::Garment, items: &[usize]) {
        for &i in items {
            self.rows.push((
                Id::Sew(i),
                [8.0, self.y, ui::PW as f32 - 8.0, self.y + ROW],
                g.label(i).into(),
            ));
            self.y += ROW;
        }
        self.y += 6.0;
    }
}

impl Panel {
    pub(super) fn work_rows(&self, scene: &Scene) -> Vec<Row> {
        let mut l = Layout {
            rows: vec![],
            y: TOP - self.scroll,
        };
        let d = &self.desk;
        let w = &scene.cloth;
        l.chips(
            3,
            [
                (Id::Closet, "< Body".into()),
                (Id::Do(0), "Undo".into()),
                (Id::Do(1), "Redo".into()),
            ],
        );
        l.buttons(4, &["Front", "Quarter", "Side", "Back"], Id::See);
        l.buttons(7, &MOVES, Id::Move);
        l.buttons(3, &["Top", "Bottom", "Outerwear"], Id::Layer);
        l.chips(5, [0, 4, 1, 2, 3].map(|i| (Id::Page(i), TABS[i].into())));
        let g = w.worn[d.layer];
        if d.page == 3 {
            l.title("Save a design or export the fitted mesh");
            l.buttons(3, &["Save piece", "Save outfit", "Export OBJ"], |i| {
                Id::Tailor(4 + i)
            });
            l.title("Wardrobe   /   click a file to wear it");
            l.buttons(1, &["Refresh library"], |_| Id::Tailor(7));
            l.chips(
                1,
                d.files.iter().enumerate().rev().map(|(i, path)| {
                    (
                        Id::Load(i),
                        path.file_name().unwrap().to_string_lossy().into_owned(),
                    )
                }),
            );
            return l.rows;
        }
        let name = g.map_or("Choose a pattern", |g| g.name());
        l.title(format!(
            "{}    /    {name}",
            ["TOP", "BOTTOM", "OUTERWEAR"][d.layer]
        ));
        if d.page == 0 || g.is_none() {
            let cut = |l: Option<usize>| cloth::cuts::choice(l).into_iter().map(|(i, n)| (Id::Wear(cloth::WEARS.len() + i), n.to_string())).collect::<Vec<_>>();
            let (sewn, shoes) = (cut(Some(d.layer)), cut(None));
            if !sewn.is_empty() {
                l.title("Cut and sewn from real patterns");
                l.chips(3, sewn.into_iter());
                l.title("Drawn patterns    /    yours to change");
            }
            l.chips(
                3,
                cloth::WEARS
                    .iter()
                    .enumerate()
                    .filter(|(_, w)| w.1 == usize::from(d.layer == 1))
                    .map(|(i, w)| (Id::Wear(i), w.0.to_string()))
                    .chain([(Id::Remove, "Remove".into())]),
            );
            if !shoes.is_empty() {
                l.title("Shoes    /    click again to take them off");
                l.chips(3, shoes.into_iter());
            }
        }
        if let Some(g) = g {
            match d.page {
                // the sliders for cut and colour are for the drawn ones
                0 if g.cut > 0 => {
                    l.title("Drape & motion");
                    l.bars(g, &[12, 13, 32, 33, 34]);
                }
                1 | 2 if g.cut > 0 => l.title("Sewn garments keep their cloth and colour for now"),
                0 => {
                    l.title("Cut & fit");
                    l.bars(g, &[0, 1, 2, 3, 8, 9, 10, 11]);
                    l.title("Drape & motion");
                    l.bars(g, &[12, 13, 32, 33, 34]);
                }
                1 => {
                    l.title("Material");
                    l.chips(
                        3,
                        cloth::CLOTHS.iter().enumerate().map(|(i, c)| {
                            (
                                Id::Choice(7, i, 5),
                                c.0.trim_start_matches("cloth: ").into(),
                            )
                        }),
                    );
                    l.title("Print");
                    l.buttons(3, &cloth::PRINTS, |i| Id::Choice(14, i, 5));
                    l.bars(g, &[15, 16]);
                    for (start, label) in [(4, "Base dye"), (17, "Accent dye")] {
                        l.title(label);
                        l.chips(
                            10,
                            (0..SWATCHES.len()).map(|i| (Id::Swatch(start, i), String::new())),
                        );
                        l.bars(g, &[start, start + 1, start + 2]);
                    }
                }
                4 => {
                    l.title("Silhouette    /    added width from top to hem");
                    l.bars(g, &[24, 25, 26, 27, 28]);
                    if d.layer != 1 {
                        l.title("Sleeve profile");
                        l.bars(g, &[29, 30]);
                    }
                    if g.has_skirt() {
                        l.bars(g, &[31]);
                    }
                    l.title("Body measurements in cm");
                    l.buttons(1, &["Show measuring tapes"], |_| Id::Show(5));
                    for pair in scene.tapes.chunks(2) {
                        let text = pair
                            .iter()
                            .map(|t| format!("{}  {:.1}", t.name, t.cm))
                            .collect::<Vec<_>>()
                            .join("         ");
                        l.title(text);
                    }
                }
                _ => {
                    l.title("Front closure");
                    l.buttons(3, &cloth::CLOSURES, |i| Id::Choice(22, i, 2));
                    l.title("Edge binding & pockets");
                    l.bars(g, &[20, 21, 23]);
                    l.title("Accent dye");
                    l.chips(
                        10,
                        (0..SWATCHES.len()).map(|i| (Id::Swatch(17, i), String::new())),
                    );
                    l.bars(g, &[17, 18, 19]);
                }
            }
        }
        l.title(format!(
            "Fit preview    /    {} vertices    /    {:.1} ms",
            w.points(),
            w.ms
        ));
        l.buttons(
            4,
            &["Refit", "No swing", "Stretch", "Check fit"],
            Id::Tailor,
        );
        if w.inspect {
            l.title("Teal   0%      /      Red   20%+ edge stretch");
        }
        l.rows
    }
}
