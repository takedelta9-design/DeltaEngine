// `treeworld speed` (speed.bat): what a picture costs on this computer, for one player and for two. No window, nothing is saved, nobody hears
// anything; it ends by itself. Somebody stands and walks along the street before a house in the middle of the largest town, seen from behind, by
// day and by night, once seen from above and once without FSR; then a second one comes, first to the same street and then three kilometres off.
// The picture is made exactly as the game makes it (seat.rs, frame_two).
// What came of it: out/speed.txt. --w --h --scale as ever; WARM and SHOTS (seconds, pictures) for a quick look.
use super::*;
use glam::{DVec2, Vec2};
use seat::{Seat, Table, Wish};

const DT: f32 = 1.0 / 60.0;
const FAR: f64 = 3000.0; // so far off the second one stands in the end
#[derive(Clone, Copy, PartialEq)]
enum Second {
    None,
    Here,
    Away,
}
impl Second {
    fn who(self) -> &'static str {
        if self == Second::None { "1 player" } else { "2 players" }
    }
}
struct Look {
    name: &'static str,
    second: Second,
    hour: f64,
    walks: bool,
    over: bool,
    fsr: bool,
}
const fn look(name: &'static str, second: Second, hour: f64, walks: bool) -> Look {
    Look { name, second, hour, walks, over: false, fsr: true }
}
const LOOKS: [Look; 8] = [
    look("noon", Second::None, 12.4, false),
    look("walks", Second::None, 12.4, true),
    Look { over: true, ..look("from above", Second::None, 12.4, false) },
    Look { fsr: false, ..look("no FSR", Second::None, 12.4, false) },
    look("night", Second::None, 23.0, false),
    look("walk", Second::Here, 12.4, true),
    look("night", Second::Here, 23.0, false),
    look("3 km apart", Second::Away, 12.4, true),
];
// what one of LOOKS came to
struct Row {
    look: &'static Look,
    parts: Vec<(&'static str, f64)>, // ms of the graphics card
    ms: Vec<f32>, // from one picture to the next, sorted
    cpu: f32,     // of it the program itself, until the picture is handed over
    people: usize,
    mb: Option<f64>, // what the program has on the card
}

struct Go<'a> {
    r: &'a mut Renderer,
    st: studio::Studio,
    sc: creator::Scene,
    me: Seat,
    other: Option<Box<Seat>>,
    npcs: npc::NpcManager,
    folk: folk::Folk,
    wild: wild::Wild,
    p: Params,
    n: u32,
    time: f32,
    eyes: Option<Vec2>, // for a film: seen with their own eyes, turned that much to the side and up
    keep: bool,         // the picture is wanted
    told: Vec<String>,  // what the screen is to say
}
impl Go<'_> {
    // one picture, as `go` in main.rs makes it
    fn picture(&mut self, wish: [Wish; 2]) {
        if self.n % 30 == 0 {
            let (e, a) = folk::sun(self.folk.hour());
            self.p.set("sun_elev", e);
            self.p.set("sun_azim", a);
        }
        self.n += 1;
        self.time += DT;
        self.r.set_params(&self.p);
        self.r.sun.set(self.p.sun_dir());
        let came = Table { me: &mut self.me, other: &mut self.other, sc: &mut self.sc, st: &self.st, npcs: &mut self.npcs, folk: &mut self.folk }.step(wish, false, DT);
        self.told.extend(came.says.into_iter().map(|s| s.1));
        let cam = self.see();
        let mut two = None;
        if seat::turn(&mut self.me, &mut self.other, &mut self.sc, &mut self.npcs) {
            two = Some(self.see());
            seat::turn(&mut self.me, &mut self.other, &mut self.sc, &mut self.npcs);
        }
        *self.r.moved.borrow_mut() = (self.sc.stage.taken.clone(), self.sc.stage.grown_now());
        let guest = self.npcs.guest.iter().map(|g| g.scene.world_hips());
        let people: Vec<Vec3> = std::iter::once(self.sc.world_hips()).chain(guest).chain(self.npcs.npcs.iter().map(|n| n.scene.world_hips())).collect();
        self.wild.step(self.r, cam.pos, cam.fwd, &people, DT);
        lamps::set_hour(self.folk.hour());
        doings::tick(self.folk.hour(), std::iter::once(&cam).chain(&two).map(|c| world::to_abs2(Vec2::new(c.pos.x, c.pos.z))).collect());
        lamps::tell(|| self.folk.homes_now());
        let player = Some((&self.sc, &self.st));
        match &two {
            Some(two) => self.r.frame_two([&cam, two], self.time, 1500000.0, self.keep, player, Some(&mut self.npcs), DT),
            None => self.r.frame_with_npcs(&cam, self.time, true, true, 1500000.0, self.keep, player, Some(&mut self.npcs), DT),
        };
    }
    fn see(&mut self) -> Cam {
        let mut cam = self.me.see(Some(&self.sc), DT);
        if let Some(turn) = self.eyes {
            let f = Vec2::from_angle(self.me.yaw + turn.x) * turn.y.cos();
            cam = Cam { pos: self.sc.world_head() + Vec3::new(f.x, 0.0, f.y) * 0.35, fwd: Vec3::new(f.x, turn.y.sin(), f.y) };
        }
        let (me, sc) = (&mut self.me, &self.sc);
        me.above.inside(inside::at(sc.place, sc.act.ground()).map(|i| inside::opened(i.0, i.1)), DT);
        self.r.eye(me.who, |r| {
            r.fov.set(if me.over() { above::FOV } else { 0.0 });
            r.focus.set(Some(world::to_abs2(sc.place)));
            r.cut.set(if me.over() { me.above.cut(sc.world_hips(), sc.act.ground(), cam.pos) } else { Default::default() });
        });
        cam
    }
    // before that door, and the camera looks down the street
    fn go_to(&mut self, (at, along): (DVec2, Vec2)) {
        self.sc.place_world(world::to_local2(at), along.x.atan2(along.y));
        self.me.behind(&self.sc);
        self.me.yaw = along.y.atan2(along.x);
    }
    // the second one is put down there; the first time they are made
    fn second(&mut self, at: (DVec2, Vec2)) {
        if self.other.is_none() {
            let mut s = creator::Scene::second(&self.sc.stock(), 11, None);
            let cg = self.st.make_char_gpu(&s.d);
            s.seated(&self.st, &cg);
            self.npcs.join(&mut self.sc, s, cg);
            self.other = Some(Box::new(Seat::new(1, above::Above::new(self.me.above.on))));
        }
        for _ in 0..2 {
            seat::turn(&mut self.me, &mut self.other, &mut self.sc, &mut self.npcs);
            if self.me.who == 1 {
                self.go_to(at);
            }
        }
    }
}

pub fn run(r: &mut Renderer, start: Params) {
    let (Some(b), Some(w)) = (towns::people(), towns::get()) else { return println!("this world has no towns") };
    let env = |k: &str, usual: f32| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(usual);
    let (warm, shots) = (env("WARM", 12.0), env("SHOTS", 300.0) as usize);
    let place = &b.places[(0..b.places.len()).filter(|p| b.places[*p].to > b.today).max_by_key(|p| b.places[*p].pop).unwrap()];
    let mid = DVec2::new(place.at.0 as f64, place.at.1 as f64);
    let mut homes: Vec<_> = w.solids.iter().filter(|s| s.inner.is_some()).map(|s| (towns::off(s.at, mid).length(), s)).filter(|s| s.0 < 400.0).collect();
    homes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let before = |s: &towns::Solid| (s.at + s.turn(paths::door(inside::make(s.k).unwrap()).unwrap().1 * 1.3).as_dvec2(), s.along);
    let Some(one) = homes.first().map(|s| before(s.1)) else { return println!("nobody lives in the middle of the largest town") };
    // a door some way down the street, and dry land three kilometres off
    let near = homes.iter().map(|s| before(s.1)).min_by_key(|p| ((towns::off(p.0, one.0).length() - 25.0).abs() * 10.0) as i64).unwrap();
    let away = (0..64).map(|k| one.0 + DVec2::from_angle(k as f64 * 2.4) * FAR).find(|p| { let (bed, water) = world::land_abs(p.x, p.y); bed > water.max(1.0) + 1.0 && towns::clear(world::to_local2(*p), 3.0) }).unwrap_or(one.0 + DVec2::X * FAR);
    world::set_org(world::org_near(one.0));
    let Some((sc, st)) = creator::Scene::new_world(r.gpu.clone(), r.rw, r.rh, None) else { return println!("no player") };
    let head = format!(
        "{}\n{}, {} people, in {}\n{} x {}, drawn at {} x {}; rays {}, FSR {}, pictures on things {}\n",
        r.gpu.name, place.name, place.pop, landmap::dir(), r.w, r.h, r.rw, r.rh, if r.rays.on { "on" } else { "off" }, if r.taa.fsr_on() { "on" } else { "off" },
        if tex::HALF.load(std::sync::atomic::Ordering::Relaxed) { "at half their width" } else { "whole" }
    );
    println!("{head}");
    let mut g = Go { r, st, sc, me: Seat::new(0, above::Above::new(false)), other: None, npcs: Default::default(), folk: Default::default(), wild: Default::default(), p: start, n: 0, time: 3.0, eyes: None, keep: false, told: vec![] };
    g.go_to(one);
    let mut rows: Vec<Row> = vec![];
    for (k, look) in LOOKS.iter().enumerate() {
        let fsr = g.r.taa.fsr.as_ref();
        if !look.fsr && fsr.is_none() {
            continue;
        }
        fsr.filter(|f| f.on.get() != look.fsr).inspect(|f| f.switch());
        println!("{} of {}: {}, {}", k + 1, LOOKS.len(), look.second.who(), look.name);
        g.folk.clock = look.hour;
        g.me.above.on = look.over;
        match look.second {
            Second::None => {}
            Second::Here => g.second(near),
            Second::Away => g.second((away, Vec2::X)),
        }
        // the town comes to life, what is needed is loaded
        let t0 = Instant::now();
        while t0.elapsed().as_secs_f32() < warm * if k == 0 { 2.0 } else { 1.0 } {
            g.picture([Wish::default(); 2]);
        }
        // there and back, so that they end where they began
        let walk = |i: usize| [Wish { ahead: if !look.walks { 0.0 } else if i < shots / 2 { 1.0 } else { -1.0 }, ..Default::default() }; 2];
        g.r.set_live(true);
        for i in 0..shots + 20 {
            if i == 20 {
                *g.r.prof.live.borrow_mut() = Default::default();
            }
            g.r.prof.arm(&g.r.gpu, true, true, DT);
            g.picture(walk(i));
        }
        g.r.prof.arm(&g.r.gpu, false, true, DT);
        let parts = g.r.prof.live.borrow().parts.iter().filter(|x| x.name != prof::IDLE_GAP).map(|x| (x.name, x.sum / x.n.max(1) as f64)).collect();
        // and once more without the marks: they cost something themselves
        let (mut ms, mut cpu) = (vec![], 0.0);
        for i in 0..shots + 20 {
            let t = Instant::now();
            g.picture(walk(i));
            if i >= 20 {
                let all = t.elapsed().as_secs_f32() * 1000.0;
                ms.push(all);
                cpu += all - g.r.prof.waited.get();
            }
        }
        g.r.set_live(false);
        ms.sort_by(f32::total_cmp);
        let mb = g.r.gpu.device.generate_allocator_report().map(|a| a.total_reserved_bytes as f64 / 1e6);
        rows.push(Row { look, parts, cpu: cpu / ms.len().max(1) as f32, ms, people: g.npcs.npcs.len(), mb });
    }
    let t = format!("{head}{}", table(&rows));
    println!("\n{t}");
    match std::fs::create_dir_all("out").and_then(|_| std::fs::write("out/speed.txt", &t)) {
        Ok(()) => println!("written to out/speed.txt"),
        Err(e) => println!("out/speed.txt could not be written: {e}"),
    }
}
// HOLDS=1: what lies in the memory of the card, by its names, the largest first
fn holds(gpu: &crate::Gpu) {
    let Some(r) = gpu.device.generate_allocator_report() else { return println!("HOLDS nothing is said about it") };
    let mut by: std::collections::HashMap<&str, (u64, u32)> = Default::default();
    for a in &r.allocations {
        let e = by.entry(a.name.as_str()).or_default();
        *e = (e.0 + a.size, e.1 + 1);
    }
    let mut l: Vec<_> = by.into_iter().collect();
    l.sort_by_key(|e| std::cmp::Reverse(e.1.0));
    println!("HOLDS {} MB in use, {} MB taken from the card", r.total_allocated_bytes >> 20, r.total_reserved_bytes >> 20);
    l.iter().take(45).for_each(|e| println!("HOLDS {:6} MB {:5} x {}", e.1.0 >> 20, e.1.1, e.0));
}
// `treeworld townfilm <list>`: walks through the city with everybody who is about, as one sees it, in out/town_<name>.mp4. A line of the list:
// name, spot of plans.rs or a room (`houses::ROOMS`), hour, seconds, metres a second (0, 1.4 or more), and how far the eyes turn from the left to the right, in degrees. Behind them
// `drives` or `seat`: they get into what stands parked there and drive it, seen from behind or from the seat
pub fn film(r: &mut Renderer, start: Params, list: &str) {
    use std::io::Write;
    let Some(t) = downtown::get() else { return println!("no city in this world") };
    world::set_org(world::org_near(t.org));
    let Some((sc, st)) = creator::Scene::new_world(r.gpu.clone(), r.rw, r.rh, None) else { return println!("no player") };
    let mut g = Go { r, st, sc, me: Seat::new(0, above::Above::new(false)), other: None, npcs: Default::default(), folk: Default::default(), wild: Default::default(), p: start, n: 0, time: 3.0, eyes: None, keep: false, told: vec![] };
    for l in std::fs::read_to_string(list).expect("no list").lines().filter(|l| !l.trim().is_empty()) {
        let w: Vec<&str> = l.split_whitespace().collect();
        let n = |k: usize, usual: f32| w.get(k).and_then(|x| x.parse::<f32>().ok()).unwrap_or(usual);
        let (hour, secs, pace, turn) = (n(2, 12.0), n(3, 8.0), n(4, 1.4), n(5, 0.0).to_radians());
        // (a spot of plans.rs, or one of the rooms: indoors.rs)
        let room = crate::houses::corner(w[1]);
        let (from, _, to, ..) = plans::spot(&t.city, if room.is_some() { "street" } else { w[1] });
        let (a, z) = room.map_or((Vec2::from(from), Vec2::from(to)), |(p, q)| { let at = |v: Vec3| (glam::DVec2::new(v.x as f64, v.z as f64) - t.org).as_vec2(); (at(p), at(q)) });
        g.go_to((t.org + a.as_dvec2(), (z - a).normalize()));
        if let Some((p, _)) = room {
            let way = z - a;
            g.sc.place_world_high(world::to_local2(t.org + a.as_dvec2()), way.x.atan2(way.y), p.y - 1.62);
        }
        g.folk.clock = hour as f64;
        g.eyes = Some(Vec2::new(-turn * 0.5, 0.03));
        // (the town comes to life first)
        let t0 = Instant::now();
        while t0.elapsed().as_secs_f32() < 14.0 {
            g.picture([Wish::default(); 2]);
        }
        let drives = matches!(w.get(6), Some(&"drives" | &"seat"));
        let mut guide = None;
        if drives {
            let Some((at, way, make)) = roads::with(|r| r.stand_near(a, 160.0, &|_| true)) else { println!("nothing is parked near {}", w[1]); continue };
            g.eyes = None;
            g.go_to((at, way));
            (0..20).for_each(|_| g.picture([Wish::default(); 2]));
            let on = roads::gets_on(&mut g.me, &mut g.sc);
            (0..80).for_each(|_| g.picture([Wish::default(); 2]));
            if w[6] == "seat" { g.me.ride.iter_mut().for_each(|r| r.inside = true) }
            guide = roads::with(|r| r.guide(0));
            println!("DRIVES a {}: got on {on}, sits {:.1}, a way {}", make.sort().name, roads::with(|r| r.on(0)), guide.is_some());
        }
        let mut ff = std::process::Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", g.r.w, g.r.h), "-r", "30", "-i", "-", "-c:v", "libx264", "-preset", "fast", "-crf", "20", "-pix_fmt", "yuv420p", "-movflags", "+faststart", &format!("out/town_{}.mp4", w[0])])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .expect("ffmpeg");
        let mut pipe = ff.stdin.take().unwrap();
        let all = (secs * 60.0) as i32;
        for f in 0..all {
            let k = f as f32 / all as f32;
            g.eyes = (!drives).then(|| Vec2::new(turn * (k * k * (3.0 - 2.0 * k) - 0.5), 0.03));
            g.keep = f % 2 == 0;
            let (wheel, gas) = guide.as_mut().and_then(|g| roads::with(|r| r.steers(0, g))).unwrap_or_default();
            g.picture([Wish { ahead: (pace > 0.0) as u32 as f32, slowly: pace < 2.0, wheel, gas, ..Default::default() }; 2]);
            if g.keep {
                pipe.write_all(&g.r.frame_pixels()).unwrap();
            }
        }
        g.keep = false;
        drop(pipe);
        ff.wait().unwrap();
        println!("traffic {:?}, {} vehicles shown", roads::with(|r| r.count()), fleet::with(|f| f.seen().count()));
        if std::env::var("HOLDS").is_ok() {
            holds(&g.r.gpu);
        }
        println!("FILM {}: {} people about, {:.1} m gone", w[0], g.npcs.npcs.len(), towns::off(world::to_abs2(g.sc.place), t.org + a.as_dvec2()).length());
    }
}
fn table(rows: &[Row]) -> String {
    let mut o = String::new();
    let mut row = |name: &str, v: Vec<String>| o += &format!("{name:<24}{}\n", v.iter().map(|s| format!("{s:>11}")).collect::<String>());
    row("", rows.iter().map(|r| r.look.second.who().to_string()).collect());
    row("", rows.iter().map(|r| r.look.name.to_string()).collect());
    let mean = |r: &Row| r.ms.iter().sum::<f32>() / r.ms.len().max(1) as f32;
    row("a picture, ms", rows.iter().map(|r| format!("{:.1}", mean(r))).collect());
    row("pictures a second", rows.iter().map(|r| format!("{:.0}", 1000.0 / mean(r).max(0.001))).collect());
    row("the slowest of 100, ms", rows.iter().map(|r| r.ms.get(r.ms.len() * 99 / 100).map_or("-".into(), |m| format!("{m:.1}"))).collect());
    row("the card works, ms", rows.iter().map(|r| format!("{:.1}", r.parts.iter().map(|x| x.1).sum::<f64>())).collect());
    row("the program works, ms", rows.iter().map(|r| format!("{:.1}", r.cpu)).collect());
    row("memory of the card, GB", rows.iter().map(|r| r.mb.map_or("-".into(), |m| format!("{:.2}", m / 1000.0))).collect());
    row("townspeople about", rows.iter().map(|r| r.people.to_string()).collect());
    row("", vec![]);
    row("the card's work, ms", vec![]);
    let of = |r: &Row, k: &str| r.parts.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1);
    let mut names: Vec<&str> = vec![];
    rows.iter().flat_map(|r| &r.parts).for_each(|p| if !names.contains(&p.0) { names.push(p.0) });
    let most = |k: &str| rows.iter().map(|r| of(r, k)).fold(0.0, f64::max);
    names.sort_by(|a, b| most(b).total_cmp(&most(a)));
    let (large, small) = names.split_at(names.iter().position(|k| most(k) < 0.15).unwrap_or(names.len()));
    for k in large {
        row(k, rows.iter().map(|r| format!("{:.2}", of(r, k))).collect());
    }
    if !small.is_empty() {
        row(&format!("{} smaller ones", small.len()), rows.iter().map(|r| format!("{:.2}", small.iter().map(|k| of(r, k)).sum::<f64>())).collect());
    }
    o
}

#[test]
fn speed_table() {
    let row = |k: f64, mb| Row { look: &LOOKS[0], parts: vec![("ground", 2.0 * k), ("people", k), ("wind", 0.01)], ms: vec![4.0, 5.0, 9.0], cpu: 1.5, people: 17, mb };
    let t = table(&[row(1.0, Some(4430.0)), row(3.0, None)]);
    println!("{t}");
    assert!(t.contains("4.43") && t.contains("1 smaller ones") && t.find("ground").unwrap() < t.find("people   ").unwrap());
    assert!(t.lines().find(|l| l.starts_with("the card works")).unwrap().ends_with("9.0"));
}

// ---------------------------------------------------------------- a day of somebody, with what the screen says
// the user interface over a picture that is done
struct Over { ug: crate::ui_gpu::UiRenderer, st: crate::ui_kit::UiState, pads: crate::gamepad::Gamepads, under: wgpu::Texture, target: wgpu::Texture, rb: wgpu::Buffer }
impl Over {
    fn new(gpu: &crate::Gpu, (w, h): (u32, u32)) -> Over {
        let tex = |format, usage| gpu.device.create_texture(&wgpu::TextureDescriptor { label: Some("film ui"), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[] });
        let under = tex(wgpu::TextureFormat::Rgba8UnormSrgb, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        let target = tex(wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC);
        let ug = crate::ui_gpu::UiRenderer::new(gpu, wgpu::TextureFormat::Rgba8Unorm, &under.create_view(&Default::default()), (w, h));
        let rb = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: ((w * 4).next_multiple_of(256) * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        Over { ug, st: crate::ui_kit::UiState::new(), pads: crate::gamepad::Gamepads::new(), under, target, rb }
    }
    fn on(&mut self, gpu: &crate::Gpu, px: &[u8], now: f32, f: impl FnOnce(&mut crate::ui_kit::UiCtx)) -> Vec<u8> {
        let (w, h) = (self.under.width(), self.under.height());
        for t in [&self.under, &self.target] {
            gpu.queue.write_texture(t.as_image_copy(), px, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        }
        let inp = crate::ui_kit::UiInput { mouse: (-1.0, -1.0), mouse_down: false, mouse_pressed: false, mouse_released: false, right_pressed: false, wheel_y: 0.0, dt: 1.0 / 30.0, now, grabbed: true };
        let mut ctx = crate::ui_kit::UiCtx::begin(&mut self.st, &mut self.ug, &self.pads, inp, w as f32, h as f32);
        f(&mut ctx);
        let (quads, blur) = ctx.finish();
        let bpr = (w * 4).next_multiple_of(256);
        let mut e = gpu.device.create_command_encoder(&Default::default());
        self.ug.render(gpu, &mut e, &self.target.create_view(&Default::default()), w, h, [1.0, 1.0, 1.0 / w as f32, 1.0 / h as f32], &quads, blur);
        e.copy_texture_to_buffer(self.target.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &self.rb, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(h) } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        gpu.queue.submit(Some(e.finish()));
        self.rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        crate::wait(gpu);
        let o = { let m = self.rb.slice(..).get_mapped_range().unwrap(); (0..h as usize).flat_map(|y| m[y * bpr as usize..y * bpr as usize + w as usize * 4].to_vec()).collect() };
        self.rb.unmap();
        o
    }
}
// `treeworld dayfilm <list> [file]`: whoever is played in a new game, at home, in shops and at work, as the player sees it. A line of the list:
//   do home|shop|eat|work <the beginning of what is chosen>   walk <seconds>   clock <hour of the day>   page <seconds>
pub fn day_film(r: &mut Renderer, start: Params, list: &str, to: &str) {
    use std::io::Write;
    let (Some(b), Some(w), Some(me)) = (towns::people(), towns::get(), today::me(0)) else { return println!("nobody is played in this world") };
    let (at, way, high) = family::wakes(me).expect("they have a home");
    let home = folk::numbers().0[&b.home(me)];
    world::set_org(world::org_near(at));
    let Some((sc, st)) = creator::Scene::new_world(r.gpu.clone(), r.rw, r.rh, None) else { return println!("no player") };
    let mut g = Go { r, st, sc, me: Seat::new(0, above::Above::new(false)), other: None, npcs: Default::default(), folk: Default::default(), wild: Default::default(), p: start, n: 0, time: 3.0, eyes: None, keep: false, told: vec![] };
    println!("DAY {}, {} years old, at home {high:.1} m up", b.called(me), b.age(me, b.today));
    let mut over = Over::new(&g.r.gpu, (g.r.w, g.r.h));
    let mut ff = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", g.r.w, g.r.h), "-r", "30", "-i", "-", "-c:v", "libx264", "-preset", "fast", "-crf", "20", "-pix_fmt", "yuv420p", "-movflags", "+faststart", to])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("ffmpeg");
    let mut pipe = ff.stdin.take().unwrap();
    let mut page = family::Family::new();
    // so many seconds of it, seen or not
    let mut goes = |g: &mut Go, secs: f32, wish: Wish, seen: bool, page: &mut family::Family| {
        for f in 0..(secs * 60.0) as i32 {
            g.keep = seen && f % 2 == 0;
            g.picture([wish; 2]);
            if g.keep {
                let (cam, fov) = (Cam { pos: g.me.pos, fwd: (g.me.focus - g.me.pos).normalize_or(Vec3::Z) }, g.p.get("fov"));
                let px = g.r.frame_pixels();
                let (gpu, vp) = (g.r.gpu.clone(), crate::ui_kit::Rect::new(0.0, 0.0, g.r.w as f32, g.r.h as f32));
                for t in g.told.drain(..) {
                    over.st.toast_to(0, t, crate::ui_kit::PLAYER_COLORS[0], g.time);
                }
                let (me, sc, npcs, folk) = (&mut g.me, &g.sc, &g.npcs, &g.folk);
                let px = over.on(&gpu, &px, g.time, |ui| {
                    if page.open {
                        page.draw(ui, vp, Default::default());
                    } else {
                        seat::part_of(ui, vp, me, sc, npcs, folk, &cam, fov);
                    }
                });
                pipe.write_all(&px).unwrap();
            }
        }
    };
    let still = Wish::default();
    let mut there = u32::MAX;
    for l in std::fs::read_to_string(list).expect("no list").lines().filter(|l| !l.trim().is_empty()) {
        let (what, rest) = l.trim().split_once(' ').unwrap_or((l.trim(), ""));
        let n = rest.parse::<f32>().unwrap_or(4.0);
        match what {
            "clock" => {
                g.folk.clock = (g.folk.clock / 24.0).floor() * 24.0 + n as f64 + if (g.folk.hour()) > n { 24.0 } else { 0.0 };
                let t0 = Instant::now();
                while t0.elapsed().as_secs_f32() < 40.0 && !today::known(g.folk.day()) {
                    today::tick(g.folk.day());
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
            "walk" => goes(&mut g, n, Wish { ahead: 1.0, slowly: true, ..still }, true, &mut page),
            "page" => {
                page.died();
                page.turn(g.folk.day(), 0);
                goes(&mut g, n, still, true, &mut page);
                page = family::Family::new();
            }
            "do" => {
                let (place, says) = rest.split_once(' ').expect("do <where> <what>");
                // where that can be done: at home, or in the nearest such place
                let mut l: Vec<_> = match place {
                    "home" => vec![&w.solids[home as usize]],
                    "work" => today::mine(0).and_then(|m| folk::numbers().1.get(&m.job)).map(|k| &w.solids[*k as usize]).into_iter().collect(),
                    _ => w.solids.iter().filter(|s| towns::off(s.at, at).length() < 500.0 && match inside::make(s.k).and_then(|m| m.plan.wares) {
                        Some(crate::facades::Wares::Table) => place == "eat",
                        Some(crate::facades::Wares::Food | crate::facades::Wares::Bread | crate::facades::Wares::Mixed) => place == "shop" || place == "ask" && folk::numbers().1.values().any(|k| *k == s.k),
                        _ => false,
                    }).collect(),
                };
                l.sort_by(|a, b| towns::off(a.at, at).length().total_cmp(&towns::off(b.at, at).length()));
                let mut done = false;
                for h in l.into_iter().take(60) {
                    let Some(spots) = folk::spots(h.k) else { continue };
                    for s in spots.iter() {
                        let (q, f) = (h.at + h.turn(s.stand).as_dvec2(), h.turn(s.face));
                        world::set_org(world::org_near(q));
                        g.sc.place_world_high(world::to_local2(q), f.x.atan2(f.y), h.floor() + s.storey as f32 * h.inner.unwrap().high);
                        g.me.behind(&g.sc);
                        (g.me.yaw, g.me.pitch, g.me.orbit_dist) = (f.y.atan2(f.x) + 0.5, -0.22, 2.6);
                        if there != h.k {
                            goes(&mut g, 6.0, still, false, &mut page); // (the rooms are made, and those who live there)
                            there = h.k;
                        } else {
                            goes(&mut g, 0.7, still, false, &mut page);
                        }
                        let Some(k) = daily::spot(0, &g.sc, &g.folk).and_then(|x| x.offers.iter().position(|o| o.line.starts_with(says))) else { continue };
                        println!("DAY {}: {l}", g.folk.time(), l = says);
                        goes(&mut g, 1.6, still, true, &mut page);
                        g.table_press();
                        goes(&mut g, 0.7, still, true, &mut page);
                        // (who stands there is in the list as well)
                        let k = g.me.talk.thing.as_ref().and_then(|x| x.offers.iter().position(|o| o.line.starts_with(says))).unwrap_or(k);
                        for _ in 0..k {
                            g.me.talk.step(1);
                            goes(&mut g, 0.35, still, true, &mut page);
                        }
                        goes(&mut g, 0.8, still, true, &mut page);
                        g.me.talk.choose();
                        goes(&mut g, 0.2, still, true, &mut page);
                        while g.me.talk.doing.is_some() {
                            goes(&mut g, 0.2, still, true, &mut page);
                        }
                        let up = if g.sc.settle.is_some() { 3.6 } else { 1.2 };
                        goes(&mut g, up, still, true, &mut page);
                        done = true;
                        break;
                    }
                    if done {
                        break;
                    }
                }
                if !done {
                    println!("DAY nowhere to do that: {rest}");
                }
            }
            _ => println!("DAY what is `{l}`?"),
        }
    }
    drop(goes);
    drop(pipe);
    ff.wait().unwrap();
    println!("DAY written to {to}");
}
impl Go<'_> {
    fn table_press(&mut self) {
        Table { me: &mut self.me, other: &mut self.other, sc: &mut self.sc, st: &self.st, npcs: &mut self.npcs, folk: &mut self.folk }.press("E", seat::Press::Use, self.time);
    }
}
