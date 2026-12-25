// The layout of a village where there is no ground at all to build on
use super::*;

// sea everywhere: not one house has ground to stand on. The layout has to end all the same
#[test]
fn a_town_without_room_is_laid_out_all_the_same() {
    let n = 4096;
    let height = ((-40.0 - crate::ground::LW_LOW) / crate::ground::LW_STEP) as u16;
    let none = || Field::new(1, 0.0);
    let land = Land { high: Field::new(n, -40.0), wet: none(), crop: none(), site: none(), coast: vec![], river: vec![], warm: none(), rain: none(), tint: vec![], way: none(), steep: none(), dug: vec![], seed: 1, levels: vec![[height, 0]; n * n], nodes: vec![0; n * n] };
    let need = [((5.0, 4.0), 0); 3];
    let p = plan(&land, (900.0, 900.0), 7, &need, &[], &Taken::default());
    assert_eq!(p.plots.len(), need.len());
    assert!(!land.bears(&p.plots[0]), "the test has to be without room");
}
