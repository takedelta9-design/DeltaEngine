// What the ground costs at the place one stands: leaves out one thing after the other for a second and writes down what the card needed.
// Debug, page Timing. The table goes to out/ground_parts.txt.
use super::params::Params;

const SETTLE: f32 = 1.4; // seconds until a change has gone through (the land is baked again, the picture gathered)
const LOOK: f32 = 1.0;
// its name, how the ground is drawn (Renderer::how_ground), what is turned off
type Try = (&'static str, f32, &'static [(&'static str, f32)]);
const TRIES: [Try; 12] = [
    ("as it is", 0.0, &[]),
    ("one program for all", 1.0, &[]),
    ("and flat tiles", 2.0, &[]),
    ("no relief", 0.0, &[("spom", 0.0)]),
    ("no shadows", 0.0, &[("shadow_strength", 0.0)]),
    ("no cloud shadow", 0.0, &[("cloud_shadow", 0.0)]),
    ("no contact ao", 0.0, &[("contact_ao", 0.0)]),
    ("no bounced light", 0.0, &[("rt_gi", 0.0)]),
    ("no fine ground", 0.0, &[("ground_detail", 0.0)]),
    ("no grass", 0.0, &[("grass_density", 0.0)]),
    ("no stones, sticks", 0.0, &[("debris", 0.0)]),
    ("as it is again", 0.0, &[]),
];
pub struct Measure {
    at: usize,
    age: f32,
    was: Params,
    rows: Vec<Vec<(&'static str, f64)>>, // ms of each part, for each try
    begun: bool,
}
impl Measure {
    pub fn new(p: &Params) -> Measure {
        Measure { at: 0, age: 0.0, was: p.clone(), rows: vec![], begun: false }
    }
    pub fn says(&self) -> String {
        let i = self.at.min(TRIES.len() - 1);
        format!("Measuring the ground, {} of {}: {}. Stand still; Esc stops.", i + 1, TRIES.len(), TRIES[i].0)
    }
    // the sliders as they were before
    pub fn was(&self) -> Params {
        self.was.clone()
    }
    // one frame on: what to draw with, and how to draw the ground. None: that was all
    pub fn step(&mut self, prof: &super::prof::Prof, dt: f32) -> Option<(Params, f32)> {
        self.age += dt;
        if self.age > SETTLE && !self.begun {
            self.begun = true;
            *prof.live.borrow_mut() = Default::default();
        }
        if self.age > SETTLE + LOOK {
            self.rows.push(prof.live.borrow().parts.iter().map(|x| (x.name, x.sum / x.n.max(1) as f64)).collect());
            (self.at, self.age, self.begun) = (self.at + 1, 0.0, false);
        }
        let t = TRIES.get(self.at)?;
        let mut p = self.was.clone();
        for (k, v) in t.2 {
            p.set(k, *v);
        }
        Some((p, t.1))
    }
    pub fn table(&self, head: &str) -> String {
        use std::fmt::Write;
        let mut names: Vec<(&str, f64)> = vec![];
        for (n, ms) in self.rows.iter().flatten() {
            match names.iter_mut().find(|x| x.0 == *n) {
                Some(x) => x.1 = x.1.max(*ms),
                None => names.push((n, *ms)),
            }
        }
        names.sort_by(|a, b| (b.0 == "ground").cmp(&(a.0 == "ground")).then(b.1.total_cmp(&a.1)));
        let mut s = format!("{head}\nms of the graphics card for each part of a picture, with one thing left out at a time\n\n{:<24}", "");
        for t in &TRIES[..self.rows.len()] {
            let _ = write!(s, "{:>21}", t.0);
        }
        for (n, _) in &names {
            let _ = write!(s, "\n{n:<24}");
            for r in &self.rows {
                let v = r.iter().find(|x| x.0 == *n).map_or("-".to_string(), |x| format!("{:.2}", x.1));
                let _ = write!(s, "{v:>21}");
            }
        }
        let _ = write!(s, "\n{:<24}", "all of it");
        for r in &self.rows {
            let _ = write!(s, "{:>21.2}", r.iter().map(|x| x.1).sum::<f64>());
        }
        s + "\n"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn measure_names() {
        for (k, _) in TRIES.iter().flat_map(|t| t.2) {
            assert!(crate::params::index(k).is_some(), "there is no slider {k}");
        }
        let m = Measure { at: 2, age: 0.0, was: Params::default(), rows: vec![vec![("trees", 3.0), ("ground", 2.0)], vec![("ground", 4.0)]], begun: false };
        let t = m.table("here");
        println!("{t}");
        assert!(t.find("\nground").unwrap() < t.find("\ntrees").unwrap() && t.contains("5.00"));
    }
}
