// A small world on level land, by the same rules as every other: one town that began in 1857, looked at in 1890
use super::*;
use std::sync::OnceLock;

fn land() -> &'static Land {
    static L: OnceLock<Land> = OnceLock::new();
    L.get_or_init(|| {
        let n = 4096;
        let height = ((40.0 - crate::ground::LW_LOW) / crate::ground::LW_STEP) as u16;
        let all = |n: usize, v: f32| Field { n, v: vec![v; n * n] };
        Land { high: all(n, 40.0), wet: all(n, 0.0), crop: all(N, 0.6), site: all(N, 1.0), coast: vec![false; N * N], river: vec![true; N * N], warm: all(N, 11.0), rain: all(N, 800.0), tint: vec![[0.1, 0.2, 0.05, 0.5]; N * N], way: all(1024, 1.0), steep: all(N, 0.0), dug: vec![0; N * N], seed: 7, levels: vec![[height, 0]; n * n], nodes: vec![0; n * n] }
    })
}
// how it stands on the evening before New Year 1890
fn world() -> Sim<'static> {
    static W: OnceLock<Vec<u8>> = OnceLock::new();
    let kept = W.get_or_init(|| {
        let mut s = Sim::new(land());
        s.year = 1857 - FIRST + 1;
        s.regions.push(Region { at: (900.0, 1200.0), folk: 0, first: 0, pop: 0, wealth: 1.0, harvest: 1.0 });
        let day = s.now() + 120;
        let id = s.found((900.0, 1200.0), 0, NONE, 0, day);
        let mut d = s.dice(0x1a2d, 0, 0);
        s.ship(id, 0, 150, day, &mut d);
        s.this_year();
        while s.year < 1890 - FIRST { s.goes_on() }
        s.keep()
    });
    Sim::again(land(), kept).unwrap()
}
#[test]
fn a_small_world() {
    let t = std::time::Instant::now();
    let s = world();
    println!("{} people in {} homes, {} businesses, {:.0} years' pay, {:.1} s", s.living.len(), s.homes.iter().filter(|h| h.to == ALIVE).count(), s.firms.iter().filter(|f| f.to == ALIVE).count(), s.money(), t.elapsed().as_secs_f32());
    assert!(s.living.len() > 100, "{} people", s.living.len());
}
