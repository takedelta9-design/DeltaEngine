// people.html: a whole world to look through in a browser, on the PC and on a phone (../people.html is the app itself). What it needs is
// packed so small that a phone can load it: columns of numbers, each as the difference to the one before where that helps, the four bytes of all numbers
// one after the other, and deflate over everything.
//   4 bytes  how long the words are, then the words as JSON: names, texts, and `cols`: [name, how many, 1 if differences] in the order they come
//   then the columns, and at the end the map as look::pack leaves it
use super::*;
use std::io::Write;

const MAP: usize = 1024 * 1024 / 2;
struct Pack { cols: Vec<(&'static str, usize, bool)>, bytes: Vec<u8> }
impl Pack {
    fn put(&mut self, name: &'static str, v: Vec<u32>) {
        let mut last = 0u32;
        // small steps up and down both become small numbers
        let steps: Vec<u32> = v.iter().map(|x| { let d = x.wrapping_sub(last) as i32; last = *x; (d << 1 ^ d >> 31) as u32 }).collect();
        let (a, b) = (planes(&v), planes(&steps));
        let less = squeeze(&b, 1).len() < squeeze(&a, 1).len();
        self.cols.push((name, v.len(), less));
        self.bytes.extend(if less { b } else { a });
    }
}
fn planes(v: &[u32]) -> Vec<u8> {
    (0..4).flat_map(|k| v.iter().map(move |x| (x >> (k * 8)) as u8)).collect()
}
fn squeeze(b: &[u8], level: u32) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::new(level));
    z.write_all(b).and_then(|_| z.finish()).unwrap_or_default()
}
// the page for a world that is there already
pub fn again(dir: &Path, apart: Option<&Path>) -> std::io::Result<()> {
    let b = Book::read(dir).ok_or_else(|| std::io::Error::other("no people.bin there that can be read"))?;
    let map = found(&dir.join("making_people.bin"));
    write(&b, &map, dir)?;
    // for a phone, over the net: a small page, and the world in a file beside it
    if let Some(to) = apart {
        std::fs::create_dir_all(to)?;
        let world = pack(&b, &map);
        let page = include_str!("../people.html").replace("{{SEED}}", &b.seed.to_string()).replace("{{DATA}}", "").replace("data-from=", &format!("data-size=\"{}\" data-from=", world.len()));
        std::fs::write(to.join("index.html"), page)?;
        std::fs::write(to.join("world.bin"), world)?;
    }
    Ok(())
}
// the land as it was found, before there was a town on it: the first picture for the loading screen
pub fn found(film: &Path) -> Vec<u8> {
    let film = std::fs::read(film).unwrap_or_default();
    film.get(crate::look::WORDS..crate::look::WORDS + MAP).map_or(vec![], |m| m.to_vec())
}
pub fn write(b: &Book, map: &[u8], dir: &Path) -> std::io::Result<()> {
    let page = include_str!("../people.html").replace("{{SEED}}", &b.seed.to_string());
    let page = page.replace("{{DATA}}", &crate::people::base64(&pack(b, map)));
    std::fs::write(dir.join("people.html"), page)
}
pub fn pack(b: &Book, map: &[u8]) -> Vec<u8> {
    let mut o = Pack { cols: vec![], bytes: vec![] };
    let mut some = |names: &[&'static str], at: usize, n: usize| names.iter().enumerate().filter(|x| !x.1.is_empty()).for_each(|(i, w)| o.put(w, b.d[at + i * n..at + (i + 1) * n].to_vec()));
    some(&["pname", "born", "died", "mother", "father", "", "phome", "pfrom", "flags", "traits", ""], b.at.person, b.people);
    some(&["hplace", "hfrom", "hto", "hxy", "", "hown", "", "", "hempty"], b.at.home, b.homes);
    some(&["", "ghome", "gto", ""], b.at.deal, b.deals);
    some(&["eday", "ekind", "eplace", "ea", "eb"], b.at.event, b.events);
    some(&["fkind", "fsize", "fplace", "ffrom", "fto", "fowner", "ffounder", "fxy", ""], b.at.firm, b.firms);
    some(&["jwho", "jfirm", "jfrom", "jto"], b.at.job, b.jobs);
    some(&["cwho", "cby", "cday", "cmore"], b.at.case, b.cases);
    // what is worth how much, in whole crowns; and what happened to houses: the day, and how much and what in one number
    let crowns = |x: u32| (f32::from_bits(x) * book::CROWNS).round() as u32;
    let col = |at: usize, n: usize, k: usize| b.d[at + k * n..at + (k + 1) * n].iter().copied();
    o.put("hrent", col(b.at.home, b.homes, 6).map(crowns).collect());
    o.put("hworth", col(b.at.home, b.homes, 7).map(crowns).collect());
    o.put("gday", col(b.at.deal, b.deals, 0).map(|x| x & 0xff_ffff).collect());
    o.put("gwhat", col(b.at.deal, b.deals, 0).zip(col(b.at.deal, b.deals, 3)).map(|(d, p)| d >> 24 | crowns(p) << 4).collect());
    // one row for every place, year after year: how many lived there
    let many = b.places.len();
    o.put("pops", (0..many).flat_map(|p| (1..=b.years).map(move |y| b.pop(y, p as u32))).collect());
    let mut words = serde_json::from_str::<serde_json::Value>(&b.names()).unwrap_or_default();
    let job: Vec<u32> = words["job"].as_array().map(|l| l.iter().map(|x| x.as_u64().unwrap_or(0) as u32).collect()).unwrap_or_default();
    o.put("jtitle", job);
    words["job"] = serde_json::Value::Null;
    if let Some(l) = &b.past {
        let t = &l.told;
        let col = |f: &dyn Fn(&past::Told) -> u32| t.iter().map(f).collect::<Vec<u32>>();
        o.put("tday", col(&|t| t.day as u32));
        o.put("twho", col(&|t| t.who));
        o.put("tby", col(&|t| t.by));
        o.put("tand", col(&|t| t.and));
        o.put("ttext", col(&|t| t.text));
        o.put("tplace", col(&|t| t.place));
        // how far back what was behind it stands; 0: nothing was
        o.put("tback", t.iter().enumerate().map(|(i, t)| if t.because == NONE { 0 } else { i as u32 - t.because }).collect());
        o.put("tcard", col(&|t| t.card));
        o.put("kwho", l.kept.iter().map(|k| k.who).collect());
        o.put("kfeel", l.kept.iter().map(|k| k.feel as u32).collect());
        o.put("kby", l.kept.iter().map(|k| (k.by * 1000.0).round() as u32).collect());
        o.put("kday", l.kept.iter().map(|k| k.day as u32).collect());
        o.put("kwhat", l.kept.iter().map(|k| k.what).collect());
        // whoever has only begun with something is no page to read
        let can: Vec<&past::Can> = l.skills.iter().filter(|c| c.much > 0.1).collect();
        o.put("swho", can.iter().map(|c| c.who).collect());
        o.put("scard", can.iter().map(|c| c.card).collect());
        o.put("smuch", can.iter().map(|c| (c.much * 100.0).ceil() as u32 | (c.years.round().max(1.0) as u32) << 8).collect());
        let mut how: Vec<(u32, u32)> = l.how.iter().map(|h| (*h.0, *h.1)).collect();
        how.sort();
        o.put("dwho", how.iter().map(|h| h.0).collect());
        o.put("dhow", how.iter().map(|h| h.1).collect());
        o.put("stories", b.best(l, 3000));
        o.put("full", b.fullest(l, 600));
        words["texts"] = serde_json::json!(l.texts);
        words["cards"] = serde_json::json!(l.cards);
        words["fades"] = serde_json::json!(crate::people::lives::FADES);
    }
    let v: serde_json::Value = serde_json::from_slice(&b.d[16..16 + b.d[9] as usize / 4].iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap_or_default();
    for k in ["folks", "places", "news", "counts", "strains", "view"] {
        words[k] = v[k].clone();
    }
    words["years"] = b.years.into();
    words["first"] = FIRST.into();
    words["map"] = map.len().into();
    words["cols"] = serde_json::json!(o.cols);
    let w = words.to_string().into_bytes();
    let mut all = (w.len() as u32).to_le_bytes().to_vec();
    all.extend(w);
    all.extend(o.bytes);
    all.extend(map);
    squeeze(&all, 7)
}
impl Book {
    // where chains end that are worth reading, the best first. No two of the same pattern, and few that end or begin alike
    fn best(&self, l: &past::Past, most: usize) -> Vec<u32> {
        let mut felt = vec![0.0f32; l.told.len()];
        l.kept.iter().for_each(|k| { let f = &mut felt[k.what as usize]; *f = f.max(k.by) });
        let mut found: Vec<(f32, u32, Vec<u32>)> = (0..l.told.len() as u32).filter(|h| l.told[*h as usize].because != NONE && l.after.of(*h).is_empty() && l.told[*h as usize].who != NONE).filter_map(|h| {
            let mut c = vec![h];
            while l.told[c[c.len() - 1] as usize].because != NONE {
                c.push(l.told[c[c.len() - 1] as usize].because);
            }
            let t = |k: &u32| &l.told[*k as usize];
            let many = |f: &dyn Fn(&u32) -> u32| c.iter().map(f).collect::<HashSet<u32>>().len() as f32;
            let years = (t(&c[0]).day - t(&c[c.len() - 1]).day) as f32 / YEAR as f32;
            let score = (c.len() as f32).min(9.0) + many(&|k| t(k).who) * 1.2 + many(&|k| t(k).card) * 1.2 + years.min(20.0) * 0.3 + felt[h as usize] * 5.0;
            (c.len() > 2).then(|| (score, h, c.iter().map(|k| t(k).text).collect()))
        }).collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let (mut seen, mut ends, mut roots) = (HashSet::new(), HashMap::<u32, usize>::new(), HashMap::<u32, usize>::new());
        let mut o = vec![];
        for f in &found {
            let (e, r) = (ends.entry(f.2[0]).or_default(), roots.entry(f.2[f.2.len() - 1]).or_default());
            if o.len() < most && *e < 12 && *r < 60 && seen.insert(&f.2) {
                (*e, *r) = (*e + 1, *r + 1);
                o.push(f.1);
            }
        }
        o
    }
    // whose life had the most in it
    fn fullest(&self, l: &past::Past, most: usize) -> Vec<u32> {
        let mut found: Vec<(f32, u32)> = (0..self.people as u32).filter(|p| self.age(*p, if self.alive(*p) { self.today } else { self.died(*p) }) > 24).map(|p| {
            let kept: Vec<&past::Kept> = l.keeps.of(p).iter().map(|k| &l.kept[*k as usize]).collect();
            let feelings = kept.iter().map(|k| k.feel).collect::<HashSet<_>>().len() as f32;
            let why = kept.iter().map(|k| l.told[k.what as usize].text).collect::<HashSet<_>>().len() as f32;
            let jobs = self.worked.of(p).iter().map(|k| self.spell(*k)).map(|j| (j.firm, j.boss)).collect::<HashSet<_>>();
            let led = jobs.iter().any(|j| j.1) as u32 as f32;
            (kept.iter().map(|k| k.by).sum::<f32>() + feelings * 0.9 + why.min(10.0) * 0.35 + (jobs.len() as f32).min(5.0) * 0.4 + led + self.kids.of(p).len().min(6) as f32 * 0.2 + l.how.contains_key(&p) as u32 as f32, p)
        }).collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut from: HashMap<u32, usize> = HashMap::new();
        found.into_iter().filter(|f| { let n = from.entry(self.house(self.home(f.1)).place).or_default(); *n += 1; *n <= most / 25 }).take(most).map(|f| f.1).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // what the page does with a column
    fn back(b: &[u8], n: usize, less: bool) -> Vec<u32> {
        let mut last = 0u32;
        (0..n).map(|i| {
            let x = (0..4).fold(0, |a, k| a | (b[k * n + i] as u32) << (k * 8));
            last = if less { last.wrapping_add(x >> 1 ^ (x & 1).wrapping_neg()) } else { x };
            last
        }).collect()
    }
    #[test]
    fn every_column_comes_back() {
        let cols: [Vec<u32>; 4] = [(0..5000).map(|x| x * 3).collect(), vec![NONE, 0, NONE, 7, 1 << 31, 5, NONE - 1], vec![], (0..5000u32).map(|x| x.wrapping_mul(2654435761)).collect()];
        for v in cols {
            assert_eq!(back(&planes(&v), v.len(), false), v);
            let mut p = Pack { cols: vec![], bytes: vec![] };
            p.put("x", v.clone());
            assert_eq!(back(&p.bytes, v.len(), p.cols[0].2), v);
        }
    }
}
