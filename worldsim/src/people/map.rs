// The whole land from above, one point for every 64 metres, for the map in the game: map.bin, as graphics cards read it (BC1), each size followed by
// the next smaller one. First the land as it would be without people (4096 points across), then the light on it alone (2048), for the fields.
// It comes from the land only, so it is made once.
use super::*;

pub const SIDE: usize = 4096;
pub const SIZES: [(usize, usize); 2] = [(SIDE, 6), (SIDE / 2, 5)]; // the largest, and how many
pub fn bytes() -> usize {
    SIZES.iter().map(|(n, k)| (0..*k).map(|i| (n >> i) * (n >> i) / 2).sum::<usize>()).sum()
}
pub fn write(land: &Land, dir: &Path) -> std::io::Result<()> {
    let file = dir.join("map.bin");
    if std::fs::metadata(&file).is_ok_and(|m| m.len() as usize == bytes()) {
        return Ok(());
    }
    let n = SIDE;
    let at = |i: usize| middle(i, n);
    let on = |f: &Field, p: (f32, f32)| { let k = f.n as f32 / LONG; f.line(p.0 * k - 0.5, p.1 * k - 0.5) };
    let part = |j: usize| Field { n: N, v: land.tint.iter().map(|t| t[j]).collect() };
    let tint = [part(0), part(1), part(2), part(3)];
    let ground: Vec<look::Rgb> = (0..n * n).into_par_iter().map(|i| {
        let p = at(i);
        let (a, b) = land.high.slope((i % n) as i32, (i / n) as i32);
        let (steep, z) = (a.hypot(b), land.high.v[i].max(0.0));
        let t = on(&land.warm, p) - 0.0065 * z;
        let rough = fbm(p.0 / LONG, p.1 / LONG, 512, 4, 0.65, land.seed + 60);
        let mut g = look::open(t, on(&land.rain, p), steep);
        let full = (on(&tint[3], p) + rough * 0.45).clamp(0.0, 1.0) * (1.0 - step(0.5, 0.95, steep));
        g = look::mix(g, [on(&tint[0], p), on(&tint[1], p), on(&tint[2], p)].map(|v| v.max(0.0) * (0.95 + rough * 0.45)), full);
        g = look::mix(g, [0.85, 0.88, 0.92], step(-5.0, -9.0, t) * 0.9);
        // (the rivers are lines of their own there)
        look::mix(g, [0.030, 0.10, 0.17], if land.wet.v[i] >= 1.0 { 0.95 } else { 0.0 })
    }).collect();
    let scene = |g: &[look::Rgb]| look::draw_near(&look::Scene { high: &land.high, level: 0.0, ground: g, ice: None, lava: None, edge: None }, 1.0);
    let mut o: Vec<u8> = Vec::with_capacity(bytes());
    let half = |px: &[[u8; 4]]| -> Vec<[u8; 4]> {
        let m = (px.len() as f64).sqrt() as usize;
        (0..m * m / 4).into_par_iter().map(|i| { let (x, y) = (i % (m / 2) * 2, i / (m / 2) * 2); std::array::from_fn(|k| ((px[y * m + x][k] as u32 + px[y * m + x + 1][k] as u32 + px[(y + 1) * m + x][k] as u32 + px[(y + 1) * m + x + 1][k] as u32 + 2) / 4) as u8) }).collect()
    };
    for (which, (side, many)) in SIZES.iter().enumerate() {
        let mut px = if which == 0 { scene(&ground) } else { scene(&vec![[0.26; 3]; n * n]) };
        while px.len() > side * side {
            px = half(&px);
        }
        for k in 0..*many {
            if k > 0 {
                px = half(&px);
            }
            o.extend(look::pack(&px));
        }
    }
    std::fs::write(dir.join("map.new"), o)?;
    std::fs::rename(dir.join("map.new"), file)
}
