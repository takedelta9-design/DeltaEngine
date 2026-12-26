// `treeworld look`: small fixed scenes drawn without any asset file, with the game's own shaders and its own last pass, on a software Vulkan driver
// (Linux: Mesa lavapipe, package mesa-vulkan-drivers; Windows: the one of the system). What a change does to a look is judged on these pictures.
//   treeworld look <scene>_<view>_<hour> <out.png>     e.g. street_eye_13
//   treeworld look all <folder>                        every picture there is (--only <text>: those whose name has it)
//   treeworld look compare <a> <b> [out]               two pictures (or two folders of them) side by side, a on the left
// scenes: street, trades, square, interior, people, works (a street that is being built), graves, wedding, city (the sample of worldsim/src/city.rs, with views of its own:
// CITY; interior: a home, with everything there is or as in that year; its kitchen has a view of its own). views: above (the camera the game is played with), wide (the same angle, far enough back for the
// whole scene), eye. hours: 8, 13, 19, 23.
//
// Real: build.wgsl, homes.wgsl, rooms.wgsl, the ground of ground.wgsl (with `built`, so the streets), the sky, the sun's shadow maps, ssao, bloom, post.wgsl,
// the light of the hour. Not real: the ground materials and the furniture are made up here, the people are featureless figures in the colours of
// the real clothes, and there are no grass blades (their haze is drawn), trees, clouds, mist, water or rays.
use super::*;
use crate::houses;
use crate::lamps;
use crate::yards;
use crate::things;
use glam::{DVec2, Vec2};
use worldsim::people::trades;

const W: u32 = 1280;
const H: u32 = 720;
const HOURS: [u32; 4] = [8, 13, 19, 23];
// the day and the warmth the small life is drawn for (the land of these pictures has the season of day 165)
const LOOK_DAY: f32 = 280.0;
const LOOK_WARMTH: f32 = 10.0;
// (cityNNNN: a town of that year; plan: the city.bin in the folder after --city)
const SCENES: [&str; 20] = ["street", "trades", "square", "interior", "interior1800", "interior1890", "interior2026", "people", "country", "marks", "bridge", "works", "graves", "wedding", "city", "city1800", "city1890", "city1900", "city1960", "plan"];
const VIEWS: [&str; 3] = ["above", "wide", "eye"];
// the views of the city: from where, how high, what it looks at and how high that is, from its middle; how wide the picture is, in degrees
const CITY: [(&str, (f32, f32), f32, (f32, f32), f32, f32); 5] = [
    ("corner", (9.2, -24.0), 1.65, (-9.0, -62.0), 2.4, 62.0),
    ("avenue", (9.4, 31.0), 1.7, (-2.0, -40.0), 2.8, 60.0),
    ("above", (64.0, 40.0), 62.0, (-26.0, -46.0), 0.0, 50.0),
    ("kerb", (-38.0, -44.4), 1.5, (-58.0, -40.4), 0.5, 60.0),
    ("park", (-14.0, 30.0), 1.65, (-60.0, -4.0), 1.0, 60.0),
];
fn views(scene: &str) -> Vec<&'static str> {
    match scene {
        "city" => CITY.iter().map(|c| c.0).collect(),
        s if s == "plan" || s.starts_with("city") => [&plans::SPOTS[..], &GOODS[..], &houses::ROOMS[..]].concat(),
        s if s.starts_with("interior") => [&VIEWS[..], &["kitchen"]].concat(),
        _ => VIEWS.to_vec(),
    }
}
const GOODS: [&str; 2] = ["goods", "counter"]; // in the shop nearest to the one of `shop`: as somebody in it sees it, and as the player sees it from above
const LAND: f32 = 40.0; // metres over the sea, everywhere
const MID: Vec2 = Vec2::new(1000.0, 1000.0); // where the scenes stand

pub fn run(a: &[String]) {
    match a.first().map(String::as_str) {
        Some("compare") if a.len() >= 3 => compare(&a[1], &a[2], a.get(3).map(String::as_str)),
        Some("all") if a.len() >= 2 => all(&a[1], a.iter().position(|x| x == "--only").and_then(|i| a.get(i + 1)).map(String::as_str)),
        Some(name) if a.len() >= 2 => match parse(name) {
            Some((s, v, h)) => { let after = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1)).map(String::as_str); draw(s, v, h, &a[1], after("--city"), after("--land")) }
            None => usage(),
        },
        _ => usage(),
    }
}
fn usage() {
    eprintln!("treeworld look <scene>_<view>_<hour> <out.png> | look all <folder> [--only <text>] | look compare <a> <b> [out] | look plan_<view>_<hour> <out.png> --city <folder> [--land <folder of its world>]\n  scenes: {}\n  views: {}; of the city: {}; of towns of other years: {}\n  hours: {HOURS:?}", SCENES.join(", "), VIEWS.join(", "), views("city").join(", "), plans::SPOTS.join(", "));
    std::process::exit(2);
}
fn parse(name: &str) -> Option<(&'static str, &'static str, u32)> {
    let mut p = name.split('_');
    let (s, v, h): (&str, &str, u32) = (p.next()?, p.next()?, p.next()?.parse().ok()?);
    Some((*SCENES.iter().find(|x| **x == s)?, views(s).into_iter().find(|x| *x == v)?, *HOURS.iter().find(|x| **x == h)?))
}
// each picture in a process of its own: a town is read once
fn all(out: &str, only: Option<&str>) {
    std::fs::create_dir_all(out).unwrap();
    let exe = std::env::current_exe().unwrap();
    let names = SCENES.iter().filter(|s| **s != "plan").flat_map(|s| views(s).into_iter().flat_map(move |v| HOURS.iter().map(move |h| format!("{s}_{v}_{h:02}"))));
    let mut failed = vec![];
    for n in names.filter(|n| only.is_none_or(|o| n.contains(o))) {
        let t = Instant::now();
        let ok = std::process::Command::new(&exe).args(["look", &n, &format!("{out}/{n}.png")]).status().is_ok_and(|s| s.success());
        println!("{n}: {:.0} s{}", t.elapsed().as_secs_f32(), if ok { "" } else { " FAILED" });
        if !ok {
            failed.push(n);
        }
    }
    if !failed.is_empty() {
        eprintln!("failed: {}", failed.join(", "));
        std::process::exit(1);
    }
}
fn read_png(path: &str) -> (Vec<u8>, u32, u32) {
    let d = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap_or_else(|e| panic!("{path}: {e}"))));
    let mut r = d.read_info().unwrap();
    let mut b = vec![0; r.output_buffer_size().unwrap()];
    let i = r.next_frame(&mut b).unwrap();
    assert!(i.color_type == png::ColorType::Rgba && i.bit_depth == png::BitDepth::Eight, "{path}: not a picture of `look`");
    b.truncate(i.buffer_size());
    (b, i.width, i.height)
}
fn side_by_side(a: &str, b: &str, out: &str) {
    let ((pa, wa, ha), (pb, wb, hb)) = (read_png(a), read_png(b));
    const GAP: u32 = 12;
    let (w, h) = (wa + GAP + wb, ha.max(hb));
    let mut o = vec![255u8; (w * h * 4) as usize];
    for (p, pw, ph, x) in [(&pa, wa, ha, 0), (&pb, wb, hb, wa + GAP)] {
        for y in 0..ph {
            let to = ((y * w + x) * 4) as usize;
            o[to..to + (pw * 4) as usize].copy_from_slice(&p[(y * pw * 4) as usize..((y + 1) * pw * 4) as usize]);
        }
    }
    studio::write_png(out, &o, w, h);
}
fn compare(a: &str, b: &str, out: Option<&str>) {
    if !std::path::Path::new(a).is_dir() {
        return side_by_side(a, b, out.unwrap_or("compare.png"));
    }
    let out = out.unwrap_or("compare");
    std::fs::create_dir_all(out).unwrap();
    let mut names: Vec<_> = std::fs::read_dir(a).unwrap().filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| n.ends_with(".png") && std::path::Path::new(b).join(n).exists()).collect();
    names.sort();
    for n in &names {
        side_by_side(&format!("{a}/{n}"), &format!("{b}/{n}"), &format!("{out}/{n}"));
    }
    println!("{} pairs in {out}", names.len());
}

// ---------------------------------------------------------------- the scenes
struct Figure {
    at: Vec2,
    way: f32,
    male: bool,
    seed: u32,
}
struct Stage {
    buildings: Vec<towns::Made1>,
    streets: Vec<(Vec2, Vec2)>,
    bridges: Vec<(Vec2, Vec2)>,
    figures: Vec<Figure>,
    focus: Vec2,              // where "she" is: what the camera above looks at, and round whom houses have rooms
    wide: f32,                // how far back the wide view is
    eye: (Vec2, f32, Vec2),   // from, height over the ground, towards (at 1.5 m)
}
// half as long and deep, as worldsim/src/people/build.rs gives them (metres)
const HOMES: [(f32, f32); 6] = [(3.2, 2.9), (4.0, 3.1), (4.6, 3.3), (3.6, 3.0), (5.2, 3.6), (4.3, 3.2)];
fn home(at: Vec2, way: f32, half: (f32, f32), seed: u32) -> towns::Made1 {
    towns::Made1 { at, way, half: Vec2::new(half.0, half.1), trade: None, most: 0, seed }
}
fn firm(at: Vec2, way: f32, half: (f32, f32), kind: usize, most: u32, seed: u32) -> towns::Made1 {
    towns::Made1 { at, way, half: Vec2::new(half.0, half.1), trade: Some(kind), most, seed }
}
// a house beside a street along x: north of it (+z) its front looks south, south of it north
fn beside(x: f32, z: f32, half_deep: f32, north: bool) -> (Vec2, f32) {
    let off = worldsim::people::town::STREET + 3.0 + half_deep;
    (Vec2::new(x, z + if north { off } else { -off }), if north { 0.0 } else { std::f32::consts::PI })
}
const FIGURE_SEEDS: u32 = 40;
fn in_city(scene: &str) -> bool {
    scene.starts_with("city") || scene == "plan"
}
fn stage(scene: &str) -> Stage {
    let m = MID;
    let mut s = Stage { buildings: vec![], streets: if in_city(scene) { vec![] } else { vec![(m + Vec2::new(-60.0, 0.0), m + Vec2::new(60.0, 0.0))] }, bridges: vec![], figures: vec![], focus: m, wide: 100.0, eye: (m + Vec2::new(-34.0, -1.0), 1.7, m + Vec2::new(0.0, 0.8)) };
    match scene {
        // (what is lived in stands far behind the camera: this is about the city)
        c if in_city(c) => s.buildings.push(home(m + Vec2::new(0.0, 1800.0), 0.0, HOMES[0], 101)),
        "street" => {
            for i in 0..12u32 {
                let half = HOMES[(i * 5 % 6) as usize];
                let (at, way) = beside(-32.5 + (i / 2) as f32 * 13.0 + if i % 2 == 0 { 0.0 } else { 2.0 }, 0.0, half.1, i % 2 == 0);
                s.buildings.push(home(m + at, way, half, 101 + i * 37));
            }
        }
        "trades" => {
            // five streets of five, in the order of trades.rs
            s.streets.clear();
            for k in 0..trades::TRADES.len() {
                let (i, j) = ((k % 5) as f32, (k / 5) as f32);
                let (half, most) = match k {
                    trades::FARM | trades::HERDS => ((6.5, 4.2), 6),
                    trades::MINE | trades::COLLIERY | trades::PLANT => ((7.0, 4.5), 40),
                    trades::HOSPITAL => ((7.5, 4.6), 80),
                    trades::HALL | trades::OFFICE | trades::TEACHER => ((6.5, 4.4), 20),
                    trades::INN => ((6.0, 4.2), 8),
                    trades::WEAVER | trades::ENGINES => ((6.5, 4.2), 30),
                    _ => ((5.0, 3.6), 6),
                };
                let (at, way) = beside(-36.0 + i * 18.0, -36.0 + j * 18.0, half.1, true);
                s.buildings.push(firm(m + at, way, half, k, most, 500 + k as u32 * 11));
            }
            for j in 0..5 {
                let z = -36.0 + j as f32 * 18.0;
                s.streets.push((m + Vec2::new(-48.0, z), m + Vec2::new(48.0, z)));
            }
            s.wide = 180.0;
            s.eye = (m + Vec2::new(-46.0, -37.0), 1.7, m + Vec2::new(-20.0, -31.0));
        }
        "square" => {
            // the game lays out no squares yet: where its streets cross, with the businesses that would stand there
            s.streets.push((m + Vec2::new(0.0, -50.0), m + Vec2::new(0.0, 50.0)));
            let q = std::f32::consts::FRAC_PI_2;
            let mut put = |x: f32, z: f32, way: f32, kind: Option<(usize, u32)>, half: (f32, f32), seed: u32| {
                s.buildings.push(match kind {
                    Some((k, n)) => firm(m + Vec2::new(x, z), way, half, k, n, seed),
                    None => home(m + Vec2::new(x, z), way, half, seed),
                });
            };
            put(-13.0, 11.0, 0.0, Some((trades::INN, 8)), (6.0, 4.2), 7);
            put(13.0, 11.0, 0.0, Some((trades::SHOP, 5)), (5.0, 3.6), 8);
            put(-13.0, -11.0, std::f32::consts::PI, Some((trades::HALL, 20)), (6.5, 4.4), 9);
            put(13.0, -11.0, std::f32::consts::PI, Some((trades::BAKER, 4)), (4.6, 3.3), 10);
            for (i, x) in [-27.0f32, 27.0].iter().enumerate() {
                put(*x, 9.0, 0.0, None, HOMES[i], 21 + i as u32);
                put(*x, -9.0, std::f32::consts::PI, None, HOMES[i + 2], 31 + i as u32);
                put(9.0, x * 1.1, q, None, HOMES[i + 3], 41 + i as u32);
                put(-9.0, x * 1.1, -q, None, HOMES[i + 1], 51 + i as u32);
            }
            s.wide = 90.0;
            s.eye = (m + Vec2::new(-25.0, -1.2), 1.7, m + Vec2::new(0.0, 1.5));
        }
        name if name.starts_with("interior") => {
            let half = (5.2, 3.6);
            let (at, way) = beside(0.0, 0.0, half.1, true);
            // (a number whose home has two storeys)
            s.buildings.push(home(m + at, way, half, 4));
            s.focus = m + at;
            s.wide = 32.0;
        }
        "people" => {
            for (i, x) in [-9.0f32, 4.0].iter().enumerate() {
                let (at, way) = beside(*x, 0.0, HOMES[i + 1].1, true);
                s.buildings.push(home(m + at, way, HOMES[i + 1], 61 + i as u32));
            }
            for i in 0..10u32 {
                let at = m + Vec2::new(-4.0 + (i % 5) as f32 * 1.9 + (i / 5) as f32 * 0.9, -1.0 + (i / 5) as f32 * 2.0);
                s.figures.push(Figure { at, way: (i * 7 % FIGURE_SEEDS) as f32 * 0.9, male: i % 2 == 0, seed: 1 + i });
            }
            s.wide = 34.0;
            s.eye = (m + Vec2::new(-6.6, -2.6), 1.6, m + Vec2::new(0.0, 0.6));
        }
        "works" => {
            for i in [0u32, 5, 6, 11] {
                let half = HOMES[(i * 5 % 6) as usize];
                let (at, way) = beside(-32.5 + (i / 2) as f32 * 13.0, 0.0, half.1, i % 2 == 0);
                s.buildings.push(home(m + at, way, half, 101 + i * 37));
            }
            s.eye = (m + Vec2::new(-24.0, 0.0), 2.6, m + Vec2::new(-4.0, 3.5));
        }
        "wedding" => {
            for (i, x) in [-9.0f32, 4.0].iter().enumerate() {
                let (at, way) = beside(*x, 0.0, HOMES[i + 2].1, true);
                s.buildings.push(home(m + at, way, HOMES[i + 2], 71 + i as u32));
            }
            let g = green();
            for (i, (at, way)) in yards::works::before_arch(&g, 15).1.into_iter().enumerate() {
                s.figures.push(Figure { at: at.as_vec2(), way, male: i % 2 == 1, seed: 3 + i as u32 });
            }
            (s.wide, s.focus) = (30.0, m + Vec2::new(0.0, -9.0));
            s.eye = (m + Vec2::new(-6.5, -4.6), 2.2, m + Vec2::new(0.6, -11.0));
        }
        "graves" => {
            let (g, dead) = (yard_of_dead(), dead());
            for (i, (at, way)) in yards::works::round_grave(&g, &dead[TODAY], &dead, 14).0.into_iter().enumerate() {
                s.figures.push(Figure { at: at.as_vec2(), way, male: i % 2 == 1, seed: 3 + i as u32 });
            }
            for (i, x) in [-9.0f32, 4.0].iter().enumerate() {
                let (at, way) = beside(*x, 0.0, HOMES[i + 1].1, false);
                s.buildings.push(home(m + at, way, HOMES[i + 1], 61 + i as u32));
            }
            s.wide = 44.0;
            s.focus = m + Vec2::new(0.0, 8.0);
            s.eye = (m + Vec2::new(-5.5, 2.0), 2.4, m + Vec2::new(1.5, 14.0));
        }
        "country" => {
            // a farm with its barn, one track, and the fields it works all round
            s.streets = vec![(m + Vec2::new(-140.0, 0.0), m + Vec2::new(140.0, 0.0))];
            let (at, way) = beside(2.0, 0.0, 4.4, true);
            s.buildings.push(home(m + at, way, (6.0, 4.4), 204));
            country::set_made(&[(m + at, way)]);
            let (at, way) = beside(26.0, 0.0, 4.6, false);
            s.buildings.push(firm(m + at, way, (8.0, 4.6), trades::FARM, 6, 207));
            s.focus = m + Vec2::new(-39.0, -13.0);
            s.wide = 190.0;
            s.eye = (m + Vec2::new(-44.0, -7.0), 1.7, m + Vec2::new(4.0, -3.0));
        }
        "marks" => {
            // the three things one walks to, beside a road out in the open
            s.streets = vec![(m + Vec2::new(-140.0, 0.0), m + Vec2::new(140.0, 0.0))];
            s.buildings.push(home(m + Vec2::new(80.0, -40.0), 0.0, (5.0, 3.6), 3));
            let mark = |x: f32, z: f32, way: f32, kind, seed| crate::landmarks::Mark { at: (m + Vec2::new(x, z)).as_dvec2(), along: Vec2::from_angle(way), kind, seed };
            country::set_marks(&[mark(14.0, 22.0, 0.35, crate::landmarks::CHAPEL, 5), mark(-9.0, 12.0, -0.2, crate::landmarks::RUIN, 9), mark(2.0, -17.0, 0.0, crate::landmarks::GREAT, 12), mark(-4.0, -5.0, 0.4, crate::landmarks::CAIRN, 7)]);
            s.focus = m + Vec2::new(-6.0, 8.0);
            s.wide = 75.0;
            s.eye = (m + Vec2::new(-34.0, -1.0), 1.7, m + Vec2::new(8.0, 9.0));
        }
        "bridge" => {
            // one bridge in a road. The made-up land is flat and dry, so it shows the two ends and no piers
            s.streets = vec![(m + Vec2::new(-80.0, 0.0), m + Vec2::new(-10.0, 0.0)), (m + Vec2::new(10.0, 0.0), m + Vec2::new(80.0, 0.0))];
            s.bridges = vec![(m + Vec2::new(-10.0, 0.0), m + Vec2::new(10.0, 0.0))];
            s.buildings.push(home(m + Vec2::new(50.0, -20.0), 0.0, (5.0, 3.6), 3));
            s.focus = m + Vec2::new(-4.0, 0.0);
            s.wide = 34.0;
            s.eye = (m + Vec2::new(-19.0, -2.5), 1.7, m + Vec2::new(0.0, 0.6));
        }
        _ => unreachable!(),
    }
    s
}

// ---------------------------------------------------------------- what is made up in place of the assets
struct Dice(u32);
impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = worldsim::grid::hash(self.0.wrapping_add(0x9e37_79b9));
        (self.0 >> 8) as f32 / 16777216.0
    }
}
// A test that lays its own land or town by hand runs in a process of its own: what it sets stays set, and the tests beside it want the real world.
// false: that process has run it already
#[cfg(test)]
pub fn by_hand(test: &str) -> bool {
    if std::env::var_os("BY_HAND").is_some() {
        flat_land();
        return true;
    }
    let o = std::process::Command::new(std::env::current_exe().unwrap()).args([test, "--exact", "--nocapture"]).env("BY_HAND", "1").env_remove("WORLD").output().unwrap();
    let said = String::from_utf8_lossy(&o.stdout);
    println!("{said}");
    assert!(o.status.success() && said.contains("1 passed"), "{test}: {}", String::from_utf8_lossy(&o.stderr));
    false
}
// the maps of a flat, temperate, empty land
fn flat_land() {
    let n = (landmap::N * landmap::N) as usize;
    let m = (landmap::M * landmap::M) as usize;
    let h = ((LAND - world::LW_LOW) / world::LW_STEP).round() as u16;
    let mut life = vec![[0u32; 4]; m * 3];
    // climate: 9 degrees at the sea, 17 of swing, 800 mm of rain, half of it in summer
    let air = u32::from_le_bytes([156, 108, 102, 128]);
    life[2 * m..].fill([air, 0, 0, 0]);
    landmap::made(landmap::Maps { h: vec![[h, 0]; n], r: vec![0; n], m: life, top: LAND + 200.0, trees: vec![], plants: vec![], north: 0.0 });
}
// the heights and rivers of a world; what grows there is not shown
fn real_land(dir: &str) {
    let words = |f: &str| -> Vec<u32> { std::fs::read(format!("{dir}/{f}")).unwrap_or_else(|e| panic!("{dir}/{f}: {e}")).chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect() };
    let m = (landmap::M * landmap::M) as usize;
    let mut life = vec![[0u32; 4]; m * 3];
    life[2 * m..].fill([u32::from_le_bytes([156, 108, 102, 128]), 0, 0, 0]);
    let h: Vec<[u16; 2]> = words("height.bin").iter().map(|w| [*w as u16, (w >> 16) as u16]).collect();
    let top = h.iter().map(|h| h[0]).max().unwrap() as f32 * world::LW_STEP + world::LW_LOW + 200.0;
    landmap::made(landmap::Maps { h, r: words("river.bin"), m: life, top, trees: vec![], plants: vec![], north: 0.0 });
}
// smooth noise that repeats after `n` of its cells
fn noise(x: f32, y: f32, n: i32, seed: u32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let at = |i: i32, j: i32| (worldsim::grid::hash((i.rem_euclid(n) as u32).wrapping_mul(73856093) ^ (j.rem_euclid(n) as u32).wrapping_mul(19349663) ^ seed) >> 8) as f32 / 16777216.0;
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (a, b) = (at(ix, iy) + (at(ix + 1, iy) - at(ix, iy)) * s(fx), at(ix, iy + 1) + (at(ix + 1, iy + 1) - at(ix, iy + 1)) * s(fx));
    a + (b - a) * s(fy)
}
// The 45 ground materials: a colour for each kind, with pebbles and grain as its height, so that light shows relief
const SIDE: u32 = 256;
fn mat_colour(k: usize) -> [f32; 3] {
    match k {
        4 => [86.0, 104.0, 46.0],                                // grass
        0 | 1 | 2 | 36 => [92.0, 74.0, 52.0],                    // loam, humus
        3 | 28 => [104.0, 80.0, 52.0],                           // needles, leaves
        5 | 22 | 23 | 24 => [142.0, 124.0, 82.0],                // dry
        11 | 12 | 21 | 27 | 35 | 38 | 39 => [176.0, 158.0, 122.0], // sand
        14 | 16 | 33 => [82.0, 66.0, 50.0],                      // mud
        15 | 20 | 10 => [132.0, 86.0, 62.0],                     // red earth
        7 | 8 | 19 | 29 | 30 | 31 | 34 | 37 => [128.0, 114.0, 94.0], // paths, gravel
        42 => [228.0, 232.0, 240.0],                             // snow
        44 => [106.0, 112.0, 80.0],
        _ => [122.0, 118.0, 110.0],                              // stone
    }
}
fn materials(d: &wgpu::Device, q: &wgpu::Queue) -> ([wgpu::TextureView; 3], Vec<[f32; 4]>) {
    let mips = SIDE.ilog2() + 1;
    let make = |label, format| d.create_texture(&wgpu::TextureDescriptor { label: Some(label), size: wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 45 }, mip_level_count: mips, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
    let t = [make("alb", wgpu::TextureFormat::Rgba8UnormSrgb), make("nrm", wgpu::TextureFormat::Rgba8Unorm), make("sur", wgpu::TextureFormat::Rgba8Unorm)];
    let mut tab = vec![[0.0f32; 4]; 90];
    for k in 0..45usize {
        let col = mat_colour(k);
        let n = SIDE as usize;
        let height: Vec<f32> = (0..n * n).map(|i| {
            let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32);
            let o = |f: f32, s: u32| noise(x * f, y * f, f as i32, s ^ (k as u32) << 8);
            0.5 * o(8.0, 1) + 0.3 * o(24.0, 2) + 0.2 * o(72.0, 3)
        }).collect();
        let mut layer: [Vec<u8>; 3] = Default::default();
        for i in 0..n * n {
            let (x, y) = (i % n, i / n);
            let h = |x: usize, y: usize| height[(y % n) * n + x % n];
            let tone = 0.72 + 0.56 * height[i];
            layer[0].extend([(col[0] * tone).min(255.0) as u8, (col[1] * tone).min(255.0) as u8, (col[2] * tone).min(255.0) as u8, (height[i] * 255.0) as u8]);
            // slopes: x to the right, y up the picture
            let (dx, dy) = ((h(x + 1, y) - h(x + n - 1, y)) * 6.0, (h(x, y + n - 1) - h(x, y + 1)) * 6.0);
            let l = (dx * dx + dy * dy + 1.0).sqrt();
            layer[1].extend([((-dx / l * 0.5 + 0.5) * 255.0) as u8, ((-dy / l * 0.5 + 0.5) * 255.0) as u8, 255, 255]);
            layer[2].extend([220, (160.0 + 95.0 * height[i]) as u8, 0, 255]);
        }
        for (t, mut px) in t.iter().zip(layer) {
            let mut side = n;
            for m in 0..mips {
                q.write_texture(wgpu::TexelCopyTextureInfo { texture: t, mip_level: m, origin: wgpu::Origin3d { x: 0, y: 0, z: k as u32 }, aspect: wgpu::TextureAspect::All }, &px, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side as u32 * 4), rows_per_image: Some(side as u32) }, wgpu::Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 });
                if side > 1 {
                    let half = side / 2;
                    px = (0..half * half * 4).map(|i| { let (x, y, c) = (i / 4 % half * 2, i / 4 / half * 2, i % 4); ([0, 1].iter().flat_map(|j| [0, 1].map(|k| px[((y + j) * side + x + k) * 4 + c] as u32)).sum::<u32>() / 4) as u8 }).collect();
                    side = half;
                }
            }
        }
        let lin = |v: f32| (v / 255.0).powf(2.2);
        tab[k] = [lin(col[0]), lin(col[1]), lin(col[2]), 2.0];
        tab[45 + k] = [0.03, 0.0, 0.0, 0.0];
    }
    let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    ([view(&t[0]), view(&t[1]), view(&t[2])], tab)
}
// Furniture: what houses.rs asks for by name, as boards and legs of the right size
// What the things look like that stand in for library/things: how large, of which stuff (TONES), and its shape
#[derive(Clone, Copy, PartialEq)]
enum Form { Box, Table, Chair, Sofa, Bed, Rack, Hung, Bottle, Jar, Round, Tool }
use Form::*;
const FURNITURE: [(&str, [f32; 3], u8, Form); 41] = [
    ("anvil", [0.6, 0.55, 0.25], 2, Box), ("armchair", [0.85, 0.95, 0.8], 3, Sofa), ("barrel", [0.6, 0.85, 0.6], 0, Round), ("bath_tub", [1.6, 0.6, 0.75], 4, Box), ("bed_double", [1.6, 0.65, 2.1], 5, Bed),
    ("bed_single", [0.95, 0.65, 2.05], 5, Bed), ("bench", [1.5, 0.48, 0.38], 1, Table), ("bookcase", [1.0, 1.9, 0.32], 0, Rack), ("broom", [0.25, 1.4, 0.1], 0, Box), ("bucket", [0.3, 0.32, 0.3], 2, Round),
    ("candle", [0.05, 0.16, 0.05], 5, Jar), ("chair", [0.45, 0.9, 0.48], 3, Chair), ("chest", [0.95, 0.55, 0.5], 0, Box), ("church_bench", [1.8, 0.95, 0.5], 0, Chair), ("clock_wall", [0.32, 0.32, 0.07], 0, Hung),
    ("counter", [1.6, 1.0, 0.55], 0, Box), ("cradle", [0.9, 0.6, 0.45], 0, Box), ("crate_box", [0.55, 0.4, 0.45], 0, Box), ("cupboard", [1.0, 1.8, 0.5], 0, Box), ("desk", [1.2, 0.76, 0.65], 1, Table),
    ("drawers", [0.95, 0.85, 0.48], 0, Box), ("fridge", [0.65, 1.6, 0.65], 4, Box), ("hay_bale", [1.0, 0.45, 0.5], 6, Box), ("hospital_bed", [0.95, 0.75, 2.05], 4, Bed), ("kitchen_counter", [1.2, 0.9, 0.6], 0, Box),
    ("lamp_table", [0.22, 0.45, 0.22], 6, Jar), ("medicine_cabinet", [0.6, 0.7, 0.2], 4, Hung), ("picture_wall", [0.6, 0.45, 0.04], 3, Hung), ("rug", [2.0, 0.015, 1.4], 7, Box), ("school_desk", [1.1, 0.75, 0.55], 1, Table),
    ("shelf", [0.9, 1.7, 0.3], 0, Rack), ("shop_shelf", [1.4, 1.8, 0.45], 0, Rack), ("sink", [0.6, 0.85, 0.5], 4, Box), ("sofa", [1.9, 0.85, 0.85], 3, Sofa), ("stool", [0.35, 0.46, 0.35], 1, Table),
    ("stove", [0.8, 0.85, 0.65], 2, Box), ("table", [1.3, 0.76, 0.8], 1, Table), ("toilet", [0.4, 0.75, 0.65], 4, Box), ("wardrobe", [1.1, 2.0, 0.6], 0, Box), ("washstand", [0.7, 0.85, 0.45], 0, Table),
    ("workbench", [1.8, 0.9, 0.7], 1, Table),
];
// what lies in them and on them: its kind, and kilocalories for one
const GOODS_MADE: [(&str, &str, [f32; 3], u8, Form, u32); 50] = [
    ("bread", "food", [0.24, 0.12, 0.13], 8, Box, 1600), ("cheese", "food", [0.20, 0.09, 0.20], 9, Round, 1900), ("butter", "food", [0.12, 0.06, 0.08], 9, Box, 1800), ("eggs", "food", [0.20, 0.08, 0.16], 5, Box, 800),
    ("cabbage", "food", [0.19, 0.17, 0.19], 10, Jar, 250), ("dried_meat", "food", [0.22, 0.07, 0.12], 3, Box, 1300), ("jar_of_jam", "food", [0.08, 0.11, 0.08], 7, Jar, 1200), ("honey_jar", "food", [0.09, 0.12, 0.09], 9, Jar, 1500),
    ("milk_bottle", "food", [0.09, 0.23, 0.09], 4, Bottle, 640), ("beer_bottle", "food", [0.07, 0.24, 0.07], 11, Bottle, 210), ("wine_bottle", "food", [0.08, 0.26, 0.08], 12, Bottle, 600), ("water_bottle", "food", [0.075, 0.25, 0.075], 13, Bottle, 0),
    ("tin_of_beans", "food", [0.075, 0.11, 0.075], 13, Round, 400), ("tin_of_fruit", "food", [0.10, 0.11, 0.10], 9, Round, 350), ("tin_of_fish", "food", [0.11, 0.03, 0.08], 14, Box, 360),
    ("cup", "house", [0.09, 0.09, 0.09], 4, Round, 0), ("plate", "house", [0.23, 0.03, 0.23], 4, Round, 0), ("cooking_pot", "house", [0.26, 0.18, 0.26], 2, Round, 0), ("frying_pan", "house", [0.26, 0.05, 0.26], 2, Round, 0),
    ("towel", "house", [0.26, 0.08, 0.18], 5, Box, 0), ("soap", "house", [0.09, 0.04, 0.06], 9, Box, 0), ("candle_box", "house", [0.20, 0.07, 0.10], 5, Box, 0), ("matches", "house", [0.055, 0.02, 0.04], 7, Box, 0),
    ("lantern", "house", [0.15, 0.26, 0.15], 2, Jar, 0), ("radio", "house", [0.26, 0.18, 0.14], 0, Box, 0), ("coins", "house", [0.03, 0.02, 0.03], 6, Round, 0),
    ("book", "book", [0.15, 0.22, 0.04], 12, Box, 0), ("newspaper", "book", [0.26, 0.02, 0.19], 4, Box, 0), ("map_folded", "book", [0.12, 0.02, 0.20], 9, Box, 0),
    ("knife", "tool", [0.24, 0.02, 0.03], 14, Tool, 0), ("felling_axe", "tool", [0.80, 0.04, 0.18], 1, Tool, 0), ("hand_axe", "tool", [0.26, 0.03, 0.12], 1, Tool, 0), ("saw", "tool", [0.26, 0.03, 0.12], 14, Tool, 0), ("hammer", "tool", [0.25, 0.04, 0.11], 1, Tool, 0),
    ("rope", "tool", [0.25, 0.10, 0.25], 6, Round, 0), ("needle_and_thread", "tool", [0.05, 0.06, 0.05], 7, Round, 0), ("torch", "tool", [0.18, 0.04, 0.04], 11, Tool, 0), ("wrench", "tool", [0.24, 0.02, 0.05], 14, Tool, 0), ("toolbox", "tool", [0.42, 0.20, 0.20], 13, Box, 0),
    ("hunting_rifle", "weapon", [1.10, 0.05, 0.14], 0, Tool, 0), ("musket", "weapon", [1.40, 0.05, 0.12], 0, Tool, 0), ("bandage", "medicine", [0.07, 0.05, 0.07], 4, Round, 0), ("herbal_remedy", "medicine", [0.06, 0.13, 0.06], 11, Bottle, 0),
    ("painkillers", "medicine", [0.05, 0.08, 0.05], 4, Jar, 0), ("disinfectant", "medicine", [0.07, 0.18, 0.07], 13, Bottle, 0), ("doctors_bag", "medicine", [0.38, 0.26, 0.20], 11, Box, 0),
    ("shirt", "clothes", [0.26, 0.05, 0.24], 4, Box, 0), ("trousers", "clothes", [0.26, 0.06, 0.24], 11, Box, 0), ("coat", "clothes", [0.26, 0.10, 0.25], 3, Box, 0), ("cloth", "material", [0.26, 0.12, 0.16], 13, Box, 0),
];
// wood, lighter wood, iron, cloth, white, linen, straw and brass, wool, crust, yellow, leaves, dark brown, wine red, blue, steel
const TONES: [[u8; 3]; 15] = [[96, 66, 42], [128, 94, 60], [38, 38, 40], [112, 52, 44], [200, 198, 190], [190, 178, 158], [170, 140, 80], [120, 46, 40], [168, 108, 56], [206, 170, 92], [104, 138, 70], [52, 36, 26], [88, 24, 32], [58, 84, 128], [150, 152, 156]];
// made-up things in place of library/things, for pictures and tests without any asset file
pub fn stand_ins() -> things::StandIn {
    let (mut table, mut pts, mut ids, mut nv, mut ni) = (String::new(), vec![], vec![], 0u32, 0u32);
    let mut tex = [vec![], vec![], vec![]];
    // (one picture for each tone)
    let looks: Vec<[Vec<u8>; 3]> = TONES.iter().map(|col| {
        // a flat colour (grain that repeats every hand's breadth looks like cloth), roughness and no metal
        let mut l = [vec![], vec![], vec![]];
        let rgba = [col[0] as u8, col[1] as u8, col[2] as u8, 255].repeat(16);
        let block = tex::bc7(&rgba, 4);
        let bc5 = |r: u8, g: u8| [r, r, 0, 0, 0, 0, 0, 0, g, g, 0, 0, 0, 0, 0, 0];
        let mut side = 512usize;
        while side >= 4 {
            let blocks = (side / 4) * (side / 4);
            l[0].extend(block.iter().copied().cycle().take(blocks * 16));
            l[1].extend(bc5(128, 128).iter().copied().cycle().take(blocks * 16));
            l[2].extend(bc5(210, 0).iter().copied().cycle().take(blocks * 16));
            side /= 2;
        }
        l
    }).collect();
    let all = FURNITURE.iter().map(|f| (f.0, "furniture", f.1, f.2, f.3, 0)).chain(GOODS_MADE);
    for (name, kind, size, tone, form, kcal) in all {
        let s = Vec3::from(size);
        let (mut v, mut i): (Vec<u8>, Vec<u32>) = (vec![], vec![]);
        let snorm = |x: Vec3, k: f32| [(x.x * 127.0) as i8 as u8, (x.y * 127.0) as i8 as u8, (x.z * 127.0) as i8 as u8, (k * 127.0) as i8 as u8];
        let mut quad = |p: [Vec3; 4], n: [Vec3; 4], t: Vec3| {
            let first = (v.len() / 28) as u32;
            for (k, uv) in [[0.0f32, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]].iter().enumerate() {
                v.extend(bytemuck::cast_slice::<f32, u8>(&p[k].to_array()));
                v.extend(snorm(n[k].normalize_or(Vec3::Y), 0.0));
                v.extend(snorm(t, 1.0));
                v.extend(bytemuck::cast_slice::<f32, u8>(uv));
            }
            i.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
        };
        // boxes: from, to, as parts of its size
        let mut l: Vec<([f32; 3], [f32; 3])> = vec![];
        let legs = |l: &mut Vec<_>, top: f32| [(0.04, 0.06), (0.88, 0.06), (0.04, 0.84), (0.88, 0.84)].iter().for_each(|&(x, z)| l.push(([x, 0.0, z], [x + 0.08, top, z + 0.10])));
        let boards = (size[1] / 0.36) as usize;
        match form {
            Table => { l.push(([0.0, 0.9, 0.0], [1.0, 1.0, 1.0])); legs(&mut l, 0.9); }
            Chair => { l.extend([([0.0, 0.46, 0.0], [1.0, 0.54, 1.0]), ([0.0, 0.54, 0.0], [1.0, 1.0, 0.12])]); legs(&mut l, 0.46); }
            Sofa => l.extend([([0.0, 0.1, 0.0], [1.0, 0.48, 1.0]), ([0.0, 0.48, 0.0], [1.0, 1.0, 0.25]), ([0.0, 0.48, 0.25], [0.12, 0.65, 1.0]), ([0.88, 0.48, 0.25], [1.0, 0.65, 1.0])]),
            Bed => { l.extend([([0.0, 0.2, 0.0], [1.0, 0.55, 1.0]), ([0.0, 0.0, 0.94], [1.0, 1.0, 1.0]), ([0.08, 0.55, 0.72], [0.92, 0.75, 0.92])]); legs(&mut l, 0.2); }
            Rack => {
                l.extend([([0.0, 0.0, 0.0], [0.03, 1.0, 1.0]), ([0.97, 0.0, 0.0], [1.0, 1.0, 1.0]), ([0.0, 0.0, 0.0], [1.0, 1.0, 0.05])]);
                l.extend((0..=boards).map(|k| { let y = (k as f32 / boards as f32).max(0.05); ([0.03, y - 0.02, 0.05], [0.97, y, 1.0]) }));
            }
            Tool => l.extend([([0.0, 0.2, 0.35], [0.75, 0.8, 0.65]), ([0.72, 0.0, 0.0], [1.0, 1.0, 1.0])]),
            Box | Hung => l.push(([0.0; 3], [1.0; 3])),
            _ => {}
        }
        for (lo, hi) in l {
            let at = |q: [f32; 3]| (Vec3::from(q) - Vec3::new(0.5, 0.0, 0.5)) * s;
            let (lo, hi) = (at(lo), at(hi));
            for f in 0..6 {
                let (axis, far) = (f / 2, f % 2 == 1);
                let (a, c) = ((axis + 1) % 3, (axis + 2) % 3);
                let (mut n, mut t) = (Vec3::ZERO, Vec3::ZERO);
                (n[axis], t[a]) = (if far { 1.0 } else { -1.0 }, 1.0);
                quad([(0, 0), (1, 0), (1, 1), (0, 1)].map(|(u, w)| { let mut p = if far { hi } else { lo }; (p[a], p[c]) = (if u > 0 { hi[a] } else { lo[a] }, if w > 0 { hi[c] } else { lo[c] }); p }), [n; 4], t);
            }
        }
        // turned ones: how wide at which height
        let turned: &[(f32, f32)] = match form {
            Bottle => &[(0.0, 0.0), (1.0, 0.0), (1.0, 0.62), (0.36, 0.78), (0.34, 1.0), (0.0, 1.0)],
            Jar => &[(0.0, 0.0), (0.8, 0.0), (1.0, 0.12), (1.0, 0.72), (0.74, 0.84), (0.80, 1.0), (0.0, 1.0)],
            Round => &[(0.0, 0.0), (0.92, 0.0), (1.0, 0.45), (0.95, 1.0), (0.0, 1.0)],
            _ => &[],
        };
        const N: usize = 12;
        for w in turned.windows(2) {
            let (a, b) = (Vec2::from(w[0]) * Vec2::new(0.5, s.y), Vec2::from(w[1]) * Vec2::new(0.5, s.y));
            let out = Vec2::new((b.y - a.y).max(1e-4), (a.x - b.x) * s.x);
            for k in 0..N {
                let way = |k: usize| Vec2::from_angle(k as f32 / N as f32 * std::f32::consts::TAU);
                let p = |r: Vec2, d: Vec2| Vec3::new(d.x * r.x * s.x, r.y, d.y * r.x * s.z);
                let n = |d: Vec2| if a.y == b.y { Vec3::Y * if a.y > 0.0 { 1.0 } else { -1.0 } } else { Vec3::new(d.x * out.x, out.y, d.y * out.x) };
                let (c, d) = (way(k), way(k + 1));
                quad([p(a, c), p(a, d), p(b, d), p(b, c)], [n(c), n(d), n(d), n(c)], Vec3::new(-c.y, 0.0, c.x));
            }
        }
        // where something can stand on it
        let across = (s.x / 0.24) as usize;
        let row = |y: f32, z: f32| (0..across).map(move |k| format!("{} {y} {z}", ((k as f32 + 0.5) / across as f32 - 0.5) * s.x * 0.92)).collect::<Vec<_>>();
        let slots = match name {
            "bench" | "stool" => vec![],
            "bookcase" | "shelf" | "shop_shelf" => (1..=boards).flat_map(|k| row(k as f32 / boards as f32 * s.y, 0.02)).collect(),
            "table" | "desk" | "counter" | "drawers" | "kitchen_counter" | "workbench" | "washstand" => row(s.y, 0.0),
            _ => vec![],
        };
        let opens = matches!(name, "shelf" | "shop_shelf" | "bookcase" | "counter" | "cupboard" | "drawers" | "chest" | "wardrobe" | "fridge" | "stove" | "sink" | "washstand" | "medicine_cabinet" | "barrel" | "crate_box" | "desk" | "school_desk" | "kitchen_counter");
        let furniture = kind == "furniture";
        let litres = s.element_product() * if furniture { 500.0 } else { 1000.0 };
        let (np, n) = ((v.len() / 28) as u32, i.len() as u32);
        let lod = format!("{nv} {np} {ni} {n}");
        let high = match name { "clock_wall" => 1.9, "picture_wall" => 1.45, "medicine_cabinet" => 1.3, _ => 0.0 };
        table += &format!("{name}|{}|{kind}|{} {} {}|{}|{litres}|{kcal}|{}|{}||0|||{}|{lod}|{lod}|{high}\n", name.replace('_', " "), s.x, s.y, s.z, if furniture { 20.0 } else { (litres * 0.8).max(0.05) }, (furniture && !matches!(name, "rug" | "candle") && form != Hung) as u8, opens as u8, slots.join(" "));
        pts.extend(v);
        ids.extend(i);
        (nv, ni) = (nv + np, ni + n);
        (0..3).for_each(|k| tex[k].extend(&looks[tone as usize][k]));
    }
    let mut mesh: Vec<u8> = [nv, ni].iter().flat_map(|v| v.to_le_bytes()).collect();
    mesh.extend(pts);
    mesh.extend(bytemuck::cast_slice::<u32, u8>(&ids));
    let [alb, nrm, sur] = tex;
    things::StandIn { table, files: [("mesh.bin", mesh), ("alb.bc7", alb), ("nrm.bc5", nrm), ("sur.bc5", sur)] }
}

// ---------------------------------------------------------------- a green for a wedding, and a graveyard with a burial
fn green() -> towns::Plot {
    towns::Plot { at: (MID + Vec2::new(0.0, -10.0)).as_dvec2(), along: -Vec2::X, half: Vec2::new(4.0, 3.8) }
}
fn yard_of_dead() -> towns::Plot {
    towns::Plot { at: (MID + Vec2::new(1.5, 14.0)).as_dvec2(), along: Vec2::X, half: Vec2::new(9.4, 7.6) }
}
const TODAY: usize = 30; // which of them is buried today
fn burial(hour: u32) -> f32 {
    if hour < 12 { hour as f32 } else { hour as f32 - 2.0 }
}
fn dead() -> Vec<yards::works::Grave> {
    let n = yards::works::room_for(&yard_of_dead());
    (0..n).map(|k| yards::works::Grave { who: k as u32 * 77 + 5, row: k, days: if k == TODAY { 0 } else { [9000, 4000, 2000, 800, 300, 120, 30][k * 7 / n] + k as i32 }, loved: k % 4 == 0 }).collect()
}

// ---------------------------------------------------------------- the figures that stand for people
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vert {
    p: [f32; 3],
    n: [f32; 3],
    c: [f32; 3],
}
// a round limb from a to b, ra thick at a and rb at b, closed at both ends
fn limb(o: &mut Vec<Vert>, a: Vec3, b: Vec3, ra: f32, rb: f32, c: Vec3) {
    const N: usize = 10;
    let up = (b - a).normalize();
    let x = up.any_orthonormal_vector();
    let z = up.cross(x);
    // rings: a cap, the two ends, a cap
    let ring = |k: usize| -> (Vec3, f32, f32, f32) {
        match k {
            0 => (a - up * ra * 0.7, ra * 0.05, -1.0, 0.0),
            1 => (a - up * ra * 0.3, ra * 0.85, -0.5, 0.0),
            2 => (a, ra, 0.0, 0.0),
            3 => (b, rb, 0.0, 0.0),
            4 => (b + up * rb * 0.3, rb * 0.85, 0.5, 0.0),
            _ => (b + up * rb * 0.7, rb * 0.05, 1.0, 0.0),
        }
    };
    for k in 0..5 {
        for i in 0..N {
            let at = |k: usize, i: usize| {
                let (mid, r, lean, _) = ring(k);
                let t = i as f32 / N as f32 * std::f32::consts::TAU;
                let side = x * t.cos() + z * t.sin();
                Vert { p: (mid + side * r).into(), n: (side * (1.0 - lean.abs() * 0.7) + up * lean).normalize().into(), c: c.into() }
            };
            o.extend([at(k, i), at(k + 1, i), at(k, i + 1), at(k, i + 1), at(k + 1, i), at(k + 1, i + 1)]);
        }
    }
}
fn figure(o: &mut Vec<Vert>, f: &Figure) {
    let mut d = Dice(f.seed * 7919);
    let skin = Vec3::new(0.42, 0.24, 0.16);
    let layer = Vec3::from_array(crate::human::BASE_COLOUR);
    let tall = if f.male { 1.0 } else { 0.94 } * (0.95 + 0.1 * d.next());
    let ground = world::land_abs(f.at.x as f64, f.at.y as f64).0;
    let base = Vec3::new(f.at.x, ground, f.at.y);
    let fwd = Vec3::new(f.way.sin(), 0.0, f.way.cos());
    let side = fwd.cross(Vec3::Y);
    let p = |s: f32, y: f32| base + (side * s + Vec3::Y * y) * tall;
    for s in [-1.0f32, 1.0] {
        let knee = p(s * 0.10, 0.50);
        limb(o, p(s * 0.10, 0.92), knee, 0.085, 0.060, skin);
        limb(o, knee, p(s * 0.11, 0.05), 0.058, 0.040, skin);
        limb(o, p(s * 0.11, 0.046), p(s * 0.11, 0.037) + fwd * 0.14, 0.046, 0.037, skin);
        let elbow = p(s * 0.27, 1.13);
        limb(o, p(s * 0.20, 1.42), elbow, 0.058, 0.043, skin);
        limb(o, elbow, p(s * 0.29, 0.85), 0.040, 0.030, skin);
        limb(o, p(s * 0.29, 0.82), p(s * 0.295, 0.77), 0.032, 0.025, skin);
    }
    let (hips, chest) = if f.male { (0.155, 0.19) } else { (0.135, 0.165) };
    limb(o, p(0.0, 0.98), p(0.0, 1.40), hips, chest, skin);
    // the plain layer everybody has on
    limb(o, p(0.0, 0.90), p(0.0, 1.06), hips + 0.004, hips + 0.008, layer);
    if !f.male {
        limb(o, p(0.0, 1.24), p(0.0, 1.34), 0.155, 0.163, layer);
    }
    limb(o, p(0.0, 1.46), p(0.0, 1.53), 0.05, 0.05, skin);
    limb(o, p(0.0, 1.60), p(0.0, 1.68), 0.095, 0.095, skin);
    let hair = [Vec3::new(0.04, 0.025, 0.015), Vec3::new(0.12, 0.07, 0.03), Vec3::new(0.30, 0.20, 0.09), Vec3::new(0.22, 0.20, 0.18)][(d.next() * 3.99) as usize];
    limb(o, p(0.0, 1.69) - fwd * 0.025, p(0.0, 1.72) - fwd * 0.02, 0.10, 0.085, hair);
}

// ---------------------------------------------------------------- the picture
const LOOK_WGSL: &str = include_str!("look.wgsl");
// land: the plan stands where it stands in the world whose heights and rivers are in that folder, not on flat ground
fn draw(scene: &str, view: &str, hour: u32, out: &str, folder: Option<&str>, land: Option<&str>) {
    let t0 = Instant::now();
    let mut s = stage(scene);
    towns::told(scene.strip_prefix("interior").and_then(|y| y.parse().ok()).unwrap_or(crate::times::ANY));
    use worldsim::city::City;
    let plan = match scene {
        "city" => Some(City::sample()),
        "plan" => Some(City::read(std::path::Path::new(folder.unwrap_or("."))).unwrap_or_else(|e| panic!("{e}; which city? --city <folder>"))),
        s => s.strip_prefix("city").map(|y| plans::town_of(y.parse().unwrap())),
    };
    let city: Option<plans::Spot> = plan.as_ref().map(|c| if scene == "city" { CITY.iter().find(|c| c.0 == view).map(|c| (c.1, c.2, c.3, c.4, c.5)).unwrap() } else { plans::spot(c, if GOODS.contains(&view) { "shop" } else { view }) });
    // (its middle comes to stand where scenes stand)
    let to = if land.is_some() { Vec2::ZERO } else { MID } - plan.as_ref().filter(|_| land.is_none()).map_or(Vec2::ZERO, |c| { let (lo, hi) = c.nodes.iter().fold((Vec2::MAX, Vec2::MIN), |a, n| (a.0.min(Vec2::from(n.at)), a.1.max(Vec2::from(n.at)))); ((lo + hi) * 0.5).round() });
    if let Some(c) = city {
        let at = |p: (f32, f32)| to + Vec2::from(p);
        (s.eye, s.focus) = ((at(c.0), c.1, at(c.2)), at(c.0) + (at(c.2) - at(c.0)).clamp_length_max(if c.1 > 10.0 { 90.0 } else { 32.0 }));
    }
    // ---- the processor as the graphics card
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = if cfg!(windows) { wgpu::Backends::DX12 } else { wgpu::Backends::VULKAN };
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { force_fallback_adapter: true, ..Default::default() }))
        .expect("no software adapter: on Linux install mesa-vulkan-drivers");
    assert_eq!(adapter.get_info().device_type, wgpu::DeviceType::Cpu, "this would be a real card");
    let al = adapter.limits();
    let mut limits = wgpu::Limits::default();
    limits.max_storage_buffer_binding_size = al.max_storage_buffer_binding_size.min(1 << 30);
    limits.max_buffer_size = al.max_buffer_size.min(1 << 30);
    limits.max_sampled_textures_per_shader_stage = al.max_sampled_textures_per_shader_stage.min(48);
    limits.max_samplers_per_shader_stage = al.max_samplers_per_shader_stage.min(32);
    limits.max_storage_textures_per_shader_stage = 8;
    let features = wgpu::Features::TEXTURE_COMPRESSION_BC | wgpu::Features::SHADER_EARLY_DEPTH_TEST | wgpu::Features::FLOAT32_FILTERABLE;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_features: features & adapter.features(), required_limits: limits, ..Default::default() })).expect("device");
    let gpu = Gpu { instance, adapter, device, queue, name: "the processor".into() };
    let (d, q) = (&gpu.device, &gpu.queue);
    rays::ON.store(false, std::sync::atomic::Ordering::Relaxed);
    // ---- the parameters of the game, with what these pictures have none of switched off
    let mut pr = Params::default();
    for (n, v) in [("bounce", 0.0), ("cloud_cover", 0.0), ("mist", 0.0), ("grass_detail", 0.0), ("spom", 0.0), ("hills", 0.15), ("mountains", 0.0), ("bumps", 0.0), ("rivers", 0.0), ("lakes", 0.0)].into_iter().take(if land.is_some() { 5 } else { 10 }) {
        pr.set(n, v);
    }
    let (elev, azim) = folk::sun(hour as f32);
    pr.set("sun_elev", elev);
    pr.set("sun_azim", azim);
    set_world(&pr);
    things::stand_in(stand_ins());
    match land { Some(l) => real_land(l), None => flat_land() }
    if let Some(c) = plan {
        downtown::set(c, to.as_dvec2());
    }
    towns::set_made_over(&s.buildings, &s.streets, &s.bridges);
    landmap::load(&gpu);
    if scene == "square" {
        yards::centre_at(MID.as_dvec2()); // (a scene has no places that would get one)
    }
    let t = towns::get().expect("the scene");
    if scene == "wedding" {
        let g = green();
        yards::works::made(vec![yards::works::arch(yards::works::before_arch(&g, 0).0, g.along, 2)]);
    }
    // what is being built, from the first pegs to the last tile, and what else comes and goes
    if scene == "works" {
        use yards::works;
        let all = [(2u32, -0.05f32), (1, 0.07), (4, 0.33), (3, 0.56), (8, 0.70), (7, 0.80), (10, 0.92), (9, 1.0)];
        works::made(all.iter().map(|(i, p)| {
            let half = HOMES[(i * 5 % 6) as usize];
            let (at, way) = beside(-32.5 + (i / 2) as f32 * 13.0, 0.0, half.1, i % 2 == 0);
            let (own, openings) = towns::planned_by_hand(&home(MID + at, way, half, 101 + i * 37), towns::DUE + i);
            works::site(works::ways_at(t, own.at), &own, &openings, *p, *i as u64)
        }).collect());
    } else if scene == "graves" {
        use yards::works;
        let (g, dead) = (yard_of_dead(), dead());
        let mut l = vec![works::graves(&g, &dead, crate::build::LIMESTONE, burial(hour), 1), works::arch((MID + Vec2::new(-12.5, 7.0)).as_dvec2(), Vec2::X, 2)];
        l.extend(works::mended(t, &t.solids[0], true, 3));
        l.extend(works::mended(t, &t.solids[1], false, 4));
        works::made(l);
        works::roll(vec![works::Cart { at: (MID + Vec2::new(-1.5, 1.0)).as_dvec2(), way: Vec2::new(0.95, -0.2).normalize(), seed: 3, load: 1.0 }]);
    }

    // ---- textures
    let hdr = wgpu::TextureFormat::Rgba16Float;
    let tex = |format, w: u32, h: u32, layers: u32, samples: u32, mips: u32, dimension, usage| d.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: layers }, mip_level_count: mips, sample_count: samples, dimension, format, usage, view_formats: &[] });
    let (d2, d3) = (wgpu::TextureDimension::D2, wgpu::TextureDimension::D3);
    let target = wgpu::TextureUsages::RENDER_ATTACHMENT;
    let read = wgpu::TextureUsages::TEXTURE_BINDING;
    let view_of = |t: &wgpu::Texture| t.create_view(&Default::default());
    let msaa = view_of(&tex(hdr, W, H, 1, 4, 1, d2, target));
    let depth = view_of(&tex(wgpu::TextureFormat::Depth32Float, W, H, 1, 4, 1, d2, target | read));
    let scene_view = view_of(&tex(hdr, W, H, 1, 1, 1, d2, target | read));
    let display = tex(wgpu::TextureFormat::Rgba8UnormSrgb, W, H, 1, 1, 1, d2, target | wgpu::TextureUsages::COPY_SRC);
    let display_view = view_of(&display);
    let shadow = tex(wgpu::TextureFormat::Depth32Float, SM_RES, SM_RES, 3, 1, 1, d2, target | read);
    let shadow_all = shadow.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    let cascades: Vec<_> = (0..3).map(|k| shadow.create_view(&wgpu::TextureViewDescriptor { dimension: Some(d2_view()), base_array_layer: k, array_layer_count: Some(1), ..Default::default() })).collect();
    let one = tex(hdr, 1, 1, 1, 1, 1, d2, read | wgpu::TextureUsages::COPY_DST);
    q.write_texture(one.as_image_copy(), bytemuck::cast_slice(&[0x3c00u16; 4]), wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(8), rows_per_image: Some(1) }, wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 });
    let one_v = view_of(&one);
    let box_v = view_of(&tex(hdr, 1, 1, 1, 1, 1, d3, read));
    let none2 = tex(hdr, 1, 1, 1, 1, 1, d2, read).create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    let lin = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
    let repeat = d.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: wgpu::AddressMode::Repeat, address_mode_v: wgpu::AddressMode::Repeat, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, anisotropy_clamp: 8, ..Default::default() });
    let cmp = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, compare: Some(wgpu::CompareFunction::LessEqual), ..Default::default() });
    let ub = |data: &[u8]| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: data, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST });
    let g = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: std::mem::size_of::<Globals>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let none = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: 256, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
    let tv = wgpu::BindingResource::TextureView;
    // what the light of the walls needs, as main.rs hands it to towns.rs and rooms.rs
    let walls = [
        entry(11, none.as_entire_binding()),
        entry(52, tv(&box_v)),
        entry(53, tv(&box_v)),
        entry(54, wgpu::BindingResource::Sampler(&lin)),
        entry(94, tv(&one_v)),
        entry(8, tv(&shadow_all)),
        entry(9, wgpu::BindingResource::Sampler(&cmp)),
        entry(192, tv(&box_v)),
        entry(194, wgpu::BindingResource::Sampler(&lin)),
    ];
    let ds = |write, compare| wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(write), depth_compare: Some(compare), stencil: Default::default(), bias: Default::default() };
    let front = ds(true, wgpu::CompareFunction::Greater);
    let ms = wgpu::MultisampleState { count: 4, ..Default::default() };
    let look3 = towns::Look3 { g: &g, scene: &walls, fmt: hdr, depth: Some(front.clone()), ms };
    let homes = towns::Homes::new(&gpu, &look3).expect("buildings");
    let mut yards = yards::Yards::new(&gpu, &look3).expect("yards");
    yards.without_forest();
    let rooms = rooms::Rooms::new(&gpu, &look3, &homes);
    let fields = country::Country::new(&gpu, &look3);

    // ---- the ground, the sky and the figures
    let terrain = include_str!("terrain.wgsl");
    let ground_src = format!("{}\n{}\n{}", ground_reading(true, false), &terrain[terrain.find("struct SV").expect("the sky in terrain.wgsl")..], LOOK_WGSL);
    let gm = shader(&gpu, "look", &ground_src);
    let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3];
    let vertices = [Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vert>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs })];
    let targets = [Some(hdr.into())];
    let pipe = |vs: &str, fs: Option<&str>, buffers: &[Option<wgpu::VertexBufferLayout>], depth: wgpu::DepthStencilState| {
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(vs),
            layout: None,
            vertex: wgpu::VertexState { module: &gm, entry_point: Some(vs), compilation_options: Default::default(), buffers },
            primitive: Default::default(),
            depth_stencil: Some(depth),
            multisample: if fs.is_some() { ms } else { Default::default() },
            fragment: fs.map(|fs| wgpu::FragmentState { module: &gm, entry_point: Some(fs), compilation_options: Default::default(), targets: &targets }),
            multiview_mask: None,
            cache: None,
        })
    };
    let ground = pipe("vs_look", Some("fs_look"), &vertices, front.clone());
    let sky = pipe("vs_sky", Some("fs_sky"), &[], ds(false, wgpu::CompareFunction::GreaterEqual));
    let figure_pipe = pipe("vs_look", Some("fs_figure"), &vertices, front.clone());
    let figure_dark = pipe("vs_figure_casc", None, &vertices, ds(true, wgpu::CompareFunction::Less));
    let (mats, mat_tab) = materials(d, q);
    let mat_tab = ub(bytemuck::cast_slice(&mat_tab));
    let rel = ub(&[0u8; 8 * 16]);
    let nsm = ub(&[0u8; 3 * 64 + 4 * 16]);
    let depth_one = view_of(&tex(wgpu::TextureFormat::Depth32Float, 1, 1, 3, 1, 1, d2, read));
    let group = |p: &wgpu::RenderPipeline, e: &[wgpu::BindGroupEntry]| landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("look"), layout: &p.get_bind_group_layout(0), entries: e });
    let g0 = || entry(0, g.as_entire_binding());
    // the land cache of the game: it is what lays the streets and yards on the ground
    let inst = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: 1 << 20, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
    let site = site::Site::new(&gpu, &g, &inst);
    let ground_bg = group(&ground, &[&[
        g0(), entry(8, tv(&shadow_all)), entry(9, wgpu::BindingResource::Sampler(&cmp)), entry(11, none.as_entire_binding()), entry(23, none.as_entire_binding()),
        entry(33, tv(&mats[0])), entry(34, tv(&mats[1])), entry(35, wgpu::BindingResource::Sampler(&repeat)), entry(39, tv(&mats[2])), entry(47, mat_tab.as_entire_binding()),
        entry(52, tv(&box_v)), entry(53, tv(&box_v)), entry(54, wgpu::BindingResource::Sampler(&lin)), entry(74, tv(&none2)), entry(75, rel.as_entire_binding()),
        entry(89, tv(&depth_one)), entry(90, nsm.as_entire_binding()), entry(91, tv(&none2)), entry(94, tv(&one_v)), entry(192, tv(&box_v)), entry(194, wgpu::BindingResource::Sampler(&lin)),
        entry(195, tv(&one_v)), entry(196, wgpu::BindingResource::Sampler(&lin)),
    ][..], &site.entries(&[130, 131, 132, 133, 134, 135, 136, 137])[..]].concat());
    let sky_bg = group(&sky, &[g0()]);
    let figure_bg = group(&figure_pipe, &[g0(), entry(8, tv(&shadow_all)), entry(9, wgpu::BindingResource::Sampler(&cmp))]);
    let cascade_of: Vec<wgpu::Buffer> = (0..3u32).map(|k| ub(bytemuck::cast_slice(&[k, 0, 0, 0]))).collect();
    let figure_casc: Vec<_> = cascade_of.iter().map(|w| group(&figure_dark, &[g0(), entry(197, w.as_entire_binding())])).collect();

    // ---- the meshes
    let height = |p: DVec2| world::land_abs(p.x, p.y).0;
    let sheet = |at: Vec<Vert>, n: i32| {
        let w = 2 * n as u32 + 1;
        let ix: Vec<u32> = (0..w - 1).flat_map(|j| (0..w - 1).flat_map(move |i| { let k = j * w + i; [k, k + w, k + 1, k + 1, k + w, k + w + 1] })).collect();
        let b = |c: &[u8], u| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: c, usage: u });
        (b(bytemuck::cast_slice(&at), wgpu::BufferUsages::VERTEX), b(bytemuck::cast_slice(&ix), wgpu::BufferUsages::INDEX), ix.len() as u32)
    };
    let mesh = |mid: DVec2, step: f64, n: i32, down: f32| {
        let at: Vec<Vert> = (-n..=n).flat_map(|j| (-n..=n).map(move |i| (i, j))).map(|(i, j)| {
            let p = mid + DVec2::new(i as f64, j as f64) * step;
            let dx = (height(p + DVec2::new(0.5, 0.0)) - height(p - DVec2::new(0.5, 0.0))) as f32;
            let dz = (height(p + DVec2::new(0.0, 0.5)) - height(p - DVec2::new(0.0, 0.5))) as f32;
            Vert { p: [p.x as f32, height(p) - down, p.y as f32], n: Vec3::new(-dx, 1.0, -dz).normalize().into(), c: [0.0; 3] }
        }).collect();
        sheet(at, n)
    };
    // (where there is none it lies under the ground)
    let water = |mid: DVec2, step: f64, n: i32| {
        let at: Vec<Vert> = (-n..=n).flat_map(|j| (-n..=n).map(move |i| (i, j))).map(|(i, j)| {
            let p = mid + DVec2::new(i as f64, j as f64) * step;
            let (h, w) = world::land_abs(p.x, p.y);
            Vert { p: [p.x as f32, if w > h - 1.0 { w } else { h - 4.0 }, p.y as f32], n: [0.0, 1.0, 0.0], c: [1.0, 0.0, 0.0] }
        }).collect();
        sheet(at, n)
    };
    let mut grounds = vec![];
    if land.is_none() {
        grounds.extend([mesh(MID.as_dvec2(), 0.5, 240, 0.0), mesh(MID.as_dvec2(), 16.0, 128, 0.7)]);
    } else {
        // (what is coarse keeps under what is fine, and all of it under the city)
        let at = s.eye.0.round().as_dvec2();
        grounds.extend([mesh(at, 1.0, 200, 0.05), mesh(at, 8.0, 160, 1.6), mesh(at, 48.0, 140, 6.0), water(at, 3.0, 300)]);
    }
    let mut people = vec![];
    s.figures.iter().for_each(|f| figure(&mut people, f));
    let people_n = people.len() as u32;
    people.resize(people.len().max(3), Vert { p: [0.0; 3], n: [0.0; 3], c: [0.0; 3] });
    let people = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&people), usage: wgpu::BufferUsages::VERTEX });

    // ---- where to look from
    let at3 = |p: Vec2, up: f32| Vec3::new(p.x, height(p.as_dvec2()) + up, p.y);
    let house = t.solids.iter().find(|h| (h.at - s.focus.as_dvec2()).length() < 0.5);
    let made = house.and_then(|h| inside::make(h.k)).filter(|_| scene.starts_with("interior"));
    let focus = at3(s.focus, 0.0);
    let hips = focus + Vec3::Y * house.filter(|_| made.is_some()).map_or(0.9, |h| h.floor() - focus.y + 0.9);
    let mut above = above::Above::new(true);
    let shop = t.houses().iter().filter(|s| GOODS.contains(&view) && s.shop != towns::NO_SHOP).min_by(|a, b| towns::off(s.focus.as_dvec2(), a.at).length().total_cmp(&towns::off(s.focus.as_dvec2(), b.at).length()));
    // (one of the rooms of the city)
    let room = city.and_then(|_| houses::corner(view));
    let (eye, fwd, fov, cut) = match view {
        _ if room.is_some() => { let (a, b) = room.unwrap(); (a, (b - a).normalize(), 78.0, [[0.0; 4]; 2]) }
        _ if shop.is_some() => {
            let h = shop.unwrap();
            let r = inside::make(h.k).expect("a shop").plan.rooms[0];
            let at = |k: Vec2, up: f32| { let p = h.at + h.turn(r.lo + (r.hi - r.lo) * k).as_dvec2(); Vec3::new(p.x as f32, h.floor() + up, p.y as f32) };
            if view == "goods" {
                let from = at(Vec2::new(0.06, 0.94), 1.65);
                (from, (at(Vec2::new(0.75, 0.15), 0.8) - from).normalize(), 72.0, [[0.0; 4]; 2])
            } else {
                let hips = at(Vec2::new(0.5, 0.5), 0.9);
                above.restore(12.0);
                let o = inside::opened(h.k, 0);
                above.inside(Some(o), 1.0);
                above.inside(Some(o), 1.0);
                let eye = above.eye(hips);
                (eye, above.fwd(), above::FOV, above.cut(hips, h.floor(), eye))
            }
        }
        _ if city.is_some() => {
            let (from, c) = (at3(s.eye.0, s.eye.1), city.unwrap());
            (from, (at3(s.eye.2, c.3) - from).normalize(), c.4, [[0.0; 4]; 2])
        }
        "eye" | "kitchen" => match (made, house) {
            (Some(m), Some(h)) => {
                // in a corner of the largest room on the ground floor or of the kitchen, looking across it
                let size = |r: &houses::Room| (r.hi - r.lo).x * (r.hi - r.lo).y;
                let r = m.plan.rooms.iter().filter(|r| r.storey == 0 && (view == "eye" || r.what == houses::Use::Kitchen)).max_by(|a, b| size(a).total_cmp(&size(b))).expect("a room");
                let at = |k: Vec2, up: f32| { let p = h.place(r.lo + (r.hi - r.lo) * k) ; Vec3::new(p.x, h.floor() + up, p.y) };
                let from = at(Vec2::new(0.08, 0.90), 1.65);
                (from, (at(Vec2::new(0.70, 0.20), 0.75) - from).normalize(), 75.0, [[0.0; 4]; 2])
            }
            _ => {
                let from = at3(s.eye.0, s.eye.1);
                (from, (at3(s.eye.2, 1.5) - from).normalize(), pr.get("fov"), [[0.0; 4]; 2])
            }
        },
        _ => {
            above.restore(if view == "above" { 25.0 } else { s.wide.min(62.0) });
            // (the wide view goes farther back than the wheel of the game does)
            if view == "wide" {
                above.far = s.wide;
            }
            let eye = above.eye(hips);
            let cut = match house.filter(|_| made.is_some()) {
                Some(h) => {
                    above.inside(Some((h.k, 0)), 1.0);
                    above.cut(hips, h.floor(), eye)
                }
                None => [[0.0; 4]; 2],
            };
            (eye, above.fwd(), above::FOV, cut)
        }
    };
    let right = fwd.cross(Vec3::Y).normalize();
    let up = right.cross(fwd);
    let tan = (f32::to_radians(fov) * 0.5).tan();
    let aspect = W as f32 / H as f32;
    let vp = Mat4::from_cols((right / (tan * aspect)).extend(0.0), (up / tan).extend(0.0), Vec4::new(0.0, 0.0, 0.0, 0.1), fwd.extend(0.0)).transpose();

    // ---- what the card is told, as main.rs does
    let sun = pr.sun_dir().normalize();
    let lt = params::light(&pr, sun, eye.y);
    let mut gl: Globals = bytemuck::Zeroable::zeroed();
    (gl.vp_rel, gl.vpt_rel, gl.prev_rel) = (vp.to_cols_array_2d(), vp.to_cols_array_2d(), vp.to_cols_array_2d());
    gl.cam_pos = eye.extend(10.0).to_array();
    gl.cam_right = right.extend(tan * aspect).to_array();
    gl.cam_up = up.extend(tan).to_array();
    gl.cam_fwd = fwd.extend(H as f32).to_array();
    gl.sun = sun.extend(1e6).to_array();
    gl.sun_rad = lt.sun_rad.extend(landmap::maps().top).to_array();
    gl.amb_sky = lt.amb_sky.extend(lt.exposure).to_array();
    gl.amb_gnd = lt.amb_gnd.extend(0.0).to_array();
    gl.ms = lt.ms.extend(0.0).to_array();
    (gl.atmo0, gl.atmo1, gl.atmo2, gl.cloud_st) = params::frame_atmo(&pr, sun.y);
    for i in 0..params::NP {
        gl.p[i / 4][i % 4] = pr.v[i];
    }
    gl.year = [165.0, 0.0, 0.0, 0.0];
    gl.org = [eye.x.floor(), eye.z.floor(), eye.x.fract(), eye.z.fract()];
    gl.cut = cut;
    let (rl, ul) = (Vec3::Y.cross(sun).normalize(), sun.cross(Vec3::Y.cross(sun).normalize()));
    let flat = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero();
    for c in 0..3 {
        let (rr, zr) = (if city.is_some() { [45.0, 170.0, 650.0][c] } else { CASC_R[c] }, zr_of(CASC_R[c]));
        // (the first one is held close round what is looked at: these scenes are small)
        let (rr, cen) = if c == 0 { (if s.eye.1 > 10.0 { 90.0 } else { 45.0 }, focus) } else { (rr, eye + flat * rr * 0.25) };
        let row = |v: Vec3, k: f32, o: f32| (v * k).extend(o);
        let (r0, r1, r2) = (row(rl, 1.0 / rr, -rl.dot(cen) / rr), row(ul, 1.0 / rr, -ul.dot(cen) / rr), row(-sun, 0.5 / zr, (cen.dot(sun) + zr) * 0.5 / zr));
        gl.sm[c] = Mat4::from_cols(r0, r1, r2, Vec4::W).transpose().to_cols_array_2d();
        gl.sm_bias[c] = CASC_BIAS_M[c] * if c == 0 { 0.06 } else { 1.0 } / (2.0 * zr);
        gl.sm_r[c] = rr;
    }
    gl.sm_bias[3] = 1.0;
    q.write_buffer(&g, 0, bytemuck::bytes_of(&gl));
    // the whole of it, as far as the game keeps it round the camera: 1024 squares the first time, 128 after
    for _ in 0..26 {
        let mut e = d.create_command_encoder(&Default::default());
        site.update(q, &mut e, eye, 1.0);
        q.submit(Some(e.finish()));
    }
    d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    homes.pick(eye.as_dvec3(), vp, 8000.0);
    if let Some(c) = &fields {
        c.pick(q, eye.as_dvec3());
    }
    lamps::set_hour(hour as f32);
    if let Some(i) = house.filter(|_| made.is_some()).and_then(|h| h.inner) {
        lamps::sits_up(i.seed);
    }
    let lamps = lamps::Lamps::new(&gpu, &g, hdr, 4);
    lamps.prepare(q, eye);
    yards.pick(eye.as_dvec3(), vp, usize::MAX);
    // (new houses get their rooms a few at a time)
    let me = shop.map_or(s.focus.as_dvec2(), |h| h.at);
    let mut goods = creator::stage::Stage::default();
    for (_, k) in inside::near(me, 24.0) {
        if let (Some(m), Some(t)) = (inside::make(k), towns::get()) {
            goods.goods_of(k, &t.solids[k as usize], &m.plan);
        }
    }
    let from = world::to_local2(glam::DVec2::new(eye.x as f64, eye.z as f64));
    for _ in 0..80 {
        goods.models(Vec3::new(from.x, eye.y, from.y), 34.0, &mut rooms.others[0].borrow_mut());
        rooms.prepare(q, &homes, eye, vp, tan, me, cut);
    }

    // ---- shadows, the scene, the sky
    let mut e = d.create_command_encoder(&Default::default());
    let dark = |view, clear| Some(wgpu::RenderPassDepthStencilAttachment { view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store }), stencil_ops: None });
    for c in 0..3 {
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[], depth_stencil_attachment: dark(&cascades[c], 1.0), timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
        homes.shade(&mut p, c);
        if let Some(x) = &fields {
            x.shade(&mut p, c);
        }
        yards.shade(&mut p, c);
        p.set_pipeline(&figure_dark);
        p.set_bind_group(0, &figure_casc[c], &[]);
        p.set_vertex_buffer(0, people.slice(..));
        p.draw(0..people_n, 0..1);
    }
    {
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &msaa, depth_slice: None, resolve_target: Some(&scene_view), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })], depth_stencil_attachment: dark(&depth, 0.0), timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
        homes.draw(&mut p);
        rooms.draw(&mut p);
        homes.glass(&mut p);
        if let Some(x) = &fields {
            x.draw(&mut p);
        }
        yards.draw(&mut p);
        p.set_pipeline(&ground);
        p.set_bind_group(0, &ground_bg, &[]);
        for (v, i, n) in &grounds {
            p.set_vertex_buffer(0, v.slice(..));
            p.set_index_buffer(i.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(0..*n, 0, 0..1);
        }
        p.set_pipeline(&figure_pipe);
        p.set_bind_group(0, &figure_bg, &[]);
        p.set_vertex_buffer(0, people.slice(..));
        p.draw(0..people_n, 0..1);
        p.set_pipeline(&sky);
        p.set_bind_group(0, &sky_bg, &[]);
        p.draw(0..3, 0..1);
    }
    lamps.draw(d, &mut e, &depth, &scene_view);
    // the small life: smoke, leaves, insects, breath and dust, at a moment that is always the same
    let small = crate::motes::Motes::new(&gpu, hdr);
    let inside_of = house.filter(|_| made.is_some()).map(|h| h.k);
    let heads = s.figures.iter().map(|f| (at3(f.at, 1.62), Vec3::new(f.way.sin(), 0.0, f.way.cos()))).collect();
    // (a day early in October: leaves are coming down, and it is still warm enough for insects)
    // (two have walked across the wet grass, for the footprints)
    if scene == "people" {
        for k in 0..24 {
            let at = |who: u32, from: Vec2, way: Vec2| { let p = from + way * (k as f32 * 0.65) + Vec2::new(0.0, (k as f32 * 0.4).sin() * 0.3); (who, at3(p, 0.0)) };
            small.walk(88.0 + k as f32 * 0.5, &[at(0, MID + Vec2::new(-8.0, -6.6), Vec2::X), at(1, MID + Vec2::new(5.0, -9.0), Vec2::new(-0.93, 0.37))], 0.8, LOOK_WARMTH);
        }
    }
    small.tell(crate::motes::Now { hour: hour as f32, warmth: LOOK_WARMTH, mm: 800.0, inside: inside_of, heads, wet: 0.0, walkers: vec![] });
    small.draw(&gpu, &mut e, &depth, &scene_view, &crate::motes::View { crown: &|_, _| -1.0e9, time: 100.0, day: LOOK_DAY, eye, vp, fwd, rain: 0.0, wind: pr.get("wind"), sun, sun_rad: lt.sun_rad, amb: lt.amb_sky, exposure: lt.exposure, cut: Default::default() });
    q.submit(Some(e.finish()));
    last_pass(&gpu, &g, &depth, &scene_view, &display_view);

    // ---- to the file
    let bpr = (W * 4).next_multiple_of(256);
    let rb = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: (bpr * H) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut e = d.create_command_encoder(&Default::default());
    e.copy_texture_to_buffer(display.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &rb, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(H) } }, wgpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 });
    q.submit(Some(e.finish()));
    rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let m = rb.slice(..).get_mapped_range().unwrap();
    let px: Vec<u8> = (0..H).flat_map(|y| m[(y * bpr) as usize..(y * bpr + W * 4) as usize].iter().copied()).collect();
    studio::write_png(out, &px, W, H);
    let (things, triangles) = yards.counted();
    if let Some((c, e)) = &homes.city {
        let (draws, triangles) = e.counted(c);
        println!("the city: {draws} draws, {triangles} triangles, {:.1} MB", c.bytes() as f32 / 1048576.0);
    }
    println!("{scene}_{view}_{hour:02}: {out}, {:.0} s; yards {things} things, {triangles} triangles", t0.elapsed().as_secs_f32());
}
fn d2_view() -> wgpu::TextureViewDimension {
    wgpu::TextureViewDimension::D2
}
fn entry(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}
// what the game does with the frame after it is drawn: occlusion from the depth, bloom, tone curve (ssao.wgsl, blur.wgsl, post.wgsl)
fn last_pass(gpu: &Gpu, g: &wgpu::Buffer, depth: &wgpu::TextureView, scene: &wgpu::TextureView, display: &wgpu::TextureView) {
    let d = &gpu.device;
    let tex = |format, w: u32, h: u32, mips| d.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: mips, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] });
    let hdr = wgpu::TextureFormat::Rgba16Float;
    let ao_fmt = wgpu::TextureFormat::R8Unorm;
    let ao_half_fmt = wgpu::TextureFormat::Rg16Float;
    let ao = [tex(ao_half_fmt, W.div_ceil(2), H.div_ceil(2), 1).create_view(&Default::default()), tex(ao_fmt, W, H, 1).create_view(&Default::default())];
    let bloom = tex(hdr, W / 2, H / 2, 6);
    let bloom: Vec<_> = (0..6).map(|m| bloom.create_view(&wgpu::TextureViewDescriptor { base_mip_level: m, mip_level_count: Some(1), ..Default::default() })).collect();
    let mist = tex(hdr, 1, 1, 1).create_view(&Default::default());
    let lin = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
    let pipe = |m: &wgpu::ShaderModule, vs: &str, fs: &str, format, blend| {
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(fs),
            layout: None,
            vertex: wgpu::VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })] }),
            multiview_mask: None,
            cache: None,
        })
    };
    let blur = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("blur"), source: wgpu::ShaderSource::Wgsl(include_str!("blur.wgsl").into()) });
    let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
    let down = pipe(&blur, "vs_blur", "fs_down", hdr, None);
    let up = pipe(&blur, "vs_blur", "fs_up", hdr, Some(wgpu::BlendState { color: add, alpha: add }));
    let ssao = shader(gpu, "ao", include_str!("ssao.wgsl"));
    let ssao = pipe(&ssao, "vs_ao", "fs_ao", ao_half_fmt, None);
    let aoblur = shader(gpu, "ao blur", include_str!("ssaoblur.wgsl"));
    let aoblur = pipe(&aoblur, "vs_ao", "fs_blur", ao_fmt, None);
    let post = shader(gpu, "post", include_str!("post.wgsl"));
    let post = pipe(&post, "vs_post", "fs_post", wgpu::TextureFormat::Rgba8UnormSrgb, None);
    let tv = wgpu::BindingResource::TextureView;
    let group = |p: &wgpu::RenderPipeline, e: &[wgpu::BindGroupEntry]| landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("look"), layout: &p.get_bind_group_layout(0), entries: e });
    let from = |p: &wgpu::RenderPipeline, v: &wgpu::TextureView| group(p, &[entry(0, wgpu::BindingResource::TextureView(v)), entry(1, wgpu::BindingResource::Sampler(&lin))]);
    let mut e = d.create_command_encoder(&Default::default());
    let mut pass = |view: &wgpu::TextureView, p: &wgpu::RenderPipeline, bg: &wgpu::BindGroup, load| {
        let mut r = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
        r.set_pipeline(p);
        r.set_bind_group(0, bg, &[]);
        r.draw(0..3, 0..1);
    };
    let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
    pass(&ao[0], &ssao, &group(&ssao, &[entry(0, g.as_entire_binding()), entry(40, tv(depth))]), wgpu::LoadOp::Clear(wgpu::Color::WHITE));
    pass(&ao[1], &aoblur, &group(&aoblur, &[entry(40, tv(depth)), entry(41, tv(&ao[0])), entry(42, wgpu::BindingResource::Sampler(&d.create_sampler(&Default::default())))]), wgpu::LoadOp::Clear(wgpu::Color::WHITE));
    for i in 0..bloom.len() {
        pass(&bloom[i], &down, &from(&down, if i == 0 { scene } else { &bloom[i - 1] }), clear);
    }
    for i in (1..bloom.len()).rev() {
        pass(&bloom[i - 1], &up, &from(&up, &bloom[i]), wgpu::LoadOp::Load);
    }
    pass(&mist, &down, &from(&down, scene), clear); // (mist is off: post.wgsl still asks for the picture of it)
    let bg = group(&post, &[entry(0, g.as_entire_binding()), entry(30, tv(scene)), entry(31, wgpu::BindingResource::Sampler(&lin)), entry(32, tv(&bloom[0])), entry(38, tv(&bloom[3])), entry(41, tv(&ao[1])), entry(96, tv(&mist))]);
    pass(display, &post, &bg, clear);
    gpu.queue.submit(Some(e.finish()));
}
