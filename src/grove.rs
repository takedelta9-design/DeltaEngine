// Which trees stand in the part of the world the player is in: sixteen models (four bits of a tree's word) out of the library of species
// (library/trees), the kinds and ages that the life of the world has grown around here. Their files are linked into one folder in the
// form the loader of tree sets has always read, so nothing else has to know where they come from.
use super::*;

pub const NEEDLES: u32 = 1;
pub const EVERGREEN: u32 = 2;
pub const GRADED: u32 = 4; // leaf colours made for leaf_grade() in common.wgsl, not the true ones
pub const WORLD: u32 = 8; // a species of the library
pub const SHRUB: u32 = 16;
pub const DEAD: u32 = 32;
pub const FIRST: u32 = 64; // the youngest of its species
pub const FRUIT: u32 = 128; // it bears fruit: yards and orchards take it where the land round has it
const LIB: &str = "library/trees";
const CONIFERS: [&str; 11] = ["cypress", "dwarf_mountain_pine", "italian_cypress", "larch", "norway_spruce", "saguaro", "scots_pine", "stone_pine", "subalpine_fir", "swiss_stone_pine", "treefern"];

pub struct Grove {
    pub dir: String,
    pub kinds: Vec<usize>, // numbers of the species, as in world.json
}
static HERE: std::sync::OnceLock<Grove> = std::sync::OnceLock::new();

pub struct Species {
    pub text: String,
}
impl Species {
    pub fn read(name: &str) -> Species {
        Species { text: std::fs::read_to_string(format!("{LIB}/{name}/species.json")).unwrap_or_else(|e| panic!("{name}: {e}")) }
    }
    // the numbers behind a key, however deep the brackets go
    pub fn list(&self, key: &str) -> Vec<f32> {
        let Some((_, t)) = self.text.split_once(&format!("\"{key}\":")) else { return vec![] };
        let t = t.trim_start();
        let mut deep = 0;
        let end = t.find(|c| { match c { '[' => deep += 1, ']' => deep -= 1, _ => {} } deep == 0 && (c == ',' || c == '}' || c == ']') }).unwrap_or(t.len());
        t[..end].split(|c: char| c == ',' || c == '[' || c == ']' || c.is_whitespace()).filter_map(|x| x.parse().ok()).collect()
    }
    fn says(&self, what: &str) -> bool {
        self.text.contains(what)
    }
    fn variant(&self, k: usize) -> String {
        let b = self.text.split_once("\"variants\":").unwrap().1;
        let c = b.split('{').nth(k + 1).unwrap();
        c[..c.find('}').unwrap()].to_string()
    }
}
fn conifer(name: &str) -> bool {
    CONIFERS.contains(&name)
}
// how much of each species stands around a place, near ones counting most
fn around(at: [f32; 2]) -> Vec<f32> {
    let w = landmap::maps();
    let mut n = vec![0.0f32; w.trees.len()];
    let (cx, cz) = ((at[0] / 512.0).floor() as i32, (at[1] / 512.0).floor() as i32);
    for j in -36..=36i32 {
        for i in -36..=36i32 {
            let d = ((i * i + j * j) as f32).sqrt() * 0.512;
            let c = w.m[((cz + j).rem_euclid(landmap::M) * landmap::M + (cx + i).rem_euclid(landmap::M)) as usize];
            for (s, n) in n.iter_mut().enumerate() {
                *n += ((c[s >> 3] >> ((s & 7) * 4)) & 15) as f32 * (-d / 4.0).exp();
            }
        }
    }
    n
}
// radius of the trunk at breast height, from the bark (material 0) of the mesh
fn trunk(mesh: &[u8]) -> f32 {
    let nv = u32::from_le_bytes(mesh[0..4].try_into().unwrap()) as usize;
    let f = |v: usize, k: usize| f32::from_le_bytes(mesh[8 + v * 48 + k * 4..12 + v * 48 + k * 4].try_into().unwrap());
    let r: Vec<f32> = (0..nv).filter(|&v| mesh[8 + v * 48 + 47] == 0 && (0.3..1.8).contains(&f(v, 1))).map(|v| f(v, 0).hypot(f(v, 2))).filter(|r| *r < 2.6).collect();
    if r.is_empty() { 0.06 } else { let mut r = r; r.sort_by(f32::total_cmp); r[r.len() / 2].clamp(0.03, 2.0) }
}
// the place the trees are chosen for, before anything asks for them; from the middle of the world
static START: std::sync::OnceLock<[f32; 2]> = std::sync::OnceLock::new();
pub fn choose(at: [f32; 2]) {
    let _ = START.set(at);
}
pub fn here() -> &'static Grove {
    HERE.get_or_init(|| {
        let at: Vec<f32> = std::env::var("AT").unwrap_or_default().split(',').filter_map(|x| x.trim().parse().ok()).collect();
        let at = if at.len() == 2 { [at[0], at[1]] } else { START.get().copied().unwrap_or_default() };
        let names = &landmap::maps().trees;
        let mut share = around(at);
        // at sea, in the desert or on the ice: the trees of the nearest land that has any
        for k in 1..2000 {
            if share.iter().any(|s| *s > 0.0) {
                break;
            }
            let (r, an) = ((k as f32).sqrt() * 5000.0, k as f32 * 2.3999632);
            share = around([at[0] + r * an.cos(), at[1] + r * an.sin()]);
        }
        let mut order: Vec<usize> = (0..names.len()).collect();
        order.sort_by(|a, b| share[*b].total_cmp(&share[*a]));
        order.retain(|s| share[*s] > 0.0);
        order.truncate(7);
        // ages: young, grown, old for the commonest; young and grown for the others
        let mut slots: Vec<(usize, usize)> = vec![];
        let mut left = VARIANTS - order.len() * 2;
        for (k, s) in order.iter().enumerate() {
            let extra = if k + 1 == order.len() { left.min(3) } else { left.min(1) };
            left -= extra;
            let ages: &[usize] = match extra { 0 => &[1, 2], 1 => &[1, 2, 4], 2 => &[0, 1, 2, 4], _ => &[0, 1, 2, 3, 4] };
            slots.extend(ages.iter().map(|a| (*s, *a)));
        }
        while slots.len() < VARIANTS {
            slots.push(*slots.last().expect("nothing grows here"));
        }
        let dir = format!("out/grove_{}", slots.iter().map(|(s, a)| format!("{:02}{a}", s)).collect::<String>().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) & 0xffffffff);
        let mut kinds: Vec<usize> = vec![];
        let mut vars: Vec<String> = vec![];
        let mut tints: Vec<String> = vec![];
        std::fs::create_dir_all(&dir).unwrap();
        // the same bytes under a second name: costs no room on the disk
        let link = |from: String, to: String| {
            let (a, b) = (std::fs::metadata(&from).unwrap_or_else(|e| panic!("{from}: {e}")), std::fs::metadata(&to));
            if b.map_or(true, |b| b.len() != a.len() || b.modified().ok() != a.modified().ok()) {
                let _ = std::fs::remove_file(&to);
                if std::fs::hard_link(&from, &to).is_err() {
                    std::fs::copy(&from, &to).unwrap();
                }
            }
        };
        for (v, (s, age)) in slots.iter().enumerate() {
            let (name, sp) = (&names[*s], Species::read(&names[*s]));
            let first = !kinds.contains(s);
            if first {
                let m = kinds.len();
                for (a, b) in [("bark_albedo", "bark#_albedo"), ("bark_normal", "bark#_normal"), ("leaf", "leaf#"), ("leaf_n", "leaf#_n")] {
                    link(format!("{LIB}/{name}/{a}.rgba"), format!("{dir}/{}.rgba", b.replace('#', &m.to_string())));
                }
                if std::path::Path::new(&format!("{LIB}/{name}/bare.rgba")).exists() {
                    link(format!("{LIB}/{name}/bare.rgba"), format!("{dir}/bare{m}.rgba"));
                }
                kinds.push(*s);
                let t = sp.list("bark_tint");
                tints.push(if t.len() == 3 { format!("[{},{},{}]", t[0], t[1], t[2]) } else { "[1,1,1]".into() });
            }
            for f in ["mesh.bin", "albedo.rgba", "ndm.rgba"] {
                link(format!("{LIB}/{name}/v{age}_{f}"), format!("{dir}/v{v}_{f}"));
            }
            let m = kinds.iter().position(|k| k == s).unwrap();
            let evergreen = sp.says("\"evergreen\":true");
            let graded = sp.says("\"climate\":\"mild\"");
            let flag = WORLD | if conifer(name) { NEEDLES } else { 0 } | if evergreen { EVERGREEN } else { 0 } | if graded { GRADED } else { 0 } | if first { FIRST } else { 0 } | if name == "cherry" { FRUIT } else { 0 };
            let one = |k: &str| sp.list(k).first().copied().unwrap_or(0.0);
            let autumn = sp.list("autumn");
            let mut c = [0.0f32; 3];
            for (i, x) in autumn.iter().enumerate() {
                c[i % 3] += x / (autumn.len() / 3).max(1) as f32;
            }
            let r = trunk(&std::fs::read(format!("{dir}/v{v}_mesh.bin")).unwrap());
            vars.push(format!("{{\"species\":\"{name}\",\"mat\":{m},\"code\":{},\"flags\":{flag},\"trunk\":{r:.3},\"fall\":[{:.4},{:.4},{:.4},{},{}],{}}}", 100 + s, c[0], c[1], c[2], one("leaf_out"), one("leaf_fall"), sp.variant(*age)));
        }
        std::fs::write(format!("{dir}/meta.json"), format!("{{\"variants\":[{}],\"materials\":[{}],\"bark_tint\":[{}]}}", vars.join(","), kinds.iter().map(|k| format!("\"{}\"", names[*k])).collect::<Vec<_>>().join(","), tints.join(","))).unwrap();
        println!("trees around {:.0} {:.0}: {}", at[0], at[1], slots.iter().map(|(s, a)| format!("{} {a}", names[*s])).collect::<Vec<_>>().join(", "));
        Grove { dir, kinds }
    })
}
// What the life of the world says about species that are not among the sixteen goes to their nearest relative here, so that no wood is
// missing: needles to needles, leaves to leaves, the one most at home in the same warmth.
pub fn stand_ins(m: &[[u32; 4]]) -> Vec<[u32; 4]> {
    let g = here();
    let names = &landmap::maps().trees;
    let warm: Vec<f32> = names.iter().map(|n| { let t = Species::read(n).list("temp"); if t.len() == 4 { (t[1] + t[2]) * 0.5 } else { 10.0 } }).collect();
    let to: Vec<usize> = (0..names.len())
        .map(|s| if g.kinds.contains(&s) { s } else { *g.kinds.iter().min_by(|a, b| { let far = |k: usize| (warm[k] - warm[s]).abs() + if conifer(&names[k]) != conifer(&names[s]) { 12.0 } else { 0.0 }; far(**a).total_cmp(&far(**b)) }).unwrap() })
        .collect();
    let mut out = m.to_vec();
    for c in out[..(landmap::M * landmap::M) as usize].iter_mut() {
        let mut n = [0u32; 32];
        for s in 0..names.len() {
            n[to[s]] += (c[s >> 3] >> ((s & 7) * 4)) & 15;
        }
        *c = [0; 4];
        for (s, n) in n.iter().enumerate() {
            c[s >> 3] |= (*n).min(15) << ((s & 7) * 4);
        }
    }
    out
}

// ---- trees somebody planted: in a yard, an orchard, a square. They are trees of the forest like any other (its models, shadows, seasons, trunks
// to bump into): each takes the slot of the 6 m cell it stands in (gen.wgsl), where the forest grows none close to houses. One tree to a cell
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Planted {
    pub at: glam::DVec2, // from the middle of the world
    pub high: f32,       // as tall as wished: the youngest models of the set come nearest to it
    pub seed: u32,
}
#[derive(Clone, Copy)]
pub enum From {
    Yards,
    Fields,
}
static PLANTED: std::sync::Mutex<[Vec<Planted>; 2]> = std::sync::Mutex::new([Vec::new(), Vec::new()]);
static TOLD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
// a new list from one of them replaces its last one. Call when the set changes, not every frame
pub fn plant(from: From, list: Vec<Planted>) {
    PLANTED.lock().unwrap()[from as usize] = list;
    TOLD.fetch_add(1, std::sync::atomic::Ordering::Release);
}
pub fn told() -> u32 {
    TOLD.load(std::sync::atomic::Ordering::Acquire)
}
// of the sixteen models those that can stand in a garden: broad leaves, no bushes and nothing dead, the two youngest. vfx: as Globals has them
fn garden(vfx: &[[f32; 4]; 16]) -> Vec<usize> {
    let mut l: Vec<usize> = (0..16).filter(|k| vfx[*k][2] > 0.0 && vfx[*k][1] as u32 & (SHRUB | DEAD | NEEDLES) == 0).collect();
    if l.is_empty() {
        l = (0..16).filter(|k| vfx[*k][1] as u32 & (SHRUB | DEAD) == 0).collect();
    }
    // fruit trees before others
    if l.iter().any(|k| vfx[*k][1] as u32 & FRUIT != 0) {
        l.retain(|k| vfx[*k][1] as u32 & FRUIT != 0);
    }
    l.sort_by(|a, b| vfx[*a][2].total_cmp(&vfx[*b][2]));
    l.truncate(2);
    l
}
// what gen.wgsl would have written for each of them: the slot, then place, height of its foot and the word that says which tree
// Only those near the middle of the forest's window (mid): the slots are a torus, and one from far off would take the slot of one here
pub const SOWN: f32 = 4000.0;
pub fn slots(vfx: &[[f32; 4]; 16], grid: u32, cell: f32, mid: [f32; 2]) -> Vec<(u32, [u32; 4])> {
    let kinds = garden(vfx);
    if kinds.is_empty() {
        return vec![];
    }
    let n = grid as i64;
    PLANTED.lock().unwrap().iter().flatten().filter(|p| (p.at.x as f32 - mid[0]).abs() < SOWN && (p.at.y as f32 - mid[1]).abs() < SOWN).map(|p| {
        let (x, z) = (p.at.x as f32, p.at.y as f32);
        let slot = ((z / cell).floor() as i64).rem_euclid(n) * n + ((x / cell).floor() as i64).rem_euclid(n);
        let h = worldsim::grid::hash(p.seed ^ 0x7ee5);
        let v = kinds[h as usize % kinds.len()];
        // (a model is drawn at 0.40 to 1.55 of its height)
        let code = (((p.high / vfx[v][2].max(1.0)).clamp(0.40, 1.55) - 0.40) / 1.15 * 127.0) as u32;
        let word = v as u32 | code << 4 | ((h >> 8) & 4095) << 11 | ((h >> 20) & 511) << 23;
        let y = crate::world::land_abs(p.at.x, p.at.y).0 - 0.1;
        (slot as u32, [x.to_bits(), y.to_bits(), z.to_bits(), word])
    }).collect()
}
#[cfg(test)]
mod planted_tests {
    use super::*;
    // the youngest broad-leaved models are taken, at the size asked for where the model allows it
    #[test]
    fn gardens_get_young_broadleaves() {
        let mut vfx = [[0.0f32; 4]; 16];
        vfx[0] = [0.3, 0.0, 20.0, 0.0];
        vfx[1] = [0.3, NEEDLES as f32, 4.0, 0.0];
        vfx[2] = [0.3, SHRUB as f32, 2.0, 0.0];
        vfx[3] = [0.2, 0.0, 8.0, 0.0];
        vfx[4] = [0.2, 0.0, 6.0, 0.0];
        assert_eq!(garden(&vfx), [4, 3]);
        // where the land round has a fruit tree, that one, young or not
        vfx[5] = [0.3, FRUIT as f32, 12.0, 0.0];
        assert_eq!(garden(&vfx), [5]);
    }
}
