// Every program of the world for the graphics card, read and checked without one (naga, which wgpu uses as well): cargo test --release programs
use super::*;

#[test]
fn programs_are_sound() {
    let pc = include_str!("propscom.wgsl");
    let fc = include_str!("floracom.wgsl");
    let tn = include_str!("treesnear.wgsl");
    let occl = include_str!("occl.wgsl");
    let sea = include_str!("searead.wgsl");
    let far = far_ground();
    let grounds = [ground_text(true), ground_text(false), plain_text()];
    let near = far_ground_with(true, false);
    macro_rules! w { ($f:literal) => { include_str!($f) }; }
    let world: Vec<(&str, Vec<&str>)> = vec![
        ("terrain", vec![&grounds[0]]),
        ("terrain inland", vec![&grounds[1]]),
        ("terrain plain", vec![&grounds[2]]),
        ("tilemax", vec![&near, w!("tilemax.wgsl")]),
        ("tree", vec![w!("tree.wgsl")]),
        ("grass", vec![GROUND, w!("grass.wgsl")]),
        ("homes and rooms", vec![w!("build.wgsl"), w!("homes.wgsl"), w!("finish.wgsl"), w!("rooms.wgsl")]),
        ("country", vec![w!("country.wgsl")]),
        ("city streets", vec![w!("city.wgsl"), w!("streets.wgsl")]),
        ("city things", vec![w!("city.wgsl"), w!("kit.wgsl")]),
        ("city buildings", vec![w!("city.wgsl"), w!("facade.wgsl")]),
        ("vehicles", vec![w!("city.wgsl"), w!("cars.wgsl")]),
        ("yards", vec![w!("build.wgsl"), w!("homes.wgsl"), w!("finish.wgsl"), w!("rooms.wgsl"), w!("yards.wgsl")]),
        ("bird", vec![sea, w!("treewind.wgsl"), w!("bird.wgsl")]),
        ("flocks", vec![w!("flock.wgsl")]),
        ("small life", vec![w!("motes.wgsl")]),
        ("beast pictures", vec![w!("beastfar.wgsl")]),
        ("flora place", vec![&far, tn, fc, w!("floragen.wgsl")]),
        ("flora pick", vec![fc, w!("floracull.wgsl")]),
        ("flora", vec![fc, w!("flora.wgsl")]),
        ("flora impostors", vec![pc, fc, w!("flora.wgsl"), w!("floraimp.wgsl")]),
        ("flora bake", vec![pc, fc, w!("flora.wgsl"), w!("florabake.wgsl")]),
        ("bounce light", vec![GROUND, w!("gi.wgsl")]),
        ("shadow", vec![w!("shadow.wgsl")]),
        ("gen", vec![w!("gen.wgsl")]),
        ("cull", vec![occl, w!("cull.wgsl")]),
        ("scull", vec![w!("scull.wgsl")]),
        ("land light", vec![w!("landlight.wgsl")]),
        ("grasscull", vec![GROUND, w!("grasspatch.wgsl"), occl, w!("grasscull.wgsl")]),
        ("grassgen", vec![GROUND, w!("grasspatch.wgsl"), w!("grassgen.wgsl")]),
        ("cmap", vec![w!("cmap.wgsl")]),
        ("cgen", vec![w!("cgen.wgsl")]),
        ("inf", vec![w!("inf.wgsl")]),
        ("mesh", vec![w!("treewind.wgsl"), w!("mesh.wgsl")]),
        ("clouds", vec![w!("cloud.wgsl")]),
        ("occlusion map", vec![w!("hiz.wgsl")]),
        ("ao", vec![w!("ssao.wgsl")]),
        ("ao blur", vec![w!("ssaoblur.wgsl")]),
        ("mist", vec![w!("mist.wgsl")]),
        ("mist blur", vec![w!("mistblur.wgsl")]),
        ("post", vec![w!("post.wgsl")]),
        ("near trees", vec![w!("neartree.wgsl")]),
        ("sea", vec![w!("ocean.wgsl")]),
        ("props place", vec![&far, tn, pc, w!("propsgen.wgsl")]),
        ("props pick", vec![occl, pc, w!("propscull.wgsl")]),
        ("props", vec![pc, w!("props.wgsl")]),
        ("near sky", vec![w!("propsao.wgsl")]),
        ("loose wood", vec![pc, w!("propsdrift.wgsl")]),
        ("prop impostors", vec![pc, w!("props.wgsl"), w!("propsimp.wgsl")]),
        ("props bake", vec![pc, w!("propsbake.wgsl")]),
        ("relief cache", vec![&far, tn, w!("relief.wgsl")]),
        ("surf", vec![GROUND, w!("shore.wgsl")]),
        ("spray", vec![w!("spray.wgsl")]),
        ("land cache", vec![&far, tn, w!("site.wgsl")]),
        ("taa", vec![w!("taa.wgsl")]),
        ("motion", vec![w!("motion.wgsl")]),
        ("ground mesh", vec![GROUND, w!("tess.wgsl")]),
        ("underwater", vec![sea, w!("underwater.wgsl")]),
        ("rain", vec![w!("rain.wgsl")]),
        ("lamps", vec![w!("lamps.wgsl")]),
    ];
    let (f1, f2) = (far_ground_with(true, false), far_ground_with(false, true));
    let mut all: Vec<(String, String)> = vec![];
    for rays in [false, true] {
        for (n, p) in world.iter().map(|(n, p)| (*n, p.join("\n"))).chain([("far", format!("{f1}\n{}", w!("far.wgsl"))), ("finf", format!("{f2}\n{}", w!("finf.wgsl")))]) {
            all.push((format!("{n}{}", if rays { " (rays)" } else { "" }), shader_text(&p, rays)));
        }
    }
    all.push(("rt_gi".into(), shader_text(w!("rt_gi.wgsl"), true)));
    all.push(("rt_refl".into(), shader_text(&format!("{sea}\n{}", w!("rt_refl.wgsl")), true)));
    all.push(("rt_sun".into(), shader_text(w!("rt_sun.wgsl"), true)));
    for (n, t) in [("birdshade", w!("birdshade.wgsl")), ("map", w!("map.wgsl")), ("atlas", w!("atlas.wgsl")), ("npc_imp", w!("npc_imp.wgsl")), ("trail", w!("trail.wgsl")), ("rt_clouds", w!("rt_clouds.wgsl")), ("blur", w!("blur.wgsl")), ("human in the studio", w!("human.wgsl"))] {
        all.push((n.into(), t.into()));
    }
    for z in [false, true] {
        all.push((format!("human in the world {z}"), daylight::human(z)));
        all.push((format!("in hand {z}"), format!("{}\n{}", daylight::human(z), w!("inhand.wgsl"))));
    }
    let bad: Vec<String> = std::thread::scope(|s| {
        let h: Vec<_> = all
            .chunks(all.len().div_ceil(8))
            .map(|c| {
                s.spawn(move || {
                    let mut bad = vec![];
                    for (n, t) in c {
                        match naga::front::wgsl::parse_str(t) {
                            Err(e) => bad.push(format!("== {n}\n{}", e.emit_to_string(t))),
                            Ok(m) => match naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m) {
                                Err(e) => bad.push(format!("== {n}\n{}", e.emit_to_string(t))),
                                // what each program reads and writes: the bind groups made for it must hold exactly that
                                Ok(info) if std::env::var("BINDINGS").is_ok() => {
                                    for (i, e) in m.entry_points.iter().enumerate() {
                                        let mut b: Vec<(u32, u32)> = m.global_variables.iter().filter(|(h, _)| !info.get_entry_point(i)[*h].is_empty()).filter_map(|(_, g)| g.binding).map(|b| (b.group, b.binding)).collect();
                                        b.sort();
                                        println!("@ {n} / {}: {b:?}", e.name);
                                    }
                                }
                                Ok(_) => {}
                            },
                        }
                    }
                    bad
                })
            })
            .collect();
        h.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    // and the blocks of numbers both sides share are as large here as there
    let size = |t: &str, name: &str| {
        let m = naga::front::wgsl::parse_str(t).unwrap();
        let mut l = naga::proc::Layouter::default();
        l.update(m.to_ctx()).unwrap();
        let h = m.types.iter().find(|(_, t)| t.name.as_deref() == Some(name)).unwrap_or_else(|| panic!("no struct {name}")).0;
        l[h].size as usize
    };
    let one = |n: &str| all.iter().find(|a| a.0 == n).unwrap().1.as_str();
    let pairs = [("G", size(one("gen"), "G"), std::mem::size_of::<Globals>()), ("ImpG", size(one("npc_imp"), "ImpG"), std::mem::size_of::<npc_imp::ImpG>()), ("Day", size(one("human in the world true"), "Day"), std::mem::size_of::<daylight::Day>()), ("Building", size(one("homes and rooms"), "Building"), towns::BUILDING), ("House", size(one("homes and rooms"), "House"), rooms::HOUSE), ("Opening", size(one("homes and rooms"), "Opening"), std::mem::size_of::<[u32; 4]>())];
    for (n, gpu, cpu) in pairs {
        println!("{n}: {gpu} bytes there, {cpu} here");
        assert!(gpu == cpu, "{n} differs");
    }
    for (k, n) in ["terrain plain", "terrain plain (rays)"].into_iter().enumerate() {
        let m = naga::front::wgsl::parse_str(one(n)).unwrap();
        let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap();
        let mut b: Vec<u32> = vec![];
        for (i, e) in m.entry_points.iter().enumerate().filter(|e| e.1.name != "fs_sky") {
            let _ = e;
            b.extend(m.global_variables.iter().filter(|(h, _)| !info.get_entry_point(i)[*h].is_empty()).filter_map(|(_, g)| g.binding.map(|b| b.binding)).filter(|b| *b < 210));
        }
        b.sort();
        b.dedup();
        assert_eq!(b, PLAIN_USES[k], "{n} reads something else than PLAIN_USES says");
    }
    println!("{} programs, {} wrong\n{}", all.len(), bad.len(), bad.join("\n"));
    assert!(bad.is_empty());
}

// The driver puts every function in at every place it is called from, and that makes the big programs slow to compile. This says how large a
// program becomes that way and which functions are to blame: WEIGH="terrain inland" cargo test --release programs_weigh -- --nocapture
#[test]
fn programs_weigh() {
    let Ok(want) = std::env::var("WEIGH") else { return };
    let src = match std::env::var("WEIGH_FILE") {
        Ok(f) => std::fs::read_to_string(f).unwrap(),
        _ if want.contains("plain") => shader_text(&plain_text(), true),
        _ => shader_text(&ground_text(!want.contains("inland")), true),
    };
    let m = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
    use std::collections::HashMap;
    type Calls = HashMap<naga::Handle<naga::Function>, usize>;
    fn calls(b: &naga::Block, o: &mut Calls) {
        use naga::Statement as S;
        for s in b.iter() {
            match s {
                S::Call { function, .. } => *o.entry(*function).or_default() += 1,
                S::Block(b) => calls(b, o),
                S::If { accept, reject, .. } => {
                    calls(accept, o);
                    calls(reject, o);
                }
                S::Switch { cases, .. } => cases.iter().for_each(|c| calls(&c.body, o)),
                S::Loop { body, continuing, .. } => {
                    calls(body, o);
                    calls(continuing, o);
                }
                _ => {}
            }
        }
    }
    let own: Vec<(naga::Handle<naga::Function>, usize, Calls)> = m.functions.iter().map(|(h, f)| { let mut c = Calls::new(); calls(&f.body, &mut c); (h, f.expressions.len(), c) }).collect();
    let mut total: HashMap<naga::Handle<naga::Function>, usize> = HashMap::new();
    own.iter().for_each(|(h, n, c)| { let t = n + c.iter().map(|(f, k)| total[f] * k).sum::<usize>(); total.insert(*h, t); });
    let entry = m.entry_points.iter().find(|e| e.name == std::env::var("WEIGH_AT").unwrap_or("fs_terrain".into())).expect("no such entry point");
    let mut c = Calls::new();
    calls(&entry.function.body, &mut c);
    // how often each is put in, from the top down
    let mut times: HashMap<naga::Handle<naga::Function>, usize> = c;
    for (h, _, c) in own.iter().rev() {
        let t = times.get(h).copied().unwrap_or(0);
        c.iter().for_each(|(f, k)| *times.entry(*f).or_default() += t * k);
    }
    let name = |h: naga::Handle<naga::Function>| m.functions[h].name.clone().unwrap_or_default();
    let all = entry.function.expressions.len() + own.iter().map(|(h, n, _)| n * times.get(h).copied().unwrap_or(0)).sum::<usize>();
    println!("{want}: {all} expressions once all is put in");
    let mut l: Vec<_> = own.iter().map(|(h, n, _)| (*h, *n, times.get(h).copied().unwrap_or(0))).filter(|x| x.2 > 0).collect();
    l.sort_by_key(|x| std::cmp::Reverse(total[&x.0] * x.2));
    println!("{:<22} {:>6} {:>8} {:>10} {:>6}", "with what it calls", "times", "each", "all", "%");
    l.iter().take(45).for_each(|x| println!("{:<22} {:>6} {:>8} {:>10} {:>5.1}", name(x.0), x.2, total[&x.0], total[&x.0] * x.2, (total[&x.0] * x.2) as f32 * 100.0 / all as f32));
    l.sort_by_key(|x| std::cmp::Reverse(x.1 * x.2));
    println!("\nalone");
    l.iter().take(30).for_each(|x| println!("{:<22} {:>6} {:>8} {:>10} {:>5.1}", name(x.0), x.2, x.1, x.1 * x.2, (x.1 * x.2) as f32 * 100.0 / all as f32));
}
