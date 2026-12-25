// The furniture of the houses and the things people own, as models: tools/things.py packs them into library/things. This is the table of what there
// is; rooms.rs draws them, goods.rs turns those that can be carried into items.
use glam::Vec3;

const DIR: &str = "library/things";

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lod { pub point: i32, pub points: u32, pub first: u32, pub n: u32 }
#[derive(Clone, Debug)]
pub struct Model {
    pub id: String,
    pub name: &'static str,
    pub kind: String, // furniture, food, tool, weapon, medicine, clothes, house, book, material, bag
    pub size: Vec3,
    pub kg: f32,
    pub litres: f32, // an item: what it takes up; furniture: what goes in
    pub kcal: f32,
    pub solid: bool,
    pub opens: bool,
    pub handle: bool,
    pub grip: Option<(Vec3, Vec3, f32)>, // from the middle of its foot
    pub item: String, // the thing of goods.rs that looks like this
    pub slots: Vec<Vec3>, // where something can stand on it
    pub lods: [Lod; 2],
    pub high: f32, // hangs on a wall, its lower edge so far over the floor
    pub time: Option<&'static crate::times::Time>, // when it was in use
}
impl Model {
    // how many have it in that year of those who would, 0..1
    pub fn share(&self, year: u16) -> f32 {
        self.time.map_or_else(|| crate::times::share(&self.id, year), |t| t.share(year))
    }
    pub fn furniture(&self) -> bool {
        self.kind == "furniture"
    }
}
fn line(l: &str) -> Option<Model> {
    let f: Vec<&str> = l.split('|').collect();
    let n = |k: usize| -> Vec<f32> { f[k].split_whitespace().filter_map(|v| v.parse().ok()).collect() };
    if f.len() < 16 {
        return None;
    }
    let (size, grip, slots) = (n(3), n(11), n(13));
    let v = |s: &[f32]| Vec3::new(s[0], s[1], s[2]);
    let lod = |k: usize| { let l = n(k); (l.len() == 4).then(|| Lod { point: l[0] as i32, points: l[1] as u32, first: l[2] as u32, n: l[3] as u32 }) };
    Some(Model {
        id: f[0].into(),
        name: Box::leak(f[1].to_string().into_boxed_str()),
        // (what one can read is a kind of its own: it lies in bookcases)
        kind: if matches!(f[0], "book" | "newspaper" | "map_folded") { "book" } else { f[2] }.into(),
        size: if size.len() == 3 { v(&size) } else { return None },
        kg: f[4].parse().ok()?,
        litres: f[5].parse().ok()?,
        kcal: f[6].parse().ok()?,
        solid: f[7] == "1",
        opens: f[8] == "1",
        handle: f[10] == "1",
        grip: (grip.len() == 7).then(|| (v(&grip), v(&grip[3..]), grip[6])),
        item: f[12].into(),
        slots: slots.chunks_exact(3).map(v).collect(),
        lods: [lod(14)?, lod(15)?],
        high: f.get(16).and_then(|v| v.parse().ok()).unwrap_or(0.0),
        time: crate::times::find(f[0]),
    })
}
// all of them, in the order of their textures. Without the files the houses are empty
pub fn all() -> &'static [Model] {
    static ALL: std::sync::OnceLock<Vec<Model>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let table = match made() {
            Some(s) => s.table.clone(),
            None => std::fs::read_to_string(format!("{DIR}/things.txt")).unwrap_or_default(),
        };
        let l: Vec<Model> = table.lines().filter_map(line).collect();
        if l.is_empty() {
            eprintln!("no furniture and no items: {DIR}/things.txt is not there");
        }
        l
    })
}
pub fn find(id: &str) -> Option<usize> {
    all().iter().position(|t| t.id == id)
}
// the model of an item: by its name or by the one it stands for
pub fn of_item(name: &str) -> Option<usize> {
    all().iter().position(|t| !t.furniture() && (t.name.eq_ignore_ascii_case(name) || t.item.eq_ignore_ascii_case(name)))
}
pub fn file(name: &str) -> Option<Vec<u8>> {
    match made() {
        Some(s) => s.files.iter().find(|f| f.0 == name).map(|f| f.1.clone()),
        None => std::fs::read(format!("{DIR}/{name}")).ok(),
    }
}
// made-up models in place of library/things, for pictures without any asset file (look.rs). Before anything asks for them
pub struct StandIn {
    pub table: String,                      // as things.txt
    pub files: [(&'static str, Vec<u8>); 4], // mesh.bin and the three textures
}
fn made() -> Option<&'static StandIn> {
    // (tests have something to look at without the library as well)
    #[cfg(test)]
    if STAND_IN.get().is_none() && !std::path::Path::new(DIR).join("things.txt").exists() {
        stand_in(crate::look::stand_ins());
    }
    STAND_IN.get()
}
static STAND_IN: std::sync::OnceLock<StandIn> = std::sync::OnceLock::new();
pub fn stand_in(s: StandIn) {
    let _ = STAND_IN.set(s);
}
