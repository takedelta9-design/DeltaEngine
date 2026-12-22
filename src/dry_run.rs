// A whole world is loaded, entered and drawn on a device that is none: wgpu checks every list of data, every pipeline and every call, as it does
// with a card, but nothing is compiled or drawn. Finds what the shaders alone cannot show (shader_check.rs): that the program gives them what they ask for.
//   cargo test --release dry_run -- --nocapture            world 42; WORLD=worlds/<seed> another one, RAYS=0 without ray tracing
use super::*;
use std::cell::Cell;
use std::sync::atomic::{Ordering, Ordering::Relaxed};
// A test that sets this gets no card, and only that test: they run beside each other, each on a thread of its own, and one that draws needs
// the card while the others need none. (Used like an AtomicBool; init_gpu reads it on the thread that asks)
pub struct Switch;
pub static ON: Switch = Switch;
thread_local!(static NO_CARD: Cell<bool> = const { Cell::new(false) });
impl Switch {
    pub fn store(&self, on: bool, _: Ordering) {
        NO_CARD.set(on);
    }
    pub fn load(&self, _: Ordering) -> bool {
        NO_CARD.get()
    }
}

// what one test switches off is not off for the one beside it
#[test]
fn no_card_for_one_test_only() {
    ON.store(true, Relaxed);
    assert!(ON.load(Relaxed));
    assert!(!std::thread::spawn(|| ON.load(Relaxed)).join().unwrap(), "another test would draw into nothing");
}

#[test]
fn dry_run() {
    needs!(Assets, Library);
    ON.store(true, Relaxed);
    let t0 = Instant::now();
    let gpu = init_gpu();
    assert!(gpu.name.contains("Noop"), "this would be a real card: {}", gpu.name);
    // All that is wrong, each once. Not counted: the lists for the rays have the size 0 here, and wgpu does not build what has no size
    let wrong = std::sync::Arc::new(std::sync::Mutex::new(std::collections::BTreeSet::<String>::new()));
    let w2 = wrong.clone();
    gpu.device.on_uncaptured_error(std::sync::Arc::new(move |e| {
        let s = e.to_string();
        if !(s.contains("Tlas") && s.contains("is used before it is built")) {
            w2.lock().unwrap().insert(s);
        }
    }));
    let (w, h) = (1600u32, 900u32);
    let early = Early::new(&gpu);
    let dir = std::env::var("WORLD").unwrap_or_else(|_| "assets/world/42".into());
    landmap::choose(dir.clone());
    // FROM=x,z: a game that goes on there, the way the program begins one (main.rs)
    let from: Option<Vec<f64>> = std::env::var("FROM").ok().map(|s| s.split(',').map(|x| x.parse().unwrap()).collect());
    if let Some(p) = &from {
        grove::choose([p[0] as f32, p[1] as f32]);
        world::set_org(world::org_near(glam::DVec2::new(p[0], p[1])));
    }
    let r = build_with(gpu.clone(), Some(early), w, h, &trees_here(), Params::default(), false, None);
    println!("{dir} loaded after {:.0} s, rays {}", t0.elapsed().as_secs_f32(), r.rays.on);
    // the right one: its highest place is in what the game reads
    let k = std::fs::read(format!("{dir}/height.bin")).unwrap().chunks_exact(4).map(|b| u16::from_le_bytes([b[0], b[1]])).max().unwrap();
    assert_eq!(landmap::maps().h.iter().map(|h| h[0]).max().unwrap(), k, "the maps are those of another world");
    let drawn = |x: u32| (x as f32 * drawn_share()).round() as u32;
    let mut player = creator::Scene::new_world(gpu.clone(), drawn(w), drawn(h), None).expect("somebody");
    let at = from.map_or(glam::Vec2::new(3.0, 5.0), |p| world::to_local2(glam::DVec2::new(p[0], p[1])));
    player.0.place_world(at, 0.4);
    player.0.stage.lay_out(at, 0.4);
    let (mut npcs, mut wild) = (npc::NpcManager::default(), wild::Wild::default());
    for k in 0..4 {
        let cam = Cam { pos: Vec3::new(at.x, terrain_h(at.x, at.y) + 2.2, at.y - 3.5), fwd: Vec3::new(0.1, -0.15, 1.0).normalize() };
        player.0.step_world(1.0 / 60.0);
        wild.step(&r, cam.pos, cam.fwd, &[player.0.world_hips()], 1.0 / 60.0);
        r.frame_with_npcs(&cam, k as f32 / 60.0, true, true, 1500000.0, false, Some((&player.0, &player.1)), Some(&mut npcs), 1.0 / 60.0);
    }
    println!("four pictures after {:.0} s", t0.elapsed().as_secs_f32());
    // saved, and gone on with by somebody else: all things are there again, and it can be drawn
    {
        player.0.stage.items[3].place = creator::goods::Place::In(0);
        creator::act::hands::put_back(&mut player.0, 0, &[]);
        creator::act::hands::put_back(&mut player.0, 6, &[1]);
        let s = saves::Save::of("1", "42", 100.0, [1.0, 0.0, 3.0], &r, &wild, &Default::default(), &Params::default(), &player.0);
        let b = saves::Save::read(&s.text()).expect("it can be read");
        let mut next = creator::Scene::new_world(gpu.clone(), drawn(w), drawn(h), Some(b.person.clone())).expect("somebody");
        let p = world::to_local2(glam::DVec2::new(b.at[0], b.at[1]));
        assert!(p.distance(player.0.place) < 0.01, "{p} is not {}", player.0.place);
        next.0.place_world(p, b.at[2] as f32);
        b.sky(&r, &mut wild);
        b.things(&mut next.0);
        for k in 0..3 {
            let cam = Cam { pos: Vec3::new(p.x, terrain_h(p.x, p.y) + 2.2, p.y - 3.5), fwd: Vec3::new(0.1, -0.15, 1.0).normalize() };
            next.0.step_world(1.0 / 60.0);
            *r.moved.borrow_mut() = (next.0.stage.taken.clone(), next.0.stage.grown_now());
            r.frame_with_npcs(&cam, 1.0 + k as f32 / 60.0, true, true, 1500000.0, false, Some((&next.0, &next.1)), Some(&mut npcs), 1.0 / 60.0);
        }
        let places = |s: &creator::Scene| s.stage.items.iter().map(|i| (i.kind.name, i.place)).collect::<Vec<_>>();
        assert_eq!(places(&player.0), places(&next.0));
        let far = player.0.stage.items.iter().zip(&next.0.stage.items).filter(|(a, _)| a.loose()).map(|(a, b)| a.at.distance(b.at)).fold(0.0, f32::max);
        println!("saved and gone on at {:.1} {:.1}: {} things, {} in the text, the farthest lies {far:.3} m off", b.at[0], b.at[1], next.0.stage.items.len(), s.text().len());
        assert!(far < 0.3 && b.person == next.0.text());
    }
    // the world from above while it is loaded
    let name = dir.rsplit('/').next().unwrap();
    let format = wgpu::TextureFormat::Bgra8Unorm;
    if let Some(mut m) = making::Making::kept(&gpu, format, name) {
        let t = gpu.device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[] });
        let v = t.create_view(&Default::default());
        let mut n = 0;
        while !m.told() && n < 5000 {
            m.step(&gpu, 1.0 / 60.0, n as f32 / 600.0);
            let mut e = gpu.device.create_command_encoder(&Default::default());
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &v, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })], ..Default::default() });
            atlas::Under::draw(&m, &gpu, &mut p, w as f32, h as f32);
            drop(p);
            gpu.queue.submit(Some(e.finish()));
            n += 1;
        }
        assert!(m.told(), "its story does not come to an end");
        println!("its story takes {:.1} s at ten seconds of loading, ends with: {} / {}", n as f32 / 60.0, m.when, m.what);
    }
    let wrong = wrong.lock().unwrap();
    for w in wrong.iter() {
        println!("WRONG {w}");
    }
    assert!(wrong.is_empty(), "{} things are wrong", wrong.len());
    println!("RESULT dry run ok, {:.0} s", t0.elapsed().as_secs_f32());
}
