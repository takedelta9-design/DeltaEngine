// What the keys do to the person, in numbers: every key is pressed standing, walking, running, crouched and in the air, and what
// is played then is written down (cargo test --release keys_ -- --nocapture).
use super::*;
use crate::creator::Scene;
use glam::Vec2;

const DT: f32 = 1.0 / 60.0;

pub(crate) struct Try {
    pub(crate) sc: Scene,
    pub(crate) _st: studio::Studio,
    pub(crate) spot: Vec2,
    last: String,
    prev: Option<Vec<Vec3>>,
    was: Option<(Vec3, Vec3)>, // the hips, and how far they went in the picture before
    pub(crate) t: f32,
    pub(crate) pops: Vec<(f32, f32, String)>,
    pub(crate) look: Option<Vec3>,
    soles: Option<([(Vec2, f32); 2], [bool; 2])>,
    pub(crate) slid: (f32, f32, f32), // metres feet on the ground slid, the fastest of it, when
    pub(crate) log: bool,
    pub(crate) seen: Vec<(f32, String)>,
}
impl Try {
    pub(crate) fn new() -> Try {
        dry_run::ON.store(true, std::sync::atomic::Ordering::Relaxed); // never on the graphics card: nothing is drawn here
        set_world(&Params::default());
        let gpu = init_gpu();
        let (sc, _st) = Scene::new_world(gpu, 64, 64, None).expect("creator scene");
        // the flattest dry place near the middle
        let mut best = (f32::MAX, Vec2::ZERO);
        for k in 0..6000 {
            let (rad, an) = ((k as f32).sqrt() * 8.0, k as f32 * 2.3999632);
            let p = Vec2::new(rad * an.cos(), rad * an.sin());
            let h = terrain_h(p.x, p.y);
            if !(6.0..200.0).contains(&h) {
                continue;
            }
            let rough = (0..24).map(|i| { let a = i as f32 * 0.2618; let r = if i % 2 == 0 { 8.0 } else { 18.0 }; (terrain_h(p.x + r * a.cos(), p.y + r * a.sin()) - h).abs() / r }).fold(0.0f32, f32::max);
            if rough < best.0 {
                best = (rough, p);
            }
        }
        println!("flat place {:.0?}, slope {:.3}", best.1, best.0);
        Try { sc, _st, spot: best.1, last: String::new(), prev: None, was: None, t: 0.0, pops: vec![], look: None, soles: None, slid: (0.0, 0.0, 0.0), log: true, seen: vec![] }
    }
    pub(crate) fn begin(&mut self, what: &str) {
        println!("\n== {what}");
        self.sc.place_world(self.spot, 0.0);
        (self.t, self.prev, self.look, self.soles) = (-1.0, None, None, None);
        (self.last, self.log) = (String::new(), false);
        self.go(Vec2::ZERO, None, 1, 1.0);
        self.log = true;
        self.pops.clear();
        self.slid = (0.0, 0.0, 0.0);
        self.seen.clear();
    }
    // somebody has put them somewhere else: nothing of what was counts
    pub(crate) fn fresh(&mut self) {
        (self.t, self.prev, self.was, self.look, self.soles) = (-0.5, None, None, None, None);
        (self.last, self.log) = (String::new(), false);
        self.seen.clear();
    }
    pub(crate) fn go(&mut self, go: Vec2, face: Option<f32>, gait: usize, secs: f32) {
        for _ in 0..(secs / DT).round() as usize {
            let look = self.look.unwrap_or(Vec3::Z);
            self.sc.set_world_steer(go, face, gait, (self.sc.world_hips() - look * 3.6, look));
            self.sc.step_world(DT);
            self.t += DT;
            let q = self.sc.world_trace();
            // how far a joint goes in one picture, against the hips
            let hips = self.sc.world_hips();
            let now: Vec<Vec3> = self.sc.world_joints().into_iter().map(|p| p - hips).collect();
            // and all of the body at once: one picture that goes much farther than the one before it
            let gone = self.was.map_or(Vec3::ZERO, |w| hips - w.0);
            if let Some(w) = self.was {
                let jerk = gone.distance(w.1);
                if jerk > 0.05 {
                    self.pops.push((self.t, jerk / DT, format!("the whole body ({:.0} cm), {}", jerk * 100.0, q.clip)));
                }
            }
            self.was = Some((hips, gone));
            if let Some(was) = &self.prev {
                let (k, pop) = now.iter().zip(was).map(|(a, b)| a.distance(*b) / DT).enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                if pop > 9.0 {
                    self.pops.push((self.t, pop, format!("{}, {}", ["head", "left hand", "right hand", "left foot", "right foot", "left elbow", "right elbow", "left knee", "right knee"][k], q.clip)));
                }
            }
            self.prev = Some(now);
            let soles = self.sc.world_soles();
            if let Some(was) = self.soles {
                for k in 0..2 {
                    // the ball of it lies on the ground
                    if was.1[k] && q.down[k] && was.0[k].1.max(soles[k].1) < 0.045 {
                        let d = was.0[k].0.distance(soles[k].0);
                        self.slid.0 += d;
                        if d / DT > self.slid.1 {
                            (self.slid.1, self.slid.2) = (d / DT, self.t);
                        }
                    }
                }
            }
            self.soles = Some((soles, q.down));
            let s = format!("{:<9} {:<12} {}{}{}", q.doing, q.state, q.clip.trim_start_matches("MOB1_"), if q.crouch { "  [crouch]" } else { "" }, if q.body == "anim" { String::new() } else { format!("  body: {}", q.body) });
            if s != self.last {
                if self.log {
                    println!("  {:5.2} s  {s}", self.t);
                }
                self.seen.push((self.t, s.clone()));
                self.last = s;
            }
        }
    }
    pub(crate) fn end(&mut self) {
        println!("  feet slid {:.0} cm, fastest {:.1} m/s at {:.2} s", self.slid.0 * 100.0, self.slid.1, self.slid.2);
        if !self.pops.is_empty() {
            let m = self.pops.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            println!("  ! {} pictures with a joint faster than 9 m/s, worst {:.0} m/s at {:.2} s in {}", self.pops.len(), m.1, m.0, m.2);
        }
    }
    pub(crate) fn hips(&self) -> f32 {
        self.sc.world_hips().y - self.sc.act_ground()
    }
}

// A town is far from the middle of the world, so a test that lives in one has to move where the simulation counts from (world::set_org). That
// is one place for the whole program: tests running beside it would find other ground under their people. So it runs in a program of its own.
// True: this is that program, go on
pub(crate) fn alone(name: &str) -> bool {
    const MARK: &str = "TEST_ALONE";
    if std::env::var_os(MARK).is_some() {
        return true;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap()).args([name, "--exact", "--nocapture"]).env(MARK, "1").output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    print!("{said}");
    eprint!("{}", String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && said.contains("1 passed"), "{name} did not pass in a program of its own");
    false
}

#[test]
fn keys_what_they_play() {
    needs!(Assets);
    let mut t = Try::new();
    let (z, f) = (Vec2::ZERO, Vec2::Y);
    t.begin("C standing, 3 s, C again");
    let h0 = t.hips();
    t.sc.world_crouch();
    t.go(z, None, 1, 3.0);
    println!("  hips {:.2} -> {:.2} m", h0, t.hips());
    t.sc.world_crouch();
    t.go(z, None, 1, 3.0);
    println!("  hips {:.2} m", t.hips());
    t.end();
    t.begin("walking, C, 2 s, C again");
    t.go(f, None, 0, 1.5);
    t.sc.world_crouch();
    for _ in 0..4 { t.go(f, None, 0, 0.5); println!("  hips {:.2} m", t.hips()); }
    t.sc.world_crouch();
    for _ in 0..4 { t.go(f, None, 0, 0.5); println!("  hips {:.2} m", t.hips()); }
    t.end();
    t.begin("crouched, Space");
    t.sc.world_crouch();
    t.go(z, None, 1, 2.0);
    t.sc.world_jump();
    t.go(z, None, 1, 2.5);
    t.end();
    t.begin("jogging, C (crouches, goes on)");
    t.go(f, None, 1, 1.5);
    t.sc.world_crouch();
    t.go(f, None, 1, 3.5);
    t.end();
    for (n, gait) in [("standing", 9), ("walking", 0), ("jogging", 1), ("running", 2)] {
        for key in ["Space", "H"] {
            t.begin(&format!("{n}, {key}"));
            if gait < 9 { t.go(f, None, gait, 1.5); }
            let y = t.sc.act_ground();
            if key == "H" { t.sc.world_hop(); } else { t.sc.world_jump(); }
            let mut top = 0.0f32;
            for _ in 0..20 { t.go(if gait < 9 { f } else { z }, None, gait.min(2), 0.1); top = top.max(t.sc.act_ground() - y); }
            println!("  rose {:.2} m", top);
            t.end();
        }
    }
    t.begin("standing, Space, W held from the landing on");
    t.sc.world_jump();
    t.go(z, None, 1, 0.9);
    t.go(f, None, 1, 2.0);
    t.end();
    t.begin("J standing, 8 s");
    let _ = t.sc.world_emote(0);
    t.go(z, None, 1, 8.0);
    t.end();
    t.begin("J jogging");
    t.go(f, None, 1, 1.5);
    let _ = t.sc.world_emote(0);
    t.go(f, None, 1, 1.0);
    t.end();
    t.begin("J crouched");
    t.sc.world_crouch();
    t.go(z, None, 1, 2.0);
    let _ = t.sc.world_emote(0);
    t.go(z, None, 1, 2.0);
    t.end();
    t.begin("J in a jump");
    t.sc.world_jump();
    t.go(z, None, 1, 0.8);
    let _ = t.sc.world_emote(0);
    t.go(z, None, 1, 2.0);
    t.end();
    t.begin("K standing, 5 s, then W");
    let _ = t.sc.world_death(0);
    t.go(z, None, 1, 5.0);
    println!("  hips {:.2} m", t.hips());
    t.go(f, None, 1, 2.0);
    t.end();
    t.begin("K, then K again after 3 s, then C, then Space");
    let _ = t.sc.world_death(0);
    t.go(z, None, 1, 3.0);
    let _ = t.sc.world_death(1);
    t.go(z, None, 1, 1.0);
    t.sc.world_crouch();
    t.go(z, None, 1, 1.0);
    t.sc.world_jump();
    t.go(z, None, 1, 2.0);
    t.end();
    t.begin("K jogging");
    t.go(f, None, 1, 1.5);
    let _ = t.sc.world_death(0);
    t.go(f, None, 1, 1.5);
    t.end();
    t.begin("K in a jump");
    t.sc.world_jump();
    t.go(z, None, 1, 0.8);
    let _ = t.sc.world_death(0);
    t.go(z, None, 1, 2.0);
    t.end();
    t.begin("Shift+N, and J, H, K, Space, C while she lies");
    t.sc.world_poke(1150.0);
    t.go(z, None, 1, 1.0);
    for k in 0..5 {
        match k { 0 => { let _ = t.sc.world_emote(0); } 1 => { t.sc.world_hop(); } 2 => { let _ = t.sc.world_death(0); } 3 => { t.sc.world_jump(); } _ => { t.sc.world_crouch(); } }
        println!("  {}", ["J", "H", "K", "Space", "C"][k]);
        t.go(z, None, 1, 0.4);
    }
    t.go(z, None, 1, 6.0);
    t.end();
    t.begin("nothing at all for 40 s");
    t.go(z, None, 1, 40.0);
    t.end();
}

#[test]
fn keys_which_way_she_faces() {
    needs!(Assets);
    let mut t = Try::new();
    let d = |deg: f32| { let a = deg.to_radians(); Vec2::new(a.sin(), a.cos()) };
    for gait in 0..3 {
        for by in [30.0, 60.0, 90.0, 180.0] {
            t.begin(&format!("{}, then {by} degrees to the left", ["walking", "jogging", "running"][gait]));
            t.go(d(0.0), None, gait, 1.5);
            for k in 0..6 {
                t.go(d(by), None, gait, 0.4);
                let q = t.sc.world_trace();
                println!("  {:.1} s: goes {:.0}, faces {:.0} (asked {by:.0})", (k + 1) as f32 * 0.4, q.going.x.atan2(q.going.y).to_degrees(), q.facing.to_degrees());
            }
            t.end();
        }
    }
    for look in [40.0f32, 80.0, 120.0] {
        t.begin(&format!("standing, the camera looks {look} degrees to the left"));
        let l = d(look);
        t.look = Some(Vec3::new(l.x, 0.0, l.y));
        for k in 0..5 {
            t.go(Vec2::ZERO, None, 1, 1.0);
            let q = t.sc.world_trace();
            println!("  {} s: body {:.0}, chest {:.0}, head {:.0}", k + 1, q.facing.to_degrees(), q.chest.to_degrees(), q.head.to_degrees());
        }
        t.end();
    }
    t.begin("facing the camera's way (right mouse), it turns 100 degrees, standing");
    t.go(Vec2::ZERO, Some(100f32.to_radians()), 1, 3.0);
    println!("  faces {:.0}", t.sc.world_trace().facing.to_degrees());
    t.end();
    for (n, go) in [("ahead", d(0.0)), ("left", d(90.0)), ("back", d(180.0)), ("back left", d(135.0))] {
        for gait in 0..3 {
            t.begin(&format!("right mouse held, {} {n}", ["walking", "jogging", "running"][gait]));
            t.go(go, Some(0.0), gait, 3.0);
            let q = t.sc.world_trace();
            println!("  goes {:.0} at {:.1} m/s, faces {:.0}", q.going.x.atan2(q.going.y).to_degrees(), q.going.length(), q.facing.to_degrees());
            t.end();
        }
    }
}

// sticks, stones and a log across the way
#[test]
fn keys_sticks() {
    needs!(Assets);
    let mut t = Try::new();
    let g = |p: Vec2| terrain_h(p.x, p.y);
    println!("gait  stick (high x deep)   what she does              ball of the foot over it, lowest   stood on it   hips rose   slid   pops");
    let mut bad = vec![];
    for gait in 0..3usize {
        for (high, deep, kind) in [(0.08, 0.06, 1), (0.14, 0.10, 1), (0.22, 0.14, 1), (0.30, 0.20, 1), (0.38, 0.30, 2), (0.30, 0.55, 6), (0.47, 0.45, 2), (0.75, 0.75, 2)] {
            for shift in [0.0f32, 0.35] {
                t.log = false;
                t.sc.stage.debris.clear();
                t.begin("");
                t.log = false;
                let at = t.spot + Vec2::new(0.0, [3.2, 5.6, 8.5][gait] + shift);
                t.sc.stage.debris = vec![props::Debris { pos: Vec3::new(at.x, g(at) + high * 0.5, at.y), rot: glam::Quat::IDENTITY, half: Vec3::new(1.2, high * 0.5, deep * 0.5), radius: 1.3, top: g(at) + high, kind, ..Default::default() }];
                t.sc.stage.debris_dirty = true;
                let (mut low, mut stood, mut rose, mut did) = (f32::MAX, 0, 0.0f32, vec![]);
                let mut past = 0.0;
                for _ in 0..(9.0 / DT) as usize {
                    t.go(Vec2::Y, None, gait, DT);
                    let q = t.sc.world_trace();
                    if let Some((h, what)) = t.sc.act.ahead {
                        let s = format!("{what} ({:.2} x {:.2})", h.high, h.far - h.near);
                        if did.last().is_none_or(|l: &String| !l.starts_with(what)) { did.push(s); }
                    }
                    if q.doing != "-" && did.last().is_none_or(|l| l != q.doing) && !q.doing.contains("load") && !q.doing.contains("land") { did.push(q.doing.to_string()); }
                    for (k, (p, over)) in t.sc.world_soles().into_iter().enumerate() {
                        let z = (p.y - at.y).abs();
                        if z < deep * 0.5 * 0.94 {
                            low = low.min(over);
                            stood += (q.down[k] && over < 0.06) as i32;
                        }
                    }
                    rose = rose.max(t.sc.act.ground() - g(t.sc.place));
                    if t.sc.place.y > at.y + 1.6 { past += DT; }
                    if past > 0.5 { break; }
                }
                let pops = t.pops.iter().map(|p| p.1).fold(0.0, f32::max);
                println!("{:<5} {high:.2} x {deep:.2}  {:<60} {:>6}  {stood:>3}  {rose:.2} m  {:.0} cm  {pops:.0}{}", ["walk", "jog", "run"][gait], did.join(", "), if low < 9.0 { format!("{low:.2}") } else { "-".into() }, t.slid.0 * 100.0, if past > 0.0 { "" } else { "   did not get past" });
                if low < 0.0 { bad.push(format!("{gait} {high}: {low}")); }
            }
        }
    }
    println!("feet through it: {bad:?}");
}
// Logs, stones and rocks in their way, met at every pace, the face this or that way, with or without Space
struct Thing { what: &'static str, high: f32, deep: f32, wide: f32, turned: f32, kind: u32 }
const fn thing(what: &'static str, high: f32, deep: f32, wide: f32, turned: f32, kind: u32) -> Thing {
    Thing { what, high, deep, wide, turned, kind }
}
fn course(things: &[Thing], gaits: &[usize], ways: &[(&str, f32)], space: bool) {
    needs!(Assets);
    // TRACE=<every so many pictures>, ONLY=<gait>,<way>,<thing>: one of them, told step by step
    let trace = std::env::var("TRACE").ok().and_then(|s| s.parse::<usize>().ok());
    let only: Option<Vec<usize>> = std::env::var("ONLY").ok().map(|s| s.split(',').filter_map(|s| s.parse().ok()).collect());
    let mut t = Try::new();
    let g = |p: Vec2| terrain_h(p.x, p.y);
    println!("pace   facing  thing (high x deep)          what she does                                    ankles / hips over it, lowest   came up to   gets to   slid   worst moment");
    for (ti, q) in things.iter().enumerate() {
        for (wi, &(side, face)) in ways.iter().enumerate() {
            for &gait in gaits {
                if only.as_ref().is_some_and(|o| o[..] != [gait, wi, ti]) {
                    continue;
                }
                t.sc.stage.debris.clear();
                t.begin("");
                let at = t.spot + Vec2::new(0.0, [3.2, 5.6, 8.5].get(gait).copied().unwrap_or(0.75 + q.deep * 0.5));
                t.sc.place_world(t.spot, face);
                t.log = false;
                let half = Vec3::new(q.wide * 0.5, q.high * 0.5, q.deep * 0.5);
                t.sc.stage.debris = vec![props::Debris { pos: Vec3::new(at.x, g(at) + half.y, at.y), rot: glam::Quat::from_rotation_y(q.turned), half, radius: half.x.hypot(half.z), top: g(at) + q.high, kind: q.kind, ..Default::default() }];
                t.sc.stage.debris_dirty = true;
                t.go(Vec2::ZERO, (face != 0.0).then_some(face), 1, 0.3);
                t.pops.clear();
                t.slid = (0.0, 0.0, 0.0);
                let mut seen = 0;
                let (mut ankle, mut hips, mut did, mut pressed, mut up) = (f32::MAX, f32::MAX, vec![], false, 0.0f32);
                for i in 0..(8.0 / DT) as usize {
                    if space && !pressed && (gait == 9 && i == 10 || gait < 9 && at.y - q.deep * 0.5 - t.sc.place.y < [1.0, 1.6, 2.4][gait]) {
                        pressed = true;
                        did.push(format!("[{}]", t.sc.world_jump()));
                    }
                    // who stood, walks on afterwards
                    let go = gait < 9 || pressed && t.sc.world_trace().doing == "-" && i > 100;
                    t.go(if go { Vec2::Y } else { Vec2::ZERO }, (face != 0.0).then_some(face), gait.min(2), DT);
                    let r = t.sc.world_trace();
                    if r.doing != "-" && !r.doing.contains("load") && !r.doing.ends_with(" land") && did.last().is_none_or(|l| *l != r.doing) { did.push(r.doing.to_string()); }
                    if r.body != "anim" && did.last().is_none_or(|l| *l != r.body) { did.push(r.body.to_string()); }
                    let over = |p: Vec3| { let y = t.sc.stage.top(Vec2::new(p.x, p.z), f32::MAX); if y > g(Vec2::new(p.x, p.z)) + 0.1 { p.y - y } else { 9.0 } };
                    let j = t.sc.world_joints();
                    ankle = ankle.min(over(j[3])).min(over(j[4]));
                    hips = hips.min(over(t.sc.world_hips()));
                    up = up.max(t.sc.act.ground() - g(t.sc.place));
                    if let Some(every) = trace {
                        let pop = t.pops.len() > seen;
                        seen = t.pops.len();
                        if pop || i % every == 0 {
                            let y = |p: Vec3| p.y - g(at);
                            println!("{:.2} at {:+.2} high {:.2} hips {:.2}; ankles L {:+.2} {:+.2} {:.2} R {:+.2} {:+.2} {:.2}; {:<9} {:<7} {}{}", t.t, t.sc.place.y - at.y, t.sc.act.ground() - g(at), y(t.sc.world_hips()), j[3].x - at.x, j[3].z - at.y, y(j[3]), j[4].x - at.x, j[4].z - at.y, y(j[4]), r.doing, r.body, r.clip, if pop { format!("   <<< {:.0} m/s {}", t.pops[seen - 1].1, t.pops[seen - 1].2) } else { String::new() });
                        }
                    }
                    if t.sc.place.y > at.y + q.deep * 0.5 + 2.0 { break; }
                }
                let worst = t.pops.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(String::new(), |p| format!("{:.0} m/s at {:.2} s {}", p.1, p.0, p.2.replace("MOB1_", "")));
                let n = |x: f32| if x < 9.0 { format!("{x:.2}") } else { "-".into() };
                println!("{:<6} {:<7} {:<15} {:.2}x{:.2}  {:<52} {:>6} {:>6}   {:>5.2}   {:+.1} m  {:>3.0} cm  {}", ["walk", "jog", "run"].get(gait).copied().unwrap_or("stand"), side, q.what, q.high, q.deep, did.join(", "), n(ankle), n(hips), up, t.sc.place.y - at.y, t.slid.0 * 100.0, worst);
            }
        }
    }
}
const AHEAD: (&str, f32) = ("ahead", 0.0);
const SIDES: [(&str, f32); 3] = [("left", -1.5708), ("right", 1.5708), ("back", 3.1416)];
const BIG: [Thing; 9] = [
    thing("log", 0.55, 0.5, 3.0, 0.0, 2), thing("log", 0.75, 0.75, 4.0, 0.0, 2), thing("log, at an angle", 0.75, 0.75, 4.0, 0.6, 2), thing("log", 1.05, 1.0, 5.0, 0.0, 2),
    thing("rock", 0.60, 0.9, 1.0, 0.0, 5), thing("rock", 0.45, 1.4, 1.4, 0.0, 5), thing("boulder", 0.80, 1.6, 1.6, 0.0, 7), thing("boulder", 0.95, 2.4, 2.4, 0.0, 7), thing("tall boulder", 1.9, 2.2, 2.2, 0.0, 7),
];
#[test]
fn keys_big_space() { course(&BIG, &[9, 0, 1, 2], &[AHEAD], true); }
#[test]
fn keys_big_alone() { course(&BIG, &[0, 1, 2], &[AHEAD], false); }
#[test]
fn keys_big_sides() { course(&BIG[4..8], &[0, 1], &SIDES, false); }
#[test]
fn keys_small_sides() {
    needs!(Assets);
    course(&[thing("stick", 0.08, 0.06, 2.4, 0.0, 1), thing("stick", 0.14, 0.10, 2.4, 0.0, 1), thing("stick", 0.22, 0.14, 2.4, 0.0, 1), thing("stick", 0.30, 0.20, 2.4, 0.0, 1), thing("log", 0.38, 0.30, 2.4, 0.0, 2)], &[0, 1], &SIDES, false);
}
// up, down and along a hill
#[test]
fn keys_hills() {
    needs!(Assets);
    let mut t = Try::new();
    let mut spots: Vec<(f32, Vec2, Vec2)> = vec![];
    for k in 0..40000 {
        let (rad, an) = ((k as f32).sqrt() * 4.5, k as f32 * 2.3999632);
        let p = Vec2::new(rad * an.cos(), rad * an.sin());
        let n = terrain_normal(p.x, p.y);
        let (up, h) = (Vec2::new(-n.x, -n.z), terrain_h(p.x, p.y));
        let sl = up.length() / n.y.max(0.1);
        for want in [0.15, 0.30, 0.50] {
            if (12.0..220.0).contains(&h) && (sl - want).abs() < 0.02 && !spots.iter().any(|s| (s.0 - want).abs() < 0.03) {
                spots.push((sl, p, up.normalize()));
            }
        }
    }
    for (sl, p, up) in spots {
        for (n, d) in [("up", up), ("down", -up), ("along", Vec2::new(up.y, -up.x))] {
            for gait in 0..3 {
                t.spot = p;
                t.begin(&format!("{} {n}, slope {sl:.2}", ["walking", "jogging", "running"][gait]));
                t.sc.place_world(p, d.x.atan2(d.y));
                t.log = false;
                t.look = Some(Vec3::new(d.x, 0.0, d.y));
                t.go(Vec2::ZERO, None, 1, 0.5);
                (t.slid, t.prev, t.soles) = ((0.0, 0.0, 0.0), None, None);
                t.pops.clear();
                t.go(d, None, gait, 1.5);
                let (a, mut hips, mut sole) = (t.sc.place, (f32::MAX, 0.0f32), (f32::MAX, 0.0f32));
                for _ in 0..120 {
                    t.go(d, None, gait, DT);
                    let h = t.sc.world_hips().y - terrain_h(t.sc.place.x, t.sc.place.y);
                    hips = (hips.0.min(h), hips.1.max(h));
                    let q = t.sc.world_trace();
                    if std::env::var("HILL").is_ok_and(|s| s == format!("{n} {gait}")) && sl > 0.4 {
                        let (o, j) = (t.sc.world_hips(), t.sc.world_joints());
                        let f = |p: Vec3| { let r = p - o; format!("{:+.2} {:+.2}", Vec2::new(r.x, r.z).dot(d), r.y) };
                        println!("{:.2} hips {h:.2}; knees L {} R {}; ankles L {} R {}; down {:?} {} {}", t.t, f(j[7]), f(j[8]), f(j[3]), f(j[4]), q.down, q.clip, t.pops.last().filter(|p| p.0 > t.t - DT * 0.5).map_or(String::new(), |p| format!("<<< {:.0} {}", p.1, p.2)));
                    }
                    for (k, (_, over)) in t.sc.world_soles().into_iter().enumerate() {
                        if q.down[k] { sole = (sole.0.min(over), sole.1.max(over)); }
                    }
                }
                let b = t.sc.place;
                println!("  {:.1} m/s, hips {:.2}..{:.2} m, standing feet {:.0}..{:.0} cm over the ground, climbed {:+.1} m", a.distance(b) / 2.0, hips.0, hips.1, sole.0 * 100.0, sole.1 * 100.0, terrain_h(b.x, b.y) - terrain_h(a.x, a.y));
                t.end();
            }
        }
    }
}

// one scene, picture by picture: ONE=what
#[test]
fn one_scene() {
    let Ok(what) = std::env::var("ONE") else { return };
    let mut t = Try::new();
    t.begin(&what);
    let n: Vec<f32> = what.split(' ').filter_map(|x| x.parse().ok()).collect();
    if let [gait, high, deep, wide, kind, press] = n[..] {
        // "vault 2 0.95 2.4 2.4 7 2.2": Space that far before something big
        let gait = gait as usize;
        let at = t.spot + Vec2::new(0.0, [3.2, 5.6, 8.5].get(gait).copied().unwrap_or(press + deep * 0.5));
        let g = terrain_h(at.x, at.y);
        let half = Vec3::new(wide * 0.5, high * 0.5, deep * 0.5);
        t.sc.stage.debris = vec![props::Debris { pos: Vec3::new(at.x, g + high * 0.5, at.y), rot: glam::Quat::IDENTITY, half, radius: half.x.hypot(half.z), top: g + high, kind: kind as u32, ..Default::default() }];
        t.sc.stage.debris_dirty = true;
        let mut pressed = 0;
        for i in 0..360 {
            if pressed == 0 && at.y - deep * 0.5 - t.sc.place.y < press && i > 5 { t.sc.world_jump(); pressed = i; }
            t.go(if gait < 9 || pressed > 0 && i > 100 && t.sc.world_trace().doing == "-" { Vec2::Y } else { Vec2::ZERO }, None, gait.min(2), DT);
            let (q, j) = (t.sc.world_trace(), t.sc.world_joints());
            let edge = at.y - deep * 0.5;
            if pressed > 0 && (i - pressed) % 3 == 0 {
                let h = t.sc.world_hips();
                println!("{:.2} at {:+.2}, high {:+.2}, hips {:+.2} {:.2}; ankles L {:+.2} {:.2}, R {:+.2} {:.2}; hands L {:+.2} {:.2}, R {:+.2} {:.2} {:<9} {} {}", t.t, t.sc.place.y - edge, t.sc.act.ground() - g, h.z - edge, h.y - g, j[3].z - edge, j[3].y - g, j[4].z - edge, j[4].y - g, j[1].z - edge, j[1].y - g, j[2].z - edge, j[2].y - g, q.doing, q.body, q.state);
            }
        }
        t.sc.act.log.iter().for_each(|l| println!("  {l}"));
        return;
    }
    if let [gait, high, deep] = n[..] {
        // "stick 1 0.38 0.30": over a stick, the feet against it
        let at = t.spot + Vec2::new(0.0, [3.2, 5.6, 8.5][gait as usize]);
        let g = terrain_h(at.x, at.y);
        t.sc.stage.debris = vec![props::Debris { pos: Vec3::new(at.x, g + high * 0.5, at.y), rot: glam::Quat::IDENTITY, half: Vec3::new(1.2, high * 0.5, deep * 0.5), radius: 1.3, top: g + high, kind: 1, ..Default::default() }];
        t.sc.stage.debris_dirty = true;
        t.log = false;
        for _ in 0..240 {
            t.go(Vec2::Y, None, gait as usize, DT);
            let (q, s, j) = (t.sc.world_trace(), t.sc.world_soles(), t.sc.world_joints());
            let z = t.sc.place.y - at.y;
            if z > -2.6 && z < 2.0 {
                println!("{:.2} hips {z:+.2} m, high {:.2}; ball L {:+.2} at {:.2}, R {:+.2} at {:.2}; ankle L {:.2}, R {:.2}  {:?} {:<9} {} {}", t.t, t.sc.act.ground() - g, s[0].0.y - at.y, j[3].y - g, s[1].0.y - at.y, j[4].y - g, j[3].y - g, j[4].y - g, q.down.map(|d| d as i32), q.doing, q.body, t.pops.last().filter(|p| p.0 == t.t).map_or(String::new(), |p| format!("{:.0} m/s {}", p.1, p.2)));
            }
        }
        t.sc.act.log.iter().for_each(|l| println!("  {l}"));
        return;
    }
    let _ = t.sc.world_death(0);
    let mut was = t.sc.world_joints();
    for i in 0..390 {
        if i == 300 { println!("W"); }
        t.go(if i >= 300 { Vec2::Y } else { Vec2::ZERO }, None, 1, DT);
        let (now, h) = (t.sc.world_joints(), t.sc.world_hips());
        let v: Vec<f32> = now.iter().zip(&was).map(|(a, b)| a.distance(*b) / DT).collect();
        if v.iter().any(|v| *v > 6.0) {
            println!("{i} {:.2} s: speeds {:?}; hand.R {:.2?} elbow.R {:.2?} head {:.2?} foot.R {:.2?}", t.t, v.iter().map(|v| v.round() as i32).collect::<Vec<_>>(), (now[2] - h).to_array(), (now[6] - h).to_array(), (now[0] - h).to_array(), (now[4] - h).to_array());
        }
        was = now;
    }
    t.end();
}

// ---------------------------------------------------------------- downhill, off cliffs (no card: cargo test --release down_ -- --nocapture)
// the steepest places near the middle of this world: how steep over 1 m, how deep it goes down within 8 m, where, which way is down
pub(crate) fn steep(wants: &[f32]) -> Vec<(f32, f32, Vec2, Vec2)> {
    let mut o: Vec<(f32, f32, Vec2, Vec2)> = vec![];
    for k in 0..400000 {
        let (rad, an) = ((k as f32).sqrt() * 6.0, k as f32 * 2.3999632);
        let p = Vec2::new(rad * an.cos(), rad * an.sin());
        let h = terrain_h(p.x, p.y);
        if !(4.0..900.0).contains(&h) { continue; }
        let n = terrain_normal(p.x, p.y);
        let d = Vec2::new(n.x, n.z);
        let sl = d.length() / n.y.max(0.1);
        for &want in wants {
            if (sl - want).abs() < 0.03 && !o.iter().any(|s| (s.0 - want).abs() < 0.031) {
                let d = d.normalize();
                // the same all the way down
                let even = (1..8).all(|i| { let q = p + d * i as f32 * 1.5; let m = terrain_normal(q.x, q.y); ((m.x * d.x + m.z * d.y) / m.y - want).abs() < 0.12 + want * 0.1 });
                if even { o.push((sl, h - terrain_h(p.x + d.x * 8.0, p.y + d.y * 8.0), p, d)); }
            }
        }
        if o.len() == wants.len() { break; }
    }
    o.sort_by(|a, b| a.0.total_cmp(&b.0));
    o
}
#[test]
fn down_hill_jumps() {
    needs!(Assets);
    dry_run::ON.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut t = Try::new();
    let trace = std::env::var("TRACE").ok();
    let spots = steep(&[0.0, 0.2, 0.35, 0.5, 0.7, 0.9]);
    for s in &spots { println!("slope {:.2} at {:.0?}, {:.1} m down in 8 m", s.0, s.2, s.1); }
    println!("slope pace  what she does                                             air    feet: above / below the ground, landing   hips over the ground   stops   pops (worst)");
    for (sl, _, p, d) in spots {
        for gait in [9usize, 0, 1, 2] {
            t.spot = p;
            t.begin("");
            t.sc.place_world(p, d.x.atan2(d.y));
            t.log = false;
            t.look = Some(Vec3::new(d.x, 0.0, d.y));
            t.go(Vec2::ZERO, None, 1, 0.5);
            if gait < 9 { t.go(d, None, gait, 1.3); }
            t.pops.clear();
            (t.prev, t.was, t.soles) = (None, None, None);
            t.sc.act.log.clear();
            t.sc.world_jump();
            let (mut did, mut air, mut feet, mut hips, mut slow) = (vec![], 0.0, (f32::MIN, f32::MAX), (f32::MAX, f32::MIN), f32::MAX);
            let (mut landed, mut v0) = (false, 0.0f32);
            for i in 0..150 {
                t.go(if gait < 9 { d } else { Vec2::ZERO }, None, gait.min(2), DT);
                let q = t.sc.world_trace();
                let what = if q.body == "anim" { q.doing.to_string() } else { format!("{}/{}", q.doing, q.body) };
                if did.last() != Some(&what) { did.push(what.clone()); }
                let g = |p: Vec3| p.y - terrain_h(p.x, p.z);
                let (j, hip) = (t.sc.world_joints(), g(t.sc.world_hips()));
                let sole = t.sc.world_soles().map(|s| s.1);
                if t.sc.act.airborne() { air += DT; landed = false; v0 = q.going.length(); } else if air > 0.0 {
                    landed = true;
                }
                if q.doing.ends_with("land") {
                    for k in 0..2 { feet = (feet.0.max(if q.down[k] { sole[k] } else { f32::MIN }), feet.1.min(sole[k])); }
                }
                if landed { hips = (hips.0.min(hip), hips.1.max(hip)); slow = slow.min(q.going.length()); }
                if trace.as_ref().is_some_and(|w| *w == format!("{want:.1} {gait}", want = (sl * 20.0).round() / 20.0)) {
                    println!("{i:3} {:<10} {:<24} hips {hip:.2} high {:+.2} going {:.1}  balls {:+.2} {:+.2} ankles {:.2} {:.2} down {:?} {}", q.doing, q.clip.trim_start_matches("MOB1_"), t.sc.act.ground() - terrain_h(t.sc.place.x, t.sc.place.y), q.going.length(), sole[0], sole[1], g(j[3]), g(j[4]), q.down, t.pops.last().filter(|p| p.0 > t.t - DT * 0.5).map_or(String::new(), |p| format!("! {:.0} {}", p.1, p.2)));
                }
            }
            let worst = t.pops.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(String::new(), |p| format!("{:.0} m/s {}", p.1, p.2));
            println!("{sl:.2}  {:<5} {:<60} {air:.2} s  {:+.2} / {:+.2}   {:.2}..{:.2}   {v0:.1} -> {slow:.1} m/s   {} {worst}", ["walk", "jog", "run"].get(gait).copied().unwrap_or("stand"), did.join(" "), feet.0, feet.1, hips.0, hips.1, t.pops.len());
            if trace.is_some() { t.sc.act.log.iter().for_each(|l| println!("      {l}")); }
        }
    }
}
// over the edge: the places with the deepest drop within four metres
#[test]
fn down_cliffs() {
    needs!(Assets);
    dry_run::ON.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut t = Try::new();
    let trace = std::env::var("TRACE").ok();
    let mut spots: Vec<(f32, Vec2, Vec2)> = vec![];
    for k in 0..900000 {
        let (rad, an) = ((k as f32).sqrt() * 5.0, k as f32 * 2.3999632);
        let p = Vec2::new(rad * an.cos(), rad * an.sin());
        let h = terrain_h(p.x, p.y);
        if !(4.0..1500.0).contains(&h) || terrain_normal(p.x, p.y).y < 0.93 { continue; }
        for i in 0..8 {
            let d = Vec2::from_angle(i as f32 * 0.7854);
            let deep = h - terrain_h(p.x + d.x * 5.0, p.y + d.y * 5.0);
            for want in [3.0f32, 4.5, 7.0, 11.0] {
                if (deep - want).abs() < want * 0.12 && !spots.iter().any(|s| (s.0 - want).abs() < want * 0.13) && (h - terrain_h(p.x - d.x * 5.0, p.y - d.y * 5.0)).abs() < 2.0 { spots.push((deep, p, d)); }
            }
        }
        if spots.len() == 4 { break; }
    }
    spots.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (s, _, p, d) in steep(&[0.9, 1.1, 1.3, 1.6, 2.0]) { spots.push((-s, p, d)); }
    for s in &spots { println!("{} at {:.0?}: after 1..8 m {:.1?} m lower", if s.0 > 0.0 { format!("edge, {:.1} m deep", s.0) } else { format!("slope {:.2}", -s.0) }, s.1, (1..9).map(|i| terrain_h(s.1.x, s.1.y) - terrain_h(s.1.x + s.2.x * i as f32, s.1.y + s.2.y * i as f32)).collect::<Vec<_>>()); }
    for (deep, p, d) in spots {
        for gait in [9usize, 0, 1, 2] {
            for space in [false, true] {
                if gait == 9 && !space { continue; }
                if trace.as_ref().is_some_and(|w| !w.split(',').any(|w| w == format!("{deep:.1} {gait} {}", space as u32))) { continue; }
                t.begin("");
                let from = p - d * if gait == 9 || deep < 0.0 { 0.0 } else { [0.0, 1.0, 2.0][gait] };
                t.sc.place_world(from, d.x.atan2(d.y));
                (t.log, t.look) = (false, Some(Vec3::new(d.x, 0.0, d.y)));
                t.go(Vec2::ZERO, None, 1, 0.5);
                t.pops.clear();
                (t.prev, t.was, t.soles) = (None, None, None);
                t.sc.act.log.clear();
                let (mut did, mut pressed, mut under, mut fast, mut up_at, mut end) = (Vec::<(String, f32)>::new(), false, 0.0f32, 0.0f32, None, 0.0);
                let h0 = terrain_h(from.x, from.y);
                let mut flips: Vec<f32> = vec![]; // a knee that goes faster than any leg does, while she is on her feet
                for i in 0..900 {
                    let a = t.sc.place;
                    if space && !pressed && (gait == 9 && i == 5 || gait < 9 && if deep > 0.0 { (a - p).dot(d) > -0.1 } else { i == 60 }) { pressed = true; t.sc.world_jump(); }
                    // who lies there does not ask to go on
                    let feet = t.sc.on_their_feet();
                    let go = feet && up_at.is_none() && (gait < 9 || pressed && i < 60) && i < 240;
                    t.go(if go { d } else { Vec2::ZERO }, None, gait.min(2), DT);
                    let q = t.sc.world_trace();
                    let what = if q.body == "anim" { if q.doing == "-" { "goes".to_string() } else { q.doing.to_string() } } else { q.body.to_string() };
                    if did.last().is_none_or(|l| l.0 != what) { did.push((what.clone(), 0.0)); }
                    did.last_mut().unwrap().1 += DT;
                    let low = t.sc.world_joints().into_iter().chain([t.sc.world_hips()]).map(|p| p.y - terrain_h(p.x, p.z)).fold(f32::MAX, f32::min);
                    under = under.min(low);
                    let v = t.was.map_or(0.0, |w| w.1.length() / DT);
                    if !feet { fast = fast.max(v); }
                    if let (true, Some(p)) = (feet && q.body == "anim", t.pops.last().filter(|p| p.0 > t.t - DT * 0.5 && p.2.contains("knee") && p.1 > 14.0)) {
                        flips.push(p.1);
                        if trace.is_some() {
                            let (j, k) = (t.sc.world_joints(), p.2.contains("right") as usize);
                            let hip = t.sc.pose.t[t.sc.d.bone(["upperleg01.L", "upperleg01.R"][k])];
                            let f = |p: Vec3| { let r = p - hip; format!("{:+.2} on {:+.2} up {:+.2} side", Vec2::new(r.x, r.z).dot(d), r.y, Vec2::new(r.x, r.z).perp_dot(d)) };
                            println!("   FLIP {:.2} {}: {:.0} m/s, from the hip: knee {}, ankle {}; ankle over its ground {:.2}", t.t, p.2, p.1, f(j[7 + k]), f(j[3 + k]), j[3 + k].y - terrain_h(j[3 + k].x, j[3 + k].z));
                        }
                    }
                    if trace.is_some() && (i % 4 == 0 || t.pops.last().is_some_and(|p| p.0 > t.t - DT * 0.5)) {
                        let hip = t.sc.world_hips();
                        println!("{:.2} {what:<10} {:<26} {:+.2} m on, hips {:+.2} over the ground, pose ground {:+.2}, {v:.1} m/s, lowest joint {low:+.2} {}", t.t, q.clip.trim_start_matches("MOB1_"), (Vec2::new(hip.x, hip.z) - p).dot(d), hip.y - terrain_h(hip.x, hip.z), t.sc.act.ground() - terrain_h(t.sc.place.x, t.sc.place.y), t.pops.last().filter(|p| p.0 > t.t - DT * 0.5).map_or(String::new(), |p| format!("! {:.0} {}", p.1, p.2)));
                    }
                    if did.len() > 1 && did.iter().any(|d| d.0 == "rise") && q.body == "anim" && up_at.is_none() { (up_at, end) = (Some(i), i as f32 * DT); }
                    if up_at.is_some_and(|u| i > u + 60) || i > 400 && did.last().unwrap().0 == "goes" { break; }
                }
                let e = t.sc.place;
                // (what is fast while she falls is no fault; on her feet it is)
                let on_feet = t.pops.iter().filter(|p| p.2.contains("whole body") && p.1 > 5.0).count();
                let knees = flips.iter().copied().fold((0, 0.0f32), |a, b| (a.0 + 1, a.1.max(b)));
                println!("{} {:<5} {:<5} {}   | {:.1} m down, {:.1} m on, up to {fast:.0} m/s, lowest joint {under:+.2} m, {} jolts, {} knee flips (worst {:.0} m/s){}", if deep > 0.0 { format!("edge {deep:>4.1} m") } else { format!("slope {:.2} ", -deep) }, ["walk", "jog", "run"].get(gait).copied().unwrap_or("stand"), if space { "jump" } else { "" }, did.iter().map(|(w, s)| format!("{w} {s:.1}")).collect::<Vec<_>>().join(", "), h0 - terrain_h(e.x, e.y), (e - from).dot(d), on_feet, knees.0, knees.1, if end > 0.0 { format!(", up again at {end:.1} s") } else { String::new() });
                if trace.is_some() { t.sc.act.log.iter().for_each(|l| println!("      {l}")); }
            }
        }
    }
}

// a leap into a steep hill: neither the feet nor what they stand on goes into it while they are in the air
#[test]
fn leap_into_a_hill() {
    needs!(Assets);
    let mut t = Try::new();
    // flat before it, then a bank that goes up steeply, without a wall in it: the steepest there is, and the way into it
    let mut bank = (1.2f32, None);
    for k in 0..300000 {
        let (rad, an) = ((k as f32).sqrt() * 28.0, k as f32 * 2.3999632);
        let p = Vec2::new(rad * an.cos(), rad * an.sin());
        let h = terrain_h(p.x, p.y);
        if !(4.0..900.0).contains(&h) { continue; }
        for i in 0..8 {
            let d = Vec2::from_angle(i as f32 * 0.7854);
            let at = |m: f32| terrain_h(p.x + d.x * m, p.y + d.y * m) - h;
            let slope = at(2.5) / 2.5;
            if slope > bank.0 && at(-3.0).abs() < 1.0 && (-10..40).all(|k| (at(k as f32 * 0.1 + 0.1) - at(k as f32 * 0.1)).abs() < 0.3) {
                bank = (slope, Some((p, d)));
            }
        }
    }
    let (slope, Some((p, d))) = bank else { println!("SKIPPED: no steep bank in this world"); return };
    println!("bank at {p:.0?}, slope {slope:.2}");
    let (mut foot, mut under, mut jumps) = (0.0f32, 0.0f32, 0);
    for gait in [1usize, 2] {
        for ahead in [1.5f32, 1.7, 1.9, 2.3, 2.5] {
            for back in [0.0f32, 0.8, 1.6, 2.6] {
                t.spot = p - d * back;
                t.begin("");
                t.sc.place_world(t.spot, d.x.atan2(d.y));
                (t.log, t.look) = (false, Some(Vec3::new(d.x, 0.0, d.y)));
                t.go(Vec2::ZERO, None, 1, 0.5);
                t.go(d, None, gait, ahead);
                t.sc.world_jump();
                for _ in 0..90 {
                    t.go(d, None, gait, DT);
                    if !(t.sc.act.airborne() && t.sc.on_their_feet() && t.sc.act.name() == "leap air") { continue; }
                    jumps += 1;
                    let j = t.sc.world_joints();
                    let soles = t.sc.world_soles();
                    for k in 0..2 {
                        foot = foot.min(soles[k].1).min(j[3 + k].y - terrain_h(j[3 + k].x, j[3 + k].z) - 0.08);
                    }
                    under = under.min(t.sc.act.ground() - terrain_h(t.sc.place.x, t.sc.place.y));
                }
            }
        }
    }
    println!("in the air: a foot {:.2} m into the hill, the ground under them {:.2} m into it", -foot, -under);
    assert!(jumps > 100, "they hardly leapt: {jumps} pictures");
    assert!(foot > -0.2, "a foot went {:.2} m into the hill", -foot);
    assert!(under > -0.6, "they went {:.2} m into the hill", -under);
}

// through fallen branches: walking over them, jogging and running they break. TRACE="2 5 45": gait, mesh, how it lies
#[test]
fn sticks_break() {
    needs!(Assets);
    dry_run::ON.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut t = Try::new();
    let trace = std::env::var("TRACE").ok();
    let near = |q: Vec3| q.y - terrain_h(q.x, q.z);
    let only = std::env::var("GAIT").ok().and_then(|g| g.parse::<usize>().ok());
    for gait in [0usize, 1, 2].into_iter().filter(|g| only.map_or(true, |o| o == *g)) {
        for (mesh, scale) in [(4u32, 1.0f32), (4, 1.3), (5, 1.1), (6, 0.8)] {
            for turned in [0.0f32, 45.0, 90.0] {
                let what = format!("{gait} {mesh} {turned}");
                t.log = false;
                t.begin(&format!("{} over branch {mesh} x{scale}, turned {turned}", ["walk", "jog", "run"][gait]));
                t.log = false;
                t.sc.stage.taken.clear();
                let at = t.spot + Vec2::new(0.1, [4.0, 6.0, 8.5][gait]);
                let (grown, half) = props::snap::lying(mesh, scale);
                // it is long along z: lying across the way is a quarter turn
                let n = terrain_normal(at.x, at.y);
                let rot = glam::Quat::from_rotation_arc(Vec3::Y, n) * glam::Quat::from_rotation_y((90.0 - turned).to_radians());
                let pos = Vec3::new(at.x, terrain_h(at.x, at.y), at.y) + rot * grown.mid;
                let top = pos.y + (rot * Vec3::Y * half.y).y;
                t.sc.stage.debris = vec![props::Debris { pos, rot, half, radius: half.x.hypot(half.z), top, kind: 1, slot: 77, tag: 5, grown }];
                t.sc.stage.debris_dirty = true;
                let had = t.sc.stage.items.len();
                let (mut broke, mut v0, mut least, mut did, mut states) = (None, 0.0f32, 9.0f32, Vec::<String>::new(), Vec::<String>::new());
                let (mut high, mut fast, mut low) = (0.0f32, 0.0f32, 0.0f32);
                for i in 0..420 {
                    t.go(Vec2::Y, None, gait, DT);
                    let q = t.sc.world_trace();
                    let v = q.going.length();
                    let off = t.sc.place.y - at.y;
                    if off < -1.2 { v0 = v; }
                    if off.abs() < 1.2 { least = least.min(v); }
                    if off.abs() < 2.0 {
                        if did.last().map_or(true, |d| *d != q.doing) { did.push(q.doing.to_string()); }
                        if states.last().map_or(true, |d| *d != q.body) { states.push(q.body.to_string()); }
                    }
                    if broke.is_none() && t.sc.stage.items.len() > had { broke = Some((i, off)); }
                    for p in &t.sc.stage.items[had..] {
                        (high, fast, low) = (high.max(near(p.at)), fast.max(p.v.length()), low.min(near(p.at)));
                        if trace.as_ref() == Some(&what) && i % 4 == 0 { println!("  {:.2} {} at {:+.2} {:+.2} from where it lay, {:.2} over the ground, {:.1} m/s; she {off:+.2}", t.t, p.kind.name, p.at.x - at.x, p.at.z - at.y, near(p.at), p.v.length()); }
                    }
                    if off > 6.0 { break; }
                }
                let jolt = t.pops.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(String::new(), |p| format!("; jolt {:.0} m/s {}", p.1, p.2));
                let pieces: Vec<String> = t.sc.stage.items[had..].iter().map(|p| format!("{} {:.2} m {:.2} kg now {:+.1} {:+.1}, {:.2} over the ground, {:.1} m/s", p.kind.name, p.shape.size().max_element() * 2.0, p.kind.kg, p.at.x - at.x, p.at.z - at.y, near(p.at), p.v.length())).collect();
                println!("{what:<8} {} | {v0:.1} m/s, at least {least:.1} | {} | {}{jolt} | pieces up to {high:.2} m high, {fast:.1} m/s, lowest {low:+.2} | {}", broke.map_or("whole".into(), |b: (i32, f32)| format!("broke {:+.2} m before its middle", -b.1)), did.join(" "), states.join(" "), pieces.join("; "));
                assert_eq!(broke.is_some(), gait > 0, "{what}");
                if trace.as_ref() == Some(&what) { t.sc.act.log.iter().for_each(|l| println!("      {l}")); }
                // (out of the way, not out of the list: their bodies would stay behind)
                t.sc.stage.items[had..].iter_mut().for_each(|i| { i.at.x += 300.0; i.v = Vec3::ZERO; });
                t.sc.stage.debris.clear();
                t.sc.stage.debris_dirty = true;
            }
        }
    }
}
// a long run through a forest full of branches: there are never too many pieces, and none is drawn twice
#[test]
fn sticks_pile_up() {
    needs!(Assets);
    dry_run::ON.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut t = Try::new();
    t.begin("a run through 300 branches");
    let had = t.sc.stage.items.len();
    let (grown, half) = props::snap::lying(5, 1.0);
    let mut broke = 0;
    for k in 0..300u32 {
        let p = t.spot + Vec2::new(0.0, k as f32 * 0.9);
        let pos = Vec3::new(p.x, terrain_h(p.x, p.y), p.y) + grown.mid;
        t.sc.stage.debris = vec![props::Debris { pos, rot: glam::Quat::IDENTITY, half, radius: half.x.hypot(half.z), top: pos.y + half.y, kind: 1, slot: k, tag: 5, grown }];
        broke += t.sc.stage.trample(Vec3::new(p.x, pos.y - half.y, p.y), Vec3::Z * 5.0, 0.4);
        assert!(t.sc.stage.debris.is_empty());
    }
    let s = &t.sc.stage;
    let mut of: Vec<u32> = s.items[had..].iter().filter_map(|i| match i.kind.look { crate::creator::goods::Look::Forest(k) => Some(k), _ => None }).collect();
    let n = of.len();
    of.sort();
    of.dedup();
    println!("{broke} broke, {} pieces in the list, {} looks, {} taken", n, s.grown.len(), s.taken.len());
    assert!(broke == 300 && n == of.len() && n == s.items.len() - had && n <= 122 && s.grown.len() == n && s.taken.len() == 300);
    let far = s.items[had..].iter().map(|i| (i.at.z - t.spot.y) / 0.9).fold(f32::MAX, f32::min);
    assert!(far > 200.0, "the oldest ones go first, {far}");
}
// somebody walks from the street in through the front door, and stands on the floor inside. N=<so many houses>
#[test]
fn houses_can_be_entered() {
    needs!(Assets);
    let mut t = Try::new();
    crate::towns::load(&|_| ());
    let Some(w) = crate::towns::get() else { return };
    let ask = |n: &str, d: usize| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let all: Vec<_> = w.solids.iter().filter(|s| s.inner.is_some()).collect();
    if let Ok(k) = std::env::var("HOUSE") {
        let s = &w.solids[k.parse::<usize>().unwrap()];
        for j in 0..8 {
            println!("RESULT {}", (0..10).map(|i| { let p = s.at + s.turn((Vec2::new(i as f32 / 9.0, j as f32 / 7.0) * 2.0 - 1.0) * s.half).as_dvec2(); format!("{:6.2}", crate::world::land_abs(p.x, p.y).0 - s.floor()) }).collect::<String>());
        }
    }
    // how far the ground is over the floors
    let mut over: Vec<f32> = all.iter().step_by((all.len() / 600).max(1)).map(|s| {
        let n = (s.half * 2.0).ceil();
        let mut most = f32::MIN;
        for i in 0..=n.x as i32 { for j in 0..=n.y as i32 {
            let q = Vec2::new(i as f32 / n.x, j as f32 / n.y) * 2.0 * s.half - s.half;
            let p = s.at + s.turn(q).as_dvec2();
            most = most.max(crate::world::land_abs(p.x, p.y).0);
        } }
        most - s.floor()
    }).collect();
    over.sort_by(f32::total_cmp);
    println!("RESULT ground over the floor: median {:.2} m, one in ten {:.2}, one in fifty {:.2}, most {:.2}", over[over.len() / 2], over[over.len() * 9 / 10], over[over.len() * 49 / 50], over[over.len() - 1]);
    let (n, mut bad) = (ask("N", 24), 0);
    for s in all.iter().skip(ask("FROM", 7)).step_by((all.len() / n).max(1)) {
        let i = s.inner.unwrap();
        let m = crate::inside::make(s.k).unwrap();
        let g = m.plan.gates.iter().find(|g| g.outer).unwrap();
        let mid = g.hinge + g.along * 0.44;
        let at = |q: Vec2| crate::world::to_local2(s.at) + s.turn(q);
        let start = at(mid - Vec2::Y * 4.0);
        let to = s.turn(Vec2::Y);
        t.spot = start;
        t.begin("");
        t.sc.place_world(start, to.x.atan2(to.y));
        t.go(Vec2::ZERO, None, 1, 0.4);
        let mut far = f32::MAX;
        for _ in 0..70 {
            // straight at the door, and 1.5 m in
            let q = s.mine(crate::world::to_abs2(t.sc.place));
            let aim = if q.y < -s.half.y - 0.3 { mid - Vec2::Y * 0.2 } else { mid + Vec2::Y * 1.6 };
            far = q.y + s.half.y;
            if far > 1.0 {
                break;
            }
            t.go(s.turn((aim - q).normalize_or_zero()), None, 1, 0.1);
        }
        let y = t.sc.act.ground() - s.floor();
        let ok = far > 0.6 && y.abs() < 0.08;
        bad += !ok as usize;
        if !ok {
            let drop = -(crate::world::terrain_h(at(mid - Vec2::Y * 0.6).x, at(mid - Vec2::Y * 0.6).y) - s.floor());
            println!("RESULT house {} trade {} ({:.0} x {:.0} m, {} storeys, the door {drop:.2} m over the ground): they got {far:.2} m in, feet {y:.2} over the floor, {}", s.k, i.trade, s.half.x * 2.0, s.half.y * 2.0, i.storeys, t.last);
        }
    }
    println!("RESULT {bad} of {n} houses cannot be entered");
}
