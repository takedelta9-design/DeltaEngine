// Scalable 100-NPC crowd system with:
// 1) Full randomized Character Creator NPCs (shared Data, Bank, and Tailor; lazy Hero GPU pool <= 8 slots).
// 2) Dynamic level of detail for everybody else. From near to far: the few nearest in full (studio.rs), then their own body as a mesh in
//    three sizes (npc_lod.rs), and only far away (never nearer than NEAREST_PICTURE) live pictures of that mesh (npc_imp.rs). What counts
//    is how large they appear: zooming in brings the detail back. Mesh and picture share their pixels where one turns into the other.
// 3) A governor watches the frame time: a slow game first has fewer people in full (never less than LEAST_HEROES: they are what costs),
//    then brings the distances of the meshes nearer; a fast one does the opposite. Colliding / stumbling / falling people stay in full.
// 4) Rapier Physics Bubble (<= 8 active 20-part ragdolls near the player) + 4-tier GTA Euphoria collisions.
use crate::creator::stage::body::PART_CHEST;
use crate::creator::{stage, Scene};
use crate::daylight;
use crate::npc_imp::{BakeJob, BakeU, ImpG, ImpInst, MAX_BAKES};
use crate::npc_lod::{Who, LEVELS};
use crate::studio::{CharGpu, Studio};
use glam::{Mat4, Vec2, Vec3};

pub const MAX_NPCS: usize = 100;
pub const MAX_HERO_SLOTS: usize = 6;
const MAX_PHYS_NPCS: usize = 6;
const HERO_ENTER_DIST: f32 = 16.0;
const HERO_EXIT_DIST: f32 = 18.5;
// seconds in which somebody goes from mesh to full detail or back, the two sharing the pixels, instead of changing from one picture to the next
const HAND_OVER: f32 = 0.3;
const LEAST_HEROES: usize = 2;
const START_HEROES: usize = 4;
const START_BAKES: usize = 6;
const MESH_TO: [f32; LEVELS] = [9.0, 22.0, 46.0]; // metres each size of mesh is used to (a person of 1.75 m seen through a lens of 60 degrees)
const NEAREST_PICTURE: f32 = 30.0; // whatever the frame rate
const CHANGE: f32 = 5.0; // metres over which a mesh turns into a picture
const FARTHEST: f32 = 165.0;
const PHYS_ENTER_DIST: f32 = 12.0;
const PHYS_EXIT_DIST: f32 = 14.5;
const MOST_FOLK: usize = 3; // of the townspeople, as long as nobody falls

#[derive(Clone, Copy)]
struct ImpSnap {
    valid: bool,
    dir: Vec3,
    right: Vec3,
    up: Vec3,
}

impl Default for ImpSnap {
    fn default() -> Self {
        Self { valid: false, dir: Vec3::Z, right: Vec3::X, up: Vec3::Y }
    }
}

pub struct Npc {
    pub id: u32,
    pub scene: Scene,
    pub hero_slot: Option<usize>,
    pub full: f32, // of somebody with a hero slot: 0 only the mesh .. 1 only full detail
    leaving: bool, // on the way from full detail to the mesh: the slot is given up once they are there
    shown: bool,   // has been looked at before, so that a change would be seen
    pub imp_slot: usize,
    pub in_phys: bool,
    snap: [ImpSnap; 2],
    curr_snap: usize,
    blend_t: f32,
    blend_dur: f32,
    age_since_bake: f32,
    pub level: usize, // the size of their mesh, LEVELS: a picture
    levels: [usize; 2], // the same as each eye last saw them (view.rs)
    eye: usize,         // whom their pictures are taken for: they are right from where that one stands only
    pub mix: f32,     // 0 only the mesh .. 1 only the picture
    bones: Vec<[f32; 4]>,
    bent: u32, // the moment (view.rs) they are from
    host: bool, // the physics of the second player holds them: that one is nearer
    pub home: Vec2,
    pub goal: Option<Vec2>,
    gait: usize,
    wait: f32,
    stuck: f32,
    last_pos: Vec2,
    emote_cd: f32,
    pub hit_cd: f32,
    recover_wait: f32,
    was_down: bool,
    rng: u32,
    last_slope: (Vec2, [u32; 7], Vec2),
    pub desc: String,
    pub folk: Option<Box<crate::folk::Body>>, // somebody of the town, with a day of their own
    pub hidden: bool, // on a storey that is cut away
    growing: bool, // their hair is
}

impl Npc {
    fn rnd(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.rng >> 8) as f32 / 16777216.0
    }

    pub fn is_hero(&self) -> bool {
        self.hero_slot.is_some() && !self.leaving
    }

    pub fn is_ragdoll_busy(&self) -> bool {
        let rag = self.scene.world_ragdoll_state();
        !self.scene.on_their_feet() || rag == "balance"
    }

    pub fn has_impostor_bake(&self) -> bool {
        self.snap[self.curr_snap].valid
    }

    fn pick_goal(&mut self, player_pos: Vec2, others: &[Vec2], my_idx: usize) {
        // Keep the crowd roaming naturally within ~36 m of the player
        let anchor = if self.home.distance_squared(player_pos) > 30.0 * 30.0 {
            self.home = player_pos + (self.home - player_pos).normalize_or(Vec2::X) * 18.0;
            self.home
        } else {
            self.home
        };
        let me = self.scene.place;
        let mut best: Option<(f32, Vec2, f32)> = None;
        for _ in 0..14 {
            let (sa, ca) = (self.rnd() * std::f32::consts::TAU).sin_cos();
            let dist = 4.5 + self.rnd() * 11.5;
            let cand = anchor + Vec2::new(sa, ca) * dist;
            let d2 = cand.distance_squared(me);
            if d2 < 9.0 || cand.distance_squared(player_pos) > 36.0 * 36.0 {
                continue;
            }
            let (h, water) = crate::world::land(cand.x, cand.y);
            if h <= water + 0.55 {
                continue;
            }
            let n = crate::world::terrain_normal(cand.x, cand.y);
            if n.y < 0.78 {
                continue;
            }
            if self.in_phys && self.scene.stage.out(cand, h, 0.65).length_squared() > 0.0025 {
                continue;
            }
            if others.iter().enumerate().any(|(j, o)| j != my_idx && o.distance_squared(cand) < 2.25) {
                continue;
            }
            let d = d2.sqrt();
            let score = n.y * 2.0 - (d - 8.5).abs() * 0.08 + self.rnd() * 0.35;
            if best.is_none_or(|(bs, _, _)| score > bs) {
                best = Some((score, cand, d));
            }
        }
        if let Some((_, g, d)) = best {
            self.goal = Some(g);
            self.gait = if d > 10.5 && self.rnd() < 0.20 { 1 } else { 0 };
            self.stuck = 0.0;
            self.last_pos = me;
        } else {
            self.goal = None;
            self.wait = 1.5 + self.rnd() * 1.5;
        }
    }

    fn think(&mut self, dt: f32, player_pos: Vec2, player_head: Vec3, all_pos: &[Vec2], my_idx: usize, wander: bool) {
        self.hit_cd = (self.hit_cd - dt).max(0.0);
        self.emote_cd = (self.emote_cd - dt).max(0.0);

        if self.is_ragdoll_busy() {
            self.was_down = true;
            self.recover_wait = 1.15;
            self.goal = None;
            let head = self.scene.world_head();
            let ahead = self.scene.world_facing();
            let look_dir = if self.scene.hunger.dead() { Vec3::new(ahead.sin(), 0.0, ahead.cos()) } else { (player_head - head).normalize_or(Vec3::Z) };
            self.scene.set_world_steer(Vec2::ZERO, None, 0, (head - look_dir * 2.0, look_dir));
            return;
        }
        if self.was_down {
            self.was_down = false;
            self.home = self.scene.place;
            if let Some(f) = &mut self.folk {
                f.shaken();
            }
        }

        let me = self.scene.place;
        let head = self.scene.world_head();

        if self.recover_wait > 0.0 {
            self.recover_wait = (self.recover_wait - dt).max(0.0);
            let look_dir = (player_head - head).normalize_or(Vec3::Z);
            self.scene.set_world_steer(Vec2::ZERO, None, 0, (head - look_dir * 2.5, look_dir));
            return;
        }

        if self.folk.is_some() {
            let r = self.rnd();
            let mut f = self.folk.take().unwrap();
            f.drive(&mut self.scene, dt, (player_pos, player_head), all_pos, r);
            self.folk = Some(f);
            return;
        }

        if !wander {
            self.goal = None;
            let to_p = player_head - head;
            let look_dir = if to_p.length_squared() < 100.0 {
                to_p.normalize_or(Vec3::Z)
            } else {
                let (sy, cy) = self.scene.world_facing().sin_cos();
                Vec3::new(sy, 0.0, cy)
            };
            self.scene.set_world_steer(Vec2::ZERO, None, 0, (head - look_dir * 2.5, look_dir));
            if self.hero_slot.is_some() && self.emote_cd <= 0.0 && self.rnd() < dt * 0.14 {
                let idx = (self.rnd() * 4.0) as usize & 3;
                let _ = self.scene.world_emote(idx);
                self.emote_cd = 10.0 + self.rnd() * 12.0;
            }
            return;
        }

        if self.wait > 0.0 {
            self.wait = (self.wait - dt).max(0.0);
            let to_p = player_head - head;
            let look_dir = if to_p.length_squared() < 72.0 {
                to_p.normalize_or(Vec3::Z)
            } else {
                let (sy, cy) = self.scene.world_facing().sin_cos();
                Vec3::new(sy, 0.0, cy)
            };
            self.scene.set_world_steer(Vec2::ZERO, None, 0, (head - look_dir * 2.5, look_dir));
            if self.hero_slot.is_some() && self.emote_cd <= 0.0 && self.wait > 1.8 && self.rnd() < dt * 0.25 {
                let idx = (self.rnd() * 4.0) as usize & 3;
                let _ = self.scene.world_emote(idx);
                self.emote_cd = 9.0 + self.rnd() * 10.0;
            }
            if self.wait <= 0.0 {
                self.pick_goal(player_pos, all_pos, my_idx);
            }
            return;
        }

        if self.goal.is_none() {
            self.pick_goal(player_pos, all_pos, my_idx);
        }

        let Some(goal) = self.goal else {
            let (sy, cy) = self.scene.world_facing().sin_cos();
            let look_dir = Vec3::new(sy, 0.0, cy);
            self.scene.set_world_steer(Vec2::ZERO, None, 0, (head - look_dir * 2.5, look_dir));
            return;
        };

        let to_goal = goal - me;
        let dist_sq = to_goal.length_squared();
        if dist_sq < 0.85 * 0.85 {
            self.goal = None;
            self.wait = 1.6 + self.rnd() * 3.8;
            let to_p = player_head - head;
            let look_dir = if to_p.length_squared() < 81.0 {
                to_p.normalize_or(Vec3::Z)
            } else {
                Vec3::new(to_goal.x, 0.0, to_goal.y).normalize_or(Vec3::Z)
            };
            self.scene.set_world_steer(Vec2::ZERO, None, 0, (head - look_dir * 2.5, look_dir));
            return;
        }
        let dist = dist_sq.sqrt();

        self.stuck += dt;
        if self.stuck > 2.6 {
            if me.distance_squared(self.last_pos) < 0.09 {
                self.pick_goal(player_pos, all_pos, my_idx);
            }
            self.stuck = 0.0;
            self.last_pos = me;
        }

        let mut dir = to_goal * (1.0 / dist);
        // Fast O(N) crowd separation using squared distance check
        for (j, &o) in all_pos.iter().enumerate() {
            if j == my_idx {
                continue;
            }
            let diff = me - o;
            let d2 = diff.length_squared();
            if d2 > 0.0025 && d2 < 2.25 {
                let d = d2.sqrt();
                dir += diff * (0.72 / d - 0.48);
            }
        }
        dir = dir.normalize_or(Vec2::Y);
        let ahead = me + dir * 1.4;
        let (ah, aw) = crate::world::land(ahead.x, ahead.y);
        if ah <= aw + 0.35 {
            self.goal = None;
            self.wait = 0.6;
            self.scene.set_world_steer(Vec2::ZERO, None, 0, (head - Vec3::Z * 2.0, Vec3::Z));
            return;
        }

        let gait = if dist < 3.0 { 0 } else { self.gait };
        let look_dir = if me.distance_squared(player_pos) < 30.25 {
            (player_head - head).normalize_or(Vec3::new(dir.x, 0.0, dir.y))
        } else {
            Vec3::new(dir.x, 0.0, dir.y)
        };
        self.scene.set_world_steer(dir, None, gait, (head - look_dir * 2.5, look_dir));
    }
}

// the slot and everything that was only for drawing in full are given back
fn demote(npc: &mut Npc, slot_owner: &mut [Option<u32>]) {
    if let Some(slot) = npc.hero_slot.take() {
        slot_owner[slot] = None;
        npc.scene.demote_impostor();
        npc.age_since_bake = 99.0; // (a new picture before it is needed)
    }
    (npc.full, npc.leaving, npc.scene.handed) = (0.0, false, 0.0);
}

fn hand_over(full: f32, leaving: bool, dt: f32) -> f32 {
    (full + if leaving { -dt } else { dt } / HAND_OVER).clamp(0.0, 1.0)
}

type Growth = (u32, Box<dyn FnOnce() -> crate::creator::Grown + Send>);
// the thread that grows the hair of those who come near
struct Grower(std::sync::mpsc::Sender<Growth>, std::sync::mpsc::Receiver<(u32, crate::creator::Grown)>);
impl Grower {
    fn new() -> Grower {
        let (tx, jobs) = std::sync::mpsc::channel::<Growth>();
        let (out, rx) = std::sync::mpsc::channel();
        let _ = std::thread::Builder::new().name("hair".into()).spawn(move || jobs.into_iter().all(|(id, f)| out.send((id, f())).is_ok()));
        Grower(tx, rx)
    }
}
// The second player, who stands among the others: drawn as one of them in full, stepped as a player
pub struct Guest {
    pub scene: Scene,
    pub gpu: CharGpu,
    pub eye: Vec3,  // where they look from
    pub over: bool, // and whether that is from above
    pub hit: f32,   // how hard they ran into somebody in the last step
}
pub struct NpcManager {
    pub npcs: Vec<Npc>,
    pub guest: Option<Box<Guest>>,
    turned: bool, // whoever is called the player at the moment is the second one (turn)
    pub wander: bool,
    hero_pool: Vec<CharGpu>,
    slot_owner: Vec<Option<u32>>, // NPC id owning each Hero slot
    pub hero_budget: usize,
    pub reach: f32, // the distances of the meshes, times this: the governor turns it
    frame: u32,
    pub as_if: Option<f32>, // for the tests: show everybody as if they were that many metres away
    pub bake_budget: usize,
    pub ema_ms: f32,
    low_fps_t: f32,
    high_fps_t: f32,
    steady_t: f32, // seconds at about 60 frames a second, as a screen that is waited for gives them
    free_imp_slots: Vec<usize>,
    next_id: u32,
    seed_seq: u32,
    pub last_bakes: usize,
    // Reusable per-frame scratch buffers (zero heap churn once warm)
    order: Vec<(usize, bool, f32, f32)>,
    want: Vec<bool>,
    all_pos: Vec<Vec2>,
    crowd: Vec<(usize, f32, bool, Vec3, f32)>,
    candidates: Vec<(usize, f32, f32, bool)>,
    cand_dur: Vec<f32>,
    jobs: Vec<(usize, f32, u32, Vec3, f32)>,
    bake_list: Vec<BakeJob>,
    insts: Vec<ImpInst>,
    grower: Option<Grower>,
    pub at_once: bool, // for the tests: nobody waits for their hair
    pub took: [f32; 6], // milliseconds of the last step: who is what, the player, the others, bumping, the physics, the skin
}

impl Default for NpcManager {
    fn default() -> Self {
        Self {
            npcs: Vec::new(),
            guest: None,
            turned: false,
            wander: true,
            hero_pool: Vec::new(),
            slot_owner: Vec::new(),
            hero_budget: START_HEROES,
            reach: 1.0,
            frame: 0,
            as_if: None,
            bake_budget: START_BAKES,
            ema_ms: 14.0,
            low_fps_t: 0.0,
            high_fps_t: 0.0,
            steady_t: 0.0,
            free_imp_slots: (0..MAX_NPCS).rev().collect(),
            next_id: 2, // 1 is reserved for the Player
            seed_seq: 1,
            last_bakes: 0,
            order: Vec::new(),
            want: Vec::new(),
            all_pos: Vec::new(),
            crowd: Vec::new(),
            candidates: Vec::new(),
            cand_dur: Vec::new(),
            jobs: Vec::new(),
            bake_list: Vec::new(),
            insts: Vec::new(),
            grower: None,
            at_once: cfg!(test),
            took: [0.0; 6],
        }
    }
}

const R_SUM: f32 = 0.64; // Combined standing shoulder/torso contact radius (metres)
const R_SUM_SQ: f32 = R_SUM * R_SUM;
// The player against somebody who stands close. How hard they were run into, and whether that one has something else to think of now.
// wait: seconds until that one feels the next push
fn bump(player: &mut Scene, other: &mut Scene, wait: &mut f32, dt: f32) -> (f32, bool) {
    let none = (0.0, false);
    let (mut peak_player_hit, mut stopped) = none;
    let p_mass = player.world_mass();
    let rises = other.world_ragdoll_state() == "rise";
    if player.place.distance_squared(other.place) > 2.25 || !other.on_their_feet() && !rises || other.settle.is_some() {
        return none;
    }
    let p_hips = player.world_hips();
    let n_hips = other.world_hips();
    if rises {
        // whoever gets up is given room to do it
        let d = Vec2::new(n_hips.x - p_hips.x, n_hips.z - p_hips.z);
        if d.length() < R_SUM && (p_hips.y - n_hips.y).abs() < 1.15 {
            player.world_shove_mover(-d.normalize_or(Vec2::X) * (0.40 * dt).min(R_SUM - d.length()));
        }
        return none;
    }
    if (p_hips.y - n_hips.y).abs() > 1.15 {
        return none;
    }
    let d = Vec2::new(n_hips.x - p_hips.x, n_hips.z - p_hips.z);
    let dist_sq = d.length_squared();
    if dist_sq >= R_SUM_SQ {
        return none;
    }
    let dist = dist_sq.sqrt();
    let n = if dist > 1e-4 { d * (1.0 / dist) } else { Vec2::X };
    let pen = R_SUM - dist;

    let vp = Vec2::new(player.going.x, player.going.z);
    let vn = other.world_speed();
    let closing = (vp - vn).dot(n);
    let p_into = vp.dot(n).max(0.0);
    let n_into = (-vn.dot(n)).max(0.0);
    let npc_puppet = other.world_is_puppet();
    // (who is off their feet already is only struck again by somebody who is faster than they are)
    let hit_speed = if npc_puppet { closing.max(p_into) } else { closing };
    if npc_puppet {
        let (w_p, w_n) = if hit_speed > 2.2 { (0.24, 0.76) } else { (0.55, 0.45) };
        let corr = pen * (1.0 - (-dt * 28.0).exp()).max(0.55);
        player.world_shove_mover(-n * (corr * w_p));
        other.world_shove_mover(n * (corr * w_n));
    } else {
        let corr = (pen * 0.25).min(0.04);
        player.world_shove_mover(-n * corr);
    }

    // Whoever is walked, jogged or run into takes it in four degrees; what they do about it is up to their body
    if *wait <= 0.0 && hit_speed > 0.50 {
        let mr = (p_mass / other.world_mass().max(45.0)).clamp(0.80, 1.45);
        // (nobody hands on more than they bring along)
        let most = |f: f32, secs: f32| f.min(p_mass * hit_speed * if hit_speed > 3.55 { 0.85 } else { 0.65 } / secs);
        let dir3 = Vec3::new(n.x, 0.0, n.y);
        let already_stumbling = !npc_puppet;
        // (whoever runs into somebody comes out of step for it, and goes on)
        if hit_speed > 1.9 {
            player.world_shove(PART_CHEST, -dir3 * (p_mass * (0.10 * hit_speed).min(0.55) / 0.13), 0.16);
        }

        if hit_speed > 3.55 || (already_stumbling && hit_speed > 2.0) {
            let f = ((1480.0 + (hit_speed - 3.55).max(0.0) * 240.0).min(1850.0) + if already_stumbling { 280.0 } else { 0.0 }) * mr;
            other.world_shove(PART_CHEST, (dir3 + Vec3::Y * 0.10).normalize() * most(f, 0.28), 0.28);
            other.world_shove(5, dir3 * (190.0 * mr), 0.16);
            *wait = 0.45;
            stopped = true;
            player.world_flinch(-dir3);
            peak_player_hit = peak_player_hit.max(hit_speed);
        } else if hit_speed > 2.45 || (already_stumbling && hit_speed > 1.35) {
            let f = (1020.0 + (hit_speed - 2.45).max(0.0) * 380.0 + if already_stumbling { 260.0 } else { 0.0 }) * mr;
            other.world_shove(PART_CHEST, (dir3 + Vec3::Y * 0.08).normalize() * most(f, 0.26), 0.26);
            *wait = 0.40;
            stopped = true;
            player.world_flinch(-dir3);
            peak_player_hit = peak_player_hit.max(hit_speed);
        } else if hit_speed > 1.35 {
            let f = (540.0 + (hit_speed - 1.35) * 340.0) * mr;
            other.world_shove(PART_CHEST, (dir3 + Vec3::Y * 0.05).normalize() * most(f, 0.24), 0.24);
            *wait = 0.36;
            stopped = true;
            player.world_flinch(-dir3);
            peak_player_hit = peak_player_hit.max(hit_speed);
        } else {
            // at a walk: brushed, and moved aside
            other.world_flinch(dir3);
            *wait = 0.28;
            player.world_flinch(-dir3);
            peak_player_hit = peak_player_hit.max(hit_speed * 0.5);
        }
    } else if n_into > 1.6 && *wait <= 0.0 {
        let dir3 = Vec3::new(n.x, 0.0, n.y);
        player.world_flinch(-dir3);
        other.world_flinch(dir3);
        *wait = 0.35;
        peak_player_hit = peak_player_hit.max(n_into * 0.6);
    }
    (peak_player_hit, stopped)
}
pub const SEEN: f32 = 600.0; // so far off the two players still see one another: there they are three pixels high
// a player's step, in its parts: whoever sits is worked out by settle.rs
fn before(player: &mut Scene, dt: f32) {
    if player.settle.is_some() { player.step_seated(dt) } else { player.step_pre_phys(dt) }
}
fn after(player: &mut Scene, dt: f32) {
    if player.settle.is_none() {
        player.step_post_phys(dt);
    }
}
fn alone(player: &mut Scene, dt: f32) {
    if player.settle.is_none() {
        return player.step_world(dt);
    }
    before(player, dt);
    let bodies = player.stage.bodies;
    player.stage.bodies &= player.settle.is_none();
    stage::live(player, dt);
    player.stage.bodies = bodies;
    after(player, dt);
}
// whose physics somebody is in
fn host<'a>(player: &'a mut Scene, guest: &'a mut Option<Box<Guest>>, second: bool) -> &'a mut stage::Stage {
    match guest {
        Some(g) if second => &mut g.scene.stage,
        _ => &mut player.stage,
    }
}
impl NpcManager {
    // The two players change places: what is done with `player` from here on is done with the second one, and once more to get back.
    // The things of the world go with them
    pub fn turn(&mut self, player: &mut Scene) {
        let Some(g) = &mut self.guest else { return };
        player.stage.lend(&mut g.scene.stage);
        std::mem::swap(player, &mut g.scene);
        player.stage.stores.also = Some(crate::world::to_abs2(g.scene.place));
        self.turned = !self.turned;
    }
    // Somebody joins, with nothing in their hands yet
    pub fn join(&mut self, player: &mut Scene, scene: Scene, gpu: CharGpu) {
        self.part(player);
        let eye = scene.world_head();
        let mut g = Box::new(Guest { scene, gpu, eye, over: false, hit: 0.0 });
        g.scene.stage.items.clear();
        g.scene.stage.second = true;
        g.scene.stage.bodies = player.stage.bodies;
        self.guest = Some(g);
    }
    // They leave. What they had with them has to be put away before (saves.rs)
    pub fn part(&mut self, player: &mut Scene) -> Option<Box<Guest>> {
        if self.turned {
            self.turn(player);
        }
        for n in self.npcs.iter_mut().filter(|n| n.host) {
            n.scene.stage.clear_body_from_host(host(player, &mut self.guest, true));
            (n.host, n.in_phys) = (false, false);
        }
        player.stage.stores.also = None;
        self.guest.take()
    }
    pub fn hero_pool_len(&self) -> usize {
        self.hero_pool.len()
    }

    pub fn counts(&self) -> (usize, usize) {
        let heroes = self.npcs.iter().filter(|n| n.is_hero()).count();
        (heroes, self.npcs.len().saturating_sub(heroes))
    }

    // in full, as a mesh, as a picture
    pub fn sizes(&self) -> (usize, usize, usize) {
        let (heroes, rest) = self.counts();
        let far = self.npcs.iter().filter(|n| !n.is_hero() && n.mix >= 1.0).count();
        (heroes, rest - far, far)
    }

    // The wide shadow map is only drawn when the camera has moved on; people walk meanwhile and would leave their shadows behind
    pub fn shadow_turn(&self) -> bool {
        (self.frame & 3) == 0 && self.npcs.iter().any(|n| n.mix < 1.0 || n.hero_slot.is_some())
    }

    pub fn visible_heroes(&self, cam_pos: Vec3) -> Vec<(&Scene, &CharGpu)> {
        let mut out = Vec::new();
        out.extend(self.guest.iter().filter(|g| cam_pos.distance_squared(g.scene.world_hips()) < SEEN * SEEN).map(|g| (&g.scene, &g.gpu)));
        for n in &self.npcs {
            if let Some(slot) = n.hero_slot.filter(|_| !n.hidden) {
                if cam_pos.distance_squared(n.scene.world_hips()) < 160.0 * 160.0 {
                    out.push((&n.scene, &self.hero_pool[slot]));
                }
            }
        }
        out
    }

    pub fn visible_hero_proxies(&self, cam_pos: Vec3, out: &mut [[f32; 4]], mut count: usize) -> usize {
        if let Some(g) = self.guest.as_ref().filter(|g| count < out.len() && cam_pos.distance_squared(g.scene.world_hips()) < SEEN * SEEN) {
            let hips = g.scene.world_hips();
            out[count] = [hips.x, g.scene.act.ground(), hips.z, g.scene.world_yaw()];
            count += 1;
        }
        if self.npcs.is_empty() || self.hero_pool.is_empty() || count >= out.len() {
            return count;
        }
        for n in &self.npcs {
            if n.hero_slot.is_some() && !n.hidden {
                let hips = n.scene.world_hips();
                if cam_pos.distance_squared(hips) < 160.0 * 160.0 {
                    out[count] = [hips.x, n.scene.act.ground(), hips.z, n.scene.world_yaw()];
                    count += 1;
                    if count >= out.len() {
                        break;
                    }
                }
            }
        }
        count
    }

    // The governor: slow frames leave fewer people in full, then bring the distances of the meshes nearer; fast ones do the opposite
    pub fn feed_frame_dt(&mut self, raw_dt: f32) {
        let ms = (raw_dt * 1000.0).clamp(2.0, 120.0);
        self.ema_ms = self.ema_ms * 0.90 + ms * 0.10;
        if self.ema_ms > 18.0 {
            self.low_fps_t += raw_dt;
            self.high_fps_t = 0.0;
            self.steady_t = 0.0;
            if self.low_fps_t >= 0.25 {
                // (somebody in full costs 3 to 4 ms, eighty meshes less than one)
                if self.hero_budget > LEAST_HEROES {
                    self.hero_budget -= 1;
                } else {
                    self.reach = (self.reach - 0.10).max(0.65);
                }
                self.bake_budget = (self.bake_budget.saturating_sub(1)).max(2);
                self.low_fps_t = 0.0;
            }
        } else if self.ema_ms < 14.5 {
            self.high_fps_t += raw_dt;
            self.low_fps_t = 0.0;
            if self.high_fps_t >= 1.20 {
                if self.reach >= 1.0 && self.hero_budget < MAX_HERO_SLOTS {
                    self.hero_budget += 1;
                } else {
                    self.reach = (self.reach + 0.10).min(1.5);
                }
                self.bake_budget = (self.bake_budget + 1).min(6);
                self.high_fps_t = 0.0;
            }
        } else {
            self.low_fps_t = (self.low_fps_t - raw_dt * 0.5).max(0.0);
            self.high_fps_t = (self.high_fps_t - raw_dt * 0.5).max(0.0);
            // Where a picture waits for the screen, 60 a second never gets under 14.5 ms, and what a hitch took away
            // would stay away. So after a long steady spell one step comes back, never past where the game started.
            if (16.2..17.2).contains(&self.ema_ms) {
                self.steady_t += raw_dt;
                if self.steady_t >= 20.0 {
                    if self.reach < 1.0 {
                        self.reach = (self.reach + 0.10).min(1.0);
                    } else if self.hero_budget < START_HEROES {
                        self.hero_budget += 1;
                    }
                    self.bake_budget = (self.bake_budget + 1).min(START_BAKES);
                    self.steady_t = 0.0;
                }
            } else {
                self.steady_t = 0.0;
            }
        }
    }

    pub fn spawn(&mut self, player: &mut Scene, st: &Studio, fwd_xz: Vec2, time_s: f32) -> Result<String, String> {
        self.spawn_many(1, player, st, fwd_xz, time_s)
    }

    pub fn spawn_many(&mut self, count: usize, player: &mut Scene, st: &Studio, fwd_xz: Vec2, time_s: f32) -> Result<String, String> {
        let avail = MAX_NPCS.saturating_sub(self.npcs.len());
        if avail == 0 {
            return Err(format!("NPC limit reached ({MAX_NPCS}) — press O to clear"));
        }
        let to_spawn = count.min(avail);
        let fwd = fwd_xz.normalize_or(Vec2::Y);
        let right = Vec2::new(-fwd.y, fwd.x);
        let base = player.place;

        let mut spawned = 0usize;
        let mut last_desc = String::new();
        let mut others: Vec<Vec2> = self.npcs.iter().map(|n| n.scene.place).collect();
        let mut spawn_rng = (self.seed_seq.wrapping_mul(747796405) ^ ((time_s * 1000.0) as u32)).max(1);
        let next_f = |r: &mut u32| -> f32 {
            *r = r.wrapping_mul(1664525).wrapping_add(1013904223);
            (*r >> 8) as f32 / 16777216.0
        };

        for idx_in_batch in 0..to_spawn {
            let Some(imp_slot) = self.free_imp_slots.pop() else { break };
            let mut chosen: Option<Vec2> = None;

            if to_spawn == 1 {
                // Single spawn: place right in front of the player
                'single: for dist in [3.4f32, 4.4, 5.5, 2.6, 6.8, 8.5] {
                    for deg in [0.0f32, 22.0, -22.0, 45.0, -45.0, 72.0, -72.0, 110.0, -110.0, 160.0] {
                        let (sr, cr) = deg.to_radians().sin_cos();
                        let dir = fwd * cr + right * sr;
                        let cand = base + dir * dist;
                        let (h, water) = crate::world::land(cand.x, cand.y);
                        if h <= water + 0.45 || crate::world::terrain_normal(cand.x, cand.y).y < 0.78 {
                            continue;
                        }
                        if player.stage.out(cand, h, 0.55).length_squared() > 0.0025 {
                            continue;
                        }
                        if others.iter().any(|o| o.distance_squared(cand) < 1.35 * 1.35) {
                            continue;
                        }
                        chosen = Some(cand);
                        break 'single;
                    }
                }
            } else {
                // Crowd batch spawn: spread cleanly across concentric rings (3.5 m .. 30 m)
                let ring_min = 3.5 + (idx_in_batch as f32 / to_spawn.max(1) as f32) * 16.0;
                for attempt in 0..28 {
                    let spread = if attempt < 14 { 0.85 } else { std::f32::consts::PI };
                    let ang = (next_f(&mut spawn_rng) * 2.0 - 1.0) * spread;
                    let dist = ring_min + next_f(&mut spawn_rng) * 12.0;
                    let (sa, ca) = ang.sin_cos();
                    let dir = fwd * ca + right * sa;
                    let cand = base + dir * dist;
                    let (h, water) = crate::world::land(cand.x, cand.y);
                    if h <= water + 0.45 || crate::world::terrain_normal(cand.x, cand.y).y < 0.74 {
                        continue;
                    }
                    if dist < 20.0 && player.stage.out(cand, h, 0.55).length_squared() > 0.0064 {
                        continue;
                    }
                    if others.iter().any(|o| o.distance_squared(cand) < 1.35 * 1.35) {
                        continue;
                    }
                    chosen = Some(cand);
                    break;
                }
            }
            let at = chosen.unwrap_or_else(|| {
                let (sa, ca) = ((idx_in_batch as f32) * 2.3999632).sin_cos(); // golden angle fallback
                let r = 3.8 + (idx_in_batch as f32).sqrt() * 2.4;
                base + Vec2::new(ca, sa) * r
            });

            let id = self.next_id;
            self.next_id += 1;
            self.seed_seq = self.seed_seq.wrapping_add(1);
            let time_bits = (time_s * 1000.0) as u32;
            let pos_bits = (at.x.to_bits() ^ at.y.to_bits().rotate_left(13)).wrapping_mul(2654435761);
            let seed = (self.seed_seq.wrapping_mul(747796405) ^ time_bits.wrapping_mul(2891336453) ^ pos_bits).max(1);

            let mut sc = Scene::new_random_npc_crowd(player, st, seed);
            sc.stage.trunks = player.stage.trunks.clone();
            sc.stage.debris = player.stage.debris.clone();
            sc.stage.trunks_dirty = true;
            sc.stage.debris_dirty = true;
            sc.stage.bodies = player.stage.bodies;
            let to_p = base - at;
            let yaw = to_p.x.atan2(to_p.y) + ((seed % 7) as f32 - 3.0) * 0.28;
            sc.place_world_crowd(at, yaw);

            let sex = if sc.c.base.m[0] < 0.5 { "F" } else { "M" };
            let age = sc.c.base.m[1].round() as i32;
            last_desc = format!("NPC #{} ({}, {}y)", id - 1, sex, age);

            let mut npc = Npc {
                id,
                scene: sc,
                hero_slot: None,
                full: 0.0,
                leaving: false,
                shown: false,
                imp_slot,
                in_phys: false,
                snap: [ImpSnap::default(); 2],
                curr_snap: 0,
                blend_t: 1.0,
                blend_dur: 0.16,
                age_since_bake: 99.0, // forces immediate priority bake
                level: 0,
                levels: [0; 2],
                eye: 0,
                bent: 0,
            host: false,
                mix: 0.0,
                bones: vec![],
                home: at,
                goal: None,
                gait: 0,
                wait: if (seed % 5) == 0 { 0.35 } else { 0.0 },
                stuck: 0.0,
                last_pos: at,
                emote_cd: 5.0 + (seed % 9) as f32,
                hit_cd: 0.0,
                recover_wait: 0.0,
                was_down: false,
                rng: seed ^ 0x9E37_79B9,
                last_slope: (Vec2::splat(f32::NAN), [0; 7], Vec2::ZERO),
                desc: last_desc.clone(),
                folk: None,
                hidden: false,
                growing: false,
            };
            others.push(at);
            let my_idx = others.len() - 1;
            if self.wander {
                npc.pick_goal(base, &others, my_idx);
            }
            self.npcs.push(npc);
            spawned += 1;
        }

        // Immediately promote the closest newly spawned NPCs (up to hero_budget) so spawning 1 NPC shows full Hero right away!
        let cam_approx = player.world_hips() + Vec3::new(-fwd.x * 3.2, 0.8, -fwd.y * 3.2);
        self.update_lods(player, st, cam_approx);

        if spawned == 1 {
            Ok(format!("Spawned {}  ({} active)", last_desc, self.npcs.len()))
        } else {
            let (h, imp) = self.counts();
            Ok(format!("Spawned {} NPCs  ({} total: {} hero · {} imp)", spawned, self.npcs.len(), h, imp))
        }
    }

    // somebody of the town, who stands or sits somewhere already
    pub fn add(&mut self, player: &mut Scene, mut sc: Scene, folk: crate::folk::Body, yaw: f32) -> bool {
        let Some(imp_slot) = self.free_imp_slots.pop() else { return false };
        let id = self.next_id;
        self.next_id += 1;
        sc.stage.trunks = player.stage.trunks.clone();
        sc.stage.debris = player.stage.debris.clone();
        (sc.stage.trunks_dirty, sc.stage.debris_dirty) = (true, true);
        sc.stage.bodies = player.stage.bodies;
        let (at, seed) = (sc.place, worldsim::grid::hash(folk.who) | 1);
        let _ = yaw;
        self.npcs.push(Npc {
            id,
            scene: sc,
            hero_slot: None,
            full: 0.0,
            leaving: false,
            shown: false,
            imp_slot,
            in_phys: false,
            snap: [ImpSnap::default(); 2],
            curr_snap: 0,
            blend_t: 1.0,
            blend_dur: 0.16,
            age_since_bake: 99.0,
            level: 0,
            levels: [0; 2],
            eye: 0,
            bent: 0,
            host: false,
            mix: 0.0,
            bones: vec![],
            home: at,
            goal: None,
            gait: 0,
            wait: 0.0,
            stuck: 0.0,
            last_pos: at,
            emote_cd: 5.0,
            hit_cd: 0.0,
            recover_wait: 0.0,
            was_down: false,
            rng: seed,
            last_slope: (Vec2::splat(f32::NAN), [0; 7], Vec2::ZERO),
            desc: folk.name.clone(),
            folk: Some(Box::new(folk)),
            hidden: false,
            growing: false,
        });
        true
    }
    pub fn remove(&mut self, player: &mut Scene, st: &Studio, id: u32) {
        let Some(k) = self.npcs.iter().position(|n| n.id == id) else { return };
        let mut n = self.npcs.remove(k);
        n.scene.stage.clear_body_from_host(host(player, &mut self.guest, n.host != self.turned));
        n.scene.demote_impostor();
        if let Some(o) = n.hero_slot.and_then(|s| self.slot_owner.get_mut(s)) {
            *o = None;
        }
        self.free_imp_slots.push(n.imp_slot);
        if let Some(imp) = st.impostors.borrow_mut().as_mut() {
            imp.lod.forget_one(id);
        }
    }

    // Takes away the people who were spawned. Townspeople stay: they would be back a moment later, and the places they
    // have in their houses would stay taken.
    pub fn clear(&mut self, player: &mut Scene, st: &Studio) -> usize {
        let spawned: Vec<u32> = self.npcs.iter().filter(|n| n.folk.is_none()).map(|n| n.id).collect();
        for &id in &spawned {
            self.remove(player, st, id);
        }
        if self.npcs.is_empty() {
            if let Some(imp) = st.impostors.borrow_mut().as_mut() {
                imp.clear_active();
            }
        }
        spawned.len()
    }

    pub fn reposition(&mut self, player: &mut Scene, idx: usize, at: Vec2, yaw: f32) {
        if let Some(npc) = self.npcs.get_mut(idx) {
            npc.scene.stage.clear_body_from_host(host(player, &mut self.guest, npc.host != self.turned));
            if npc.hero_slot.is_some() {
                npc.scene.place_world(at, yaw);
            } else {
                npc.scene.place_world_crowd(at, yaw);
            }
            npc.home = at;
            npc.goal = None;
            npc.hit_cd = 0.0;
            npc.recover_wait = 0.0;
            npc.was_down = false;
            npc.age_since_bake = 99.0;
            npc.snap = [ImpSnap::default(); 2];
        }
    }

    // places count from somewhere else now (world.rs): everybody stays where they are in the world
    pub fn recentre(&mut self, player: &mut Scene, by: Vec2) {
        for npc in &mut self.npcs {
            npc.scene.stage.clear_body_from_host(host(player, &mut self.guest, npc.host != self.turned));
            npc.scene.recentre(by);
            let (at, yaw, high) = (npc.scene.place, npc.scene.world_facing(), npc.scene.act_ground());
            if npc.hero_slot.is_some() {
                npc.scene.place_world_high(at, yaw, high);
            } else {
                npc.scene.place_crowd_on(at, yaw, high);
            }
            npc.home += by;
            npc.last_pos += by;
            npc.goal = npc.goal.map(|g| g + by);
        }
    }

    pub fn sync_environment(&mut self, player: &Scene) {
        for npc in &mut self.npcs {
            if (npc.in_phys || npc.hero_slot.is_some()) && npc.host == self.turned {
                npc.scene.stage.trunks = player.stage.trunks.clone();
                npc.scene.stage.debris = player.stage.debris.clone();
            }
            npc.scene.stage.bodies = player.stage.bodies;
        }
    }

    // The player shoves whoever stands right before them, with so many newtons. Was there anybody?
    pub fn shoved(&mut self, player: &mut Scene, newton: f32) -> Option<u32> {
        let way = player.world_facing();
        let f = Vec2::new(way.sin(), way.cos());
        let (me, hips) = (player.place, player.world_hips());
        let off = |n: &Npc| n.scene.place - me;
        let there = |n: &&mut Npc| { let d = off(n); n.in_phys && d.length() < 1.25 && d.normalize_or_zero().dot(f) > 0.55 && (n.scene.world_hips().y - hips.y).abs() < 1.1 };
        let Some(n) = self.npcs.iter_mut().filter(there).min_by(|a, b| off(a).length().total_cmp(&off(b).length())) else {
            // nobody but the other player
            if let Some(g) = self.guest.as_mut().filter(|g| { let d = g.scene.place - me; d.length() < 1.25 && d.normalize_or_zero().dot(f) > 0.55 && (g.scene.world_hips().y - hips.y).abs() < 1.15 }) {
                g.scene.world_shove(PART_CHEST, (Vec3::new(f.x, 0.0, f.y) + Vec3::Y * 0.05).normalize() * newton, 0.24);
            }
            return None;
        };
        let d = (off(n).normalize_or_zero() + f).normalize_or(f);
        let mr = (player.world_mass() / n.scene.world_mass().max(45.0)).clamp(0.80, 1.45);
        n.scene.world_shove(PART_CHEST, (Vec3::new(d.x, 0.0, d.y) + Vec3::Y * 0.05).normalize() * newton * mr, 0.24);
        (n.hit_cd, n.goal) = (0.35, None);
        Some(n.id)
    }

    // somebody is knocked off their feet by whoever stands there; `dies`: they do not get up again
    pub fn fell(&mut self, id: u32, from: Vec2, dies: bool) {
        let Some(n) = self.npcs.iter_mut().find(|n| n.id == id) else { return };
        let d = (n.scene.place - from).normalize_or(Vec2::Y);
        // (as hard as it takes to throw somebody of that weight, 3.6 m/s, and no harder: nobody flies)
        let newton = n.scene.world_mass() * 13.0;
        n.scene.world_shove(PART_CHEST, (Vec3::new(d.x, 0.0, d.y) + Vec3::Y * 0.06).normalize() * newton, 0.28);
        n.scene.world_fell(Vec3::new(d.x, 0.0, d.y));
        (n.hit_cd, n.goal) = (0.6, None);
        if dies {
            n.scene.hunger.die();
        }
    }

    pub fn status_summary(&self) -> String {
        if self.npcs.is_empty() {
            return "None spawned".to_string();
        }
        let (heroes, near, imps) = self.sizes();
        let down = self.npcs.iter().filter(|n| n.is_ragdoll_busy()).count();
        if down > 0 {
            format!("{} ({heroes} full · {near} mesh · {imps} far · {down} ragdoll)", self.npcs.len())
        } else {
            format!("{} ({heroes} full · {near} mesh · {imps} far)", self.npcs.len())
        }
    }

    // Assign pooled Hero GPU slots (respecting dynamic FPS hero_budget) and the Rapier Physics Bubble.
    pub fn update_lods(&mut self, player: &mut Scene, st: &Studio, cam_pos: Vec3) {
        if self.npcs.is_empty() {
            return;
        }
        // two players: everybody counts from the nearer one
        let two = self.guest.as_ref().map(|g| (g.eye, g.scene.place));
        for n in &mut self.npcs {
            let second = two.is_some_and(|t| n.scene.place.distance(t.1) < n.scene.place.distance(player.place) * if n.host { 1.1 } else { 0.9 });
            if second != n.host {
                n.scene.stage.clear_body_from_host(host(player, &mut self.guest, n.host));
                (n.host, n.in_phys) = (second, false);
            }
        }
        let p_pos = player.place;
        let near = |n: &Npc| two.filter(|_| n.host).map_or(p_pos, |t| t.1);

        // 1) Rank NPCs for Hero promotion: actively ragdolling NPCs ALWAYS come first, then closest to camera (with 2.5 m hysteresis).
        self.order.clear();
        self.order.extend(self.npcs.iter().enumerate().map(|(i, n)| {
            let busy = n.is_ragdoll_busy();
            let hips = n.scene.world_hips();
            let dist = two.map_or(f32::MAX, |t| t.0.distance(hips)).min(cam_pos.distance(hips));
            let eff_dist = if n.is_hero() { dist - 2.5 } else { dist };
            (i, busy, eff_dist, dist)
        }));
        self.order.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.2.total_cmp(&b.2)));

        let upright_budget = self.hero_budget.min(MAX_HERO_SLOTS);
        self.want.clear();
        self.want.resize(self.npcs.len(), false);
        let mut hero_chosen = 0usize;
        let mut upright_chosen = 0usize;
        for &(i, busy, _, dist) in &self.order {
            if hero_chosen >= MAX_HERO_SLOTS {
                break;
            }
            if busy {
                // Actively stumbling/falling/down/rising NPCs ALWAYS keep a Hero slot so GTA Euphoria stays 100% intact!
                self.want[i] = true;
                hero_chosen += 1;
                continue;
            }
            if upright_chosen >= upright_budget || self.npcs[i].hidden {
                continue;
            }
            let max_d = if self.npcs[i].is_hero() { HERO_EXIT_DIST } else { HERO_ENTER_DIST };
            if dist <= max_d {
                self.want[i] = true;
                hero_chosen += 1;
                upright_chosen += 1;
            }
        }

        // First demote Heroes that lost their slot (furthest first when FPS dips!). One who is looked at hands over to the mesh first and
        // keeps the slot that long; then slot & GPU Hairs are freed.
        for (i, npc) in self.npcs.iter_mut().enumerate() {
            if self.want[i] {
                npc.leaving = false;
            } else if npc.hero_slot.is_some() {
                if npc.hidden || !npc.shown || npc.full <= 0.0 {
                    demote(npc, &mut self.slot_owner);
                } else {
                    npc.leaving = true;
                }
            }
        }

        // Now promote newly selected Heroes into free slots (lazily allocating CharGpu up to MAX_HERO_SLOTS).
        while let Some((id, g)) = self.grower.as_ref().and_then(|g| g.1.try_recv().ok()) {
            if let Some(n) = self.npcs.iter_mut().find(|n| n.id == id) {
                (n.scene.grown, n.growing) = (Some(g), false);
            }
        }
        let mut done = false;
        for &(i, busy, _, _) in &self.order {
            if !self.want[i] || self.npcs[i].hero_slot.is_some() {
                continue;
            }
            // one at a time, and with hair that has been grown elsewhere: this may take a moment, and they are a mesh as long
            if !busy && !self.at_once {
                let n = &mut self.npcs[i];
                if n.scene.grown.is_none() {
                    if !std::mem::replace(&mut n.growing, true) {
                        let _ = self.grower.get_or_insert_with(Grower::new).0.send((n.id, Box::new(n.scene.growth())));
                    }
                    continue;
                }
                if std::mem::replace(&mut done, true) {
                    continue;
                }
            }
            let slot = match self.slot_owner.iter().position(|o| o.is_none()) {
                Some(s) => s,
                None if self.hero_pool.len() < MAX_HERO_SLOTS => {
                    let s = self.hero_pool.len();
                    self.hero_pool.push(st.make_char_gpu(&player.d));
                    self.slot_owner.push(None);
                    s
                }
                // whoever falls does not wait for somebody else to finish handing over
                None => match self.npcs.iter_mut().find(|n| busy && n.leaving) {
                    Some(n) => {
                        let s = n.hero_slot.unwrap_or_default();
                        demote(n, &mut self.slot_owner);
                        s
                    }
                    None => continue,
                },
            };
            self.slot_owner[slot] = Some(self.npcs[i].id);
            self.npcs[i].hero_slot = Some(slot);
            let of = &*host(player, &mut self.guest, self.npcs[i].host);
            self.npcs[i].scene.stage.trunks = of.trunks.clone();
            self.npcs[i].scene.stage.debris = of.debris.clone();
            self.npcs[i].scene.promote_hero(st, &self.hero_pool[slot]);
            let n = &mut self.npcs[i];
            n.full = if busy || !n.shown { 1.0 } else { 0.0 };
            n.scene.handed = 1.0 - n.full;
        }

        // 2) Assign Rapier Physics Bubble: NPCs near the player or actively ragdolling (max MAX_PHYS_NPCS).
        self.order.clear();
        self.order.extend(self.npcs.iter().enumerate().map(|(i, n)| {
            let busy = n.is_ragdoll_busy();
            let d2 = n.scene.place.distance_squared(near(n));
            (i, busy, d2, 0.0)
        }));
        self.order.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.2.total_cmp(&b.2)));

        self.want.fill(false);
        let mut chosen = [0usize; 2]; // of each player
        for &(i, busy, d2, _) in &self.order {
            let phys_chosen = &mut chosen[self.npcs[i].host as usize];
            if *phys_chosen >= MAX_PHYS_NPCS {
                continue;
            }
            if self.npcs[i].scene.settle.is_some() {
                continue; // whoever sits or lies is held by the chair
            }
            // (people of the town who mind their own business need a body only where the player could run into them)
            let own = self.npcs[i].folk.is_some();
            if own && !busy && *phys_chosen >= MOST_FOLK {
                continue;
            }
            let max_d = match (self.npcs[i].in_phys, own) { (true, false) => PHYS_EXIT_DIST, (false, false) => PHYS_ENTER_DIST, (true, true) => 5.5, (false, true) => 4.0 };
            if busy || d2 <= max_d * max_d {
                self.want[i] = true;
                *phys_chosen += 1;
            }
        }
        for (i, npc) in self.npcs.iter_mut().enumerate() {
            if self.want[i] && !npc.in_phys {
                npc.in_phys = true;
                let of = &*host(player, &mut self.guest, npc.host);
                npc.scene.stage.trunks = of.trunks.clone();
                npc.scene.stage.debris = of.debris.clone();
                npc.scene.stage.trunks_dirty = true;
                npc.scene.stage.debris_dirty = true;
            } else if !self.want[i] && npc.in_phys {
                npc.in_phys = false;
                npc.scene.stage.clear_body_from_host(host(player, &mut self.guest, npc.host));
            }
        }
    }

    // Step Player + 100-NPC crowd with LOD-aware CPU/Physics work:
    // - Hero / Physics-Bubble NPCs run full IK + shared 60 Hz Rapier active ragdolls + GTA Euphoria collisions.
    // - Impostor crowd NPCs run ultra-lightweight Mobility Pro locomotion (~0.005 ms each) every frame!
    pub fn step_all(&mut self, player: &mut Scene, st: &Studio, cam_pos: Vec3, dt: f32) -> f32 {
        player.stage.others.clear();
        let feet = |s: &Scene| Vec3::new(s.place.x, s.act.ground(), s.place.y);
        player.stage.others.extend(self.guest.iter().map(|g| feet(&g.scene)));
        if self.npcs.is_empty() {
            let hit = self.meet(player, dt);
            alone(player, dt);
            if self.guest.is_some() {
                self.guest.iter_mut().for_each(|g| g.hit = hit);
                self.turn(player);
                alone(player, dt);
                self.turn(player);
            }
            return hit;
        }

        let mut t0 = std::time::Instant::now();
        let mut lap = || std::mem::replace(&mut t0, std::time::Instant::now()).elapsed().as_secs_f32() * 1000.0;
        // Update dynamic Hero Pool & Rapier Physics Bubble
        self.update_lods(player, st, cam_pos);
        for n in &mut self.npcs {
            if n.hero_slot.is_some() {
                // out of sight or falling: there is nothing to soften
                let at_once = n.hidden || n.is_ragdoll_busy();
                n.full = hand_over(n.full, n.leaving, if at_once { HAND_OVER } else { dt });
                n.scene.handed = 1.0 - n.full;
            }
        }
        self.took[0] = lap();

        // 1. Autonomous AI steering for all NPCs
        let whom = [Some(&*player), self.guest.as_ref().map(|g| &g.scene)].map(|s| s.map(|s| (s.place, s.world_head())));
        self.all_pos.clear();
        self.all_pos.extend(self.npcs.iter().map(|n| n.scene.place));
        for (i, npc) in self.npcs.iter_mut().enumerate() {
            let (p_pos, p_head) = whom[npc.host as usize].or(whom[0]).unwrap();
            npc.think(dt, p_pos, p_head, &self.all_pos, i, self.wander);
        }

        // 2. Animation pre-pass: full Rig/IK for Hero/Phys NPCs, ultra-fast Mover step for Impostors
        before(player, dt);
        if self.guest.is_some() {
            self.turn(player);
            before(player, dt);
            self.turn(player);
        }
        self.took[1] = lap();
        // (whoever is worked out bone by bone takes a millisecond or two: they share the processor)
        worldsim::each(&mut self.npcs, |npc| {
            let sits = npc.scene.settle.is_some();
            if (npc.hero_slot.is_some() || npc.in_phys) && !sits {
                // a hand on the handle, for whoever is near enough to be seen doing it
                let door = npc.folk.is_some();
                if door {
                    let at = Vec3::new(npc.scene.place.x, npc.scene.act_ground(), npc.scene.place.y);
                    npc.scene.stage.door_there(at);
                }
                npc.scene.step_pre_phys(dt);
                if door {
                    npc.scene.stage.door_told();
                }
                npc.scene.floor = npc.scene.act_ground(); // (they may be let go in the next moment, and stand on it then)
            } else {
                npc.scene.step_crowd_light(dt);
                if sits && npc.hero_slot.is_some() {
                    npc.scene.pose_for_impostor();
                }
            }
            // out of the walls
            let light = !(npc.hero_slot.is_some() || npc.in_phys) && !sits;
            if light && npc.folk.as_ref().is_some_and(|f| !f.push) {
                let o = crate::towns::out(npc.scene.place, npc.scene.floor, 0.19, 1.6, 0.35);
                if o != Vec2::ZERO {
                    npc.scene.world_shove_mover(o);
                }
            }
        });
        self.took[2] = lap();
        // through the doors
        player.stage.others.extend(self.npcs.iter().filter(|n| n.folk.is_some() && !n.in_phys && n.scene.settle.is_none()).map(|n| Vec3::new(n.scene.place.x, n.scene.floor, n.scene.place.y)));

        // 3. Solid separation + 4-tier GTA Euphoria stumble/fall collisions
        let mut player_impact = self.resolve_person_collisions(player, dt);
        if self.guest.is_some() {
            self.turn(player);
            let hit = self.bump_into(player, dt);
            self.turn(player);
            let both = self.meet(player, dt);
            player_impact = player_impact.max(both);
            self.guest.iter_mut().for_each(|g| g.hit = hit.max(both));
        }
        self.took[3] = lap();

        // 4. Shared 60 Hz Rapier phys::World tick (Player + ONLY Physics-Bubble NPCs <= 6!)
        self.live(player, false, dt);
        if self.guest.is_some() {
            self.turn(player);
            self.live(player, true, dt);
            after(player, dt);
            self.turn(player);
        }

        // 5. Skinning ONLY for Player + Hero NPCs (without soft tissue in large crowds > 8)
        self.took[4] = lap();
        let large_crowd = self.npcs.len() > 8;
        let npcs = &mut self.npcs;
        worldsim::both(|| after(player, dt), || worldsim::each(npcs, |npc| {
            if npc.hero_slot.is_some() && npc.scene.settle.is_none() {
                if large_crowd {
                    npc.scene.step_post_phys_crowd();
                } else {
                    npc.scene.step_post_phys(dt);
                }
            }
        }));
        self.took[5] = lap();

        player_impact
    }

    // Time-sliced double-buffered impostor baking + instance buffer upload (called once per rendered frame).
    // Bakes only `bake_budget` tiles/frame (burst up to 20 for freshly spawned unbaked NPCs) and uploads
    // ALL visible Impostor NPCs into ONE instanced buffer with smooth cubic temporal cross-fading.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_impostor_frame(
        &mut self,
        st: &Studio,
        e: &mut wgpu::CommandEncoder,
        vp: Mat4,
        cam_pos: Vec3,
        cam_right: Vec3,
        cam_up: Vec3,
        sun_dir: Vec3,
        sun_rad: [f32; 3],
        amb_sky: [f32; 3],
        amb_gnd: [f32; 3],
        bounce: f32,
        rt_on: bool,
        rt_gi: f32,
        floor_ref: f32,
        time: f32,
        dt: f32,
        world_views: Option<&daylight::Views<'_>>,
    ) {
        let mut imp_guard = st.impostors.borrow_mut();
        let Some(imp) = imp_guard.as_mut() else { return };

        if self.npcs.is_empty() {
            imp.clear_active();
            self.last_bakes = 0;
            return;
        }

        let me = crate::view::place();
        let eyes: Vec<Vec2> = { let o = crate::world::org(); crate::view::eyes(crate::world::to_abs2(Vec2::new(cam_pos.x, cam_pos.z))).map(|a| crate::towns::off(o, a)).collect() };
        if me == 0 {
            self.frame = self.frame.wrapping_add(1);
        }
        imp.lod.start();
        // how much larger than through a lens of 60 degrees things appear
        let m = vp.to_cols_array_2d();
        let wide = Vec3::new(m[0][0], m[1][0], m[2][0]).length();
        let zoom_raw = Vec3::new(m[0][1], m[1][1], m[2][1]).length();
        let zoom = (zoom_raw * (1.0 / 1.732)).max(0.2);
        let zoom_y = zoom * 1.732;
        let inv_zoom = 1.0 / zoom;
        let far = (MESH_TO[LEVELS - 1] * self.reach).max(NEAREST_PICTURE);
        let inv_change = 1.0 / CHANGE;

        // 1. Who is seen, how large, and whose picture is due
        self.crowd.clear();
        self.candidates.clear();
        let mut any_unbaked = false;
        let as_if = self.as_if;
        let reach = self.reach;
        for (i, npc) in self.npcs.iter_mut().enumerate() {
            npc.shown = !npc.hidden;
            // (while somebody hands over between full detail and mesh, both are drawn)
            let hero = npc.hero_slot.is_some();
            if (hero && npc.full >= 1.0) || npc.hidden {
                npc.mix = 0.0;
                npc.level = 0;
                continue;
            }
            let (center, radius) = npc.scene.impostor_bounds();
            let to_cam = cam_pos - center;
            let dist = to_cam.length().max(0.5);
            // two eyes: the nearer one has the pictures of them, for the other they stay a mesh
            let gap = |k: usize| eyes.get(k).map_or(f32::MAX, |e| e.distance(Vec2::new(center.x, center.z)));
            if gap(1 - npc.eye) < gap(npc.eye) * 0.9 {
                npc.eye = 1 - npc.eye;
                npc.snap = Default::default();
            }
            let mine = npc.eye == me;
            npc.age_since_bake += dt;
            if npc.blend_dur > 1e-4 {
                npc.blend_t = (npc.blend_t + dt / npc.blend_dur).min(1.0);
            } else {
                npc.blend_t = 1.0;
            }
            // (a little late both ways, so that nobody flickers between two sizes)
            let size = as_if.unwrap_or(dist * inv_zoom);
            let to = |k: usize| if k + 1 == LEVELS { far + CHANGE } else { MESH_TO[k] * reach };
            let mut level = npc.levels[me];
            while level < LEVELS && size > to(level) * 1.06 {
                level += 1;
            }
            while level > 0 && size < to(level - 1) * 0.94 {
                level -= 1;
            }
            npc.levels[me] = level;
            npc.level = level;
            let cur = npc.snap[npc.curr_snap];
            npc.mix = if cur.valid && !hero && mine { let x = ((size - far) * inv_change).clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) } else { 0.0 };
            if dist > FARTHEST {
                npc.mix = 1.0;
                continue;
            }
            let c = vp * center.extend(1.0);
            let w = (c.w + radius).max(0.0);
            let seen = c.w > -radius && c.x.abs() < w + radius * wide && c.y.abs() < w + radius * zoom_y;
            self.crowd.push((i, dist, seen, center, radius));
            if !mine || size < far * 0.90 || (!seen && cur.valid) {
                continue; // no picture of them will be looked at soon
            }

            if !cur.valid {
                any_unbaked = true;
                self.candidates.push((i, 1000.0 - dist * 0.1, 0.14, true));
                continue;
            }
            let moving = npc.scene.going.length_squared() > 0.0625;
            let target_interval = if moving { if size < 60.0 { 0.16 } else { 0.30 } } else { 0.70 };
            let cam_dir = to_cam * (1.0 / dist);
            let angle_stale = cam_dir.dot(cur.dir) < 0.9945; // seen from 6 degrees further round
            let ratio = npc.age_since_bake / target_interval;
            if ratio >= 1.0 || angle_stale {
                let mut prio = ratio + if angle_stale { 1.5 } else { 0.0 };
                prio *= 1.0 + 18.0 / (dist + 6.0);
                let dur = (target_interval * 0.92).clamp(0.10, 0.30);
                self.candidates.push((i, prio, dur, false));
            }
        }
        self.candidates.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
        let limit = if any_unbaked { 16usize.min(MAX_BAKES) } else { self.bake_budget.clamp(2, MAX_BAKES) };
        self.candidates.truncate(limit);
        self.last_bakes = self.candidates.len();
        self.cand_dur.clear();
        self.cand_dur.resize(self.npcs.len(), 0.0);
        for &(i, _, dur, _) in &self.candidates {
            self.cand_dur[i] = dur;
        }

        // 2. The bones of everybody who is a mesh, or whose picture is taken now
        let wk = [
            crate::world::WORLD[0].load(std::sync::atomic::Ordering::Relaxed),
            crate::world::WORLD[1].load(std::sync::atomic::Ordering::Relaxed),
            crate::world::WORLD[2].load(std::sync::atomic::Ordering::Relaxed),
            crate::world::WORLD[3].load(std::sync::atomic::Ordering::Relaxed),
            crate::world::WORLD[4].load(std::sync::atomic::Ordering::Relaxed),
            crate::world::WORLD[5].load(std::sync::atomic::Ordering::Relaxed),
            crate::world::WORLD[6].load(std::sync::atomic::Ordering::Relaxed),
        ];
        let frame = self.frame;
        self.jobs.clear();
        for &(qi, qdist, qseen, qcenter, qradius) in &self.crowd {
            let npc = &mut self.npcs[qi];
            let dur = self.cand_dur[qi];
            let has_pic = dur > 0.0;
            let mesh = npc.mix < 1.0 && (qseen || qdist < 40.0);
            if !mesh && !has_pic {
                continue;
            }
            // (the smallest ones, and those behind the camera, move their limbs every other frame; they glide on all the same)
            let due = has_pic || npc.bones.is_empty() || (npc.level < LEVELS - 1 && qseen) || (frame.wrapping_add(npc.id) & 1) == 0;
            if due && !(me == 1 && npc.bent == crate::view::moment()) {
                npc.bent = crate::view::moment();
                let mut b = std::mem::take(&mut npc.bones);
                // (one who is also drawn in full stands exactly as that one does)
                npc.scene.bend_bones(npc.in_phys || npc.hero_slot.is_some(), &mut b);
                npc.bones = b;
            }
            let sc = &mut npc.scene;
            // (who is held by physics has his feet where they belong already)
            let full = if npc.hero_slot.is_some() { npc.full } else { 0.0 };
            let slope = if npc.in_phys || npc.hero_slot.is_some() || npc.folk.as_ref().is_some_and(|f| f.house.is_some()) {
                Vec2::ZERO
            } else if sc.place.distance_squared(npc.last_slope.0) <= 0.0016 && npc.last_slope.1 == wk {
                npc.last_slope.2
            } else {
                let h = |x: f32, z: f32| crate::world::terrain_h(sc.place.x + x, sc.place.y + z);
                let s = (Vec2::new(h(0.25, 0.0) - h(-0.25, 0.0), h(0.0, 0.25) - h(0.0, -0.25)) * 2.0).clamp_length_max(0.8);
                npc.last_slope = (sc.place, wk, s);
                s
            };
            let rgb = sc.hair_rgb().map(|c| c * 0.45);
            let who = Who { at: [sc.place.x, sc.floor, sc.place.y, 0.0], slope: [slope.x, slope.y, npc.mix, sc.c.tone], hair: [rgb[0], rgb[1], rgb[2], full] };
            let Some(k) = imp.lod.person(&st.gpu, npc.id, sc, who, &npc.bones) else { break };
            if mesh {
                imp.lod.mesh(npc.id, k, npc.level, qseen, npc.mix < 0.5);
            }
            if has_pic {
                self.jobs.push((qi, dur, k, qcenter, qradius));
            }
        }
        imp.lod.send(&st.gpu);

        if !self.jobs.is_empty() {
            self.bake_list.clear();
            for &(i, dur, who, center, radius) in &self.jobs {
                let npc = &mut self.npcs[i];
                let dir = (cam_pos - center).normalize_or(Vec3::Z);
                let right = Vec3::Y.cross(dir).normalize_or(Vec3::X);
                let up = dir.cross(right).normalize_or(Vec3::Y);
                let next = 1 - npc.curr_snap;
                let hair = npc.scene.hair_rgb();
                self.bake_list.push(BakeJob {
                    tile: (npc.imp_slot * 2 + next) as u32,
                    u: BakeU {
                        center_r: [center.x, center.y, center.z, radius],
                        right_tone: [right.x, right.y, right.z, npc.scene.c.tone],
                        up_pad: [up.x, up.y, up.z, 0.0],
                        dir_pad: [dir.x, dir.y, dir.z, 0.0],
                        hair_tint: [hair[0] * 0.45, hair[1] * 0.45, hair[2] * 0.45, 0.0],
                    },
                    id: npc.id,
                    who,
                });
                let had_prev = npc.snap[npc.curr_snap].valid;
                npc.snap[next] = ImpSnap { valid: true, dir, right, up };
                npc.curr_snap = next;
                npc.blend_dur = dur;
                npc.blend_t = if had_prev { 0.0 } else { 1.0 };
                npc.age_since_bake = 0.0;
            }
            imp.bake_batch(&st.gpu, e, &self.bake_list);
        }

        // 3. Build runtime instance buffer for ALL visible Impostor NPCs (drawn in 1 GPU call!)
        self.insts.clear();
        for &(qi, _, qseen, center, radius) in &self.crowd {
            if !qseen {
                continue;
            }
            let npc = &self.npcs[qi];
            if npc.hero_slot.is_some() || npc.mix <= 0.0 {
                continue;
            }
            let s1 = npc.snap[npc.curr_snap];
            if !s1.valid {
                continue;
            }
            let prev_idx = 1 - npc.curr_snap;
            let s0 = npc.snap[prev_idx];
            let tile0 = (npc.imp_slot * 2 + prev_idx) as f32;
            let tile1 = (npc.imp_slot * 2 + npc.curr_snap) as f32;
            let t = npc.blend_t.clamp(0.0, 1.0);
            let smooth_w1 = t * t * (3.0 - 2.0 * t);

            self.insts.push(ImpInst {
                center_r: [center.x, center.y, center.z, radius],
                dir0_tile: [s0.dir.x, s0.dir.y, s0.dir.z, tile0],
                right0_w1: [s0.right.x, s0.right.y, s0.right.z, smooth_w1],
                up0_v0: [s0.up.x, s0.up.y, s0.up.z, if s0.valid { 1.0 } else { 0.0 }],
                dir1_tile: [s1.dir.x, s1.dir.y, s1.dir.z, tile1],
                right1_fade: [s1.right.x, s1.right.y, s1.right.z, npc.mix],
                up1_gy: [s1.up.x, s1.up.y, s1.up.z, npc.scene.floor],
            });
        }

        let g = ImpG {
            vp: vp.to_cols_array_2d(),
            sun_vp: Mat4::IDENTITY.to_cols_array_2d(),
            eye: [cam_pos.x, cam_pos.y, cam_pos.z, bounce],
            cam_right: [cam_right.x, cam_right.y, cam_right.z, rt_gi],
            cam_up: [cam_up.x, cam_up.y, cam_up.z, 0.0],
            sun_dir: [sun_dir.x, sun_dir.y, sun_dir.z, time],
            sun_rad: [sun_rad[0], sun_rad[1], sun_rad[2], if world_views.is_some() { 1.0 } else { 0.0 }],
            amb_sky: [amb_sky[0], amb_sky[1], amb_sky[2], floor_ref],
            amb_gnd: [amb_gnd[0], amb_gnd[1], amb_gnd[2], if rt_on { 1.0 } else { 0.0 }],
            org: { let o = crate::world::org(); [o.x as f32, o.y as f32, 0.0, 0.0] },
        };
        imp.update_frame(&st.gpu, g, &self.insts, world_views, st.blank_day());
    }

    // the physics of one player and of those who are near that one
    fn live(&mut self, player: &mut Scene, second: bool, dt: f32) {
        let mut group: Vec<(u32, &mut Scene)> = self.npcs.iter_mut().filter(|n| n.in_phys && n.host == second).map(|n| (n.id, &mut n.scene)).collect();
        // (whoever sits has no body that could be pushed about)
        let bodies = player.stage.bodies;
        player.stage.bodies &= player.settle.is_none();
        if group.is_empty() {
            stage::live(player, dt);
        } else {
            stage::live_world_group(player, &mut group, dt);
        }
        player.stage.bodies = bodies;
    }
    // how hard the player ran into somebody
    fn bump_into(&mut self, player: &mut Scene, dt: f32) -> f32 {
        let mut peak = 0.0f32;
        if player.on_their_feet() && player.settle.is_none() {
            for npc in &mut self.npcs {
                let (hit, stopped) = bump(player, &mut npc.scene, &mut npc.hit_cd, dt);
                peak = peak.max(hit);
                npc.goal = npc.goal.filter(|_| !stopped);
            }
        }
        peak
    }
    // the two players run into each other
    fn meet(&mut self, player: &mut Scene, dt: f32) -> f32 {
        let Some(g) = &mut self.guest else { return 0.0 };
        let mut wait = 1.0; // (nobody is thrown by it: both hold on to their feet)
        if player.on_their_feet() && player.settle.is_none() { bump(player, &mut g.scene, &mut wait, dt).0 } else { 0.0 }
    }
    fn resolve_person_collisions(&mut self, player: &mut Scene, dt: f32) -> f32 {

        // ---- Player <-> each nearby NPC
        let peak_player_hit = self.bump_into(player, dt);

        // ---- NPC <-> NPC fast crowd separation & domino collisions (sweep-and-prune on x)
        thread_local! {
            static SAP: std::cell::RefCell<Vec<(usize, Vec2, f32)>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        SAP.with(|cell| {
            let mut list = cell.borrow_mut();
            list.clear();
            for (i, npc) in self.npcs.iter().enumerate() {
                if npc.scene.on_their_feet() {
                    list.push((i, npc.scene.place, npc.scene.floor));
                }
            }
            list.sort_unstable_by(|a, b| a.1.x.total_cmp(&b.1.x));
            let len = list.len();
            for si in 0..len {
                let (idx_a, pa, fa) = list[si];
                for sj in (si + 1)..len {
                    let (idx_b, pb, fb) = list[sj];
                    if pb.x - pa.x >= R_SUM {
                        break;
                    }
                    if (pb.y - pa.y).abs() >= R_SUM || (fa - fb).abs() > 1.15 {
                        continue;
                    }
                    let (ia, ib) = if idx_a < idx_b { (idx_a, idx_b) } else { (idx_b, idx_a) };
                    let (left, right) = self.npcs.split_at_mut(ib);
                    let a = &mut left[ia];
                    let b = &mut right[0];
                    let d = b.scene.place - a.scene.place;
                    let dist_sq = d.length_squared();
                    if dist_sq >= R_SUM_SQ {
                        continue;
                    }
                    let dist = dist_sq.sqrt();
                    let n = if dist > 1e-4 { d * (1.0 / dist) } else { Vec2::X };
                    let pen = R_SUM - dist;
                    let a_pup = a.scene.world_is_puppet();
                    let b_pup = b.scene.world_is_puppet();
                    if a_pup && b_pup {
                        let corr = pen * 0.45;
                        a.scene.world_shove_mover(-n * corr);
                        b.scene.world_shove_mover(n * corr);
                    }
                    if a.in_phys && b.in_phys {
                        let va = Vec2::new(a.scene.going.x, a.scene.going.z);
                        let vb = Vec2::new(b.scene.going.x, b.scene.going.z);
                        let closing = (va - vb).dot(n);
                        if closing > 1.4 {
                            let dir3 = Vec3::new(n.x, 0.0, n.y);
                            let f = (420.0 + (closing - 1.4) * 260.0).min(1100.0).min(a.scene.world_mass() * 0.65 * closing / 0.22);
                            if b.hit_cd <= 0.0 {
                                b.scene.world_shove(PART_CHEST, dir3 * f, 0.22);
                                b.hit_cd = 0.35;
                            }
                            if a.hit_cd <= 0.0 && a_pup {
                                a.scene.world_flinch(-dir3);
                                a.hit_cd = 0.35;
                            }
                        }
                    }
                }
            }
        });

        peak_player_hit
    }
}

#[cfg(test)]
mod governor_tests {
    // Somebody handing over between full detail and mesh gets there in the set time, and the two shaders part the pixels between them
    #[test]
    fn hand_over_takes_its_time_and_shares_the_pixels() {
        let (mut full, mut frames) = (0.0f32, 0);
        while full < 1.0 {
            full = super::hand_over(full, false, 1.0 / 60.0);
            frames += 1;
            assert!(frames < 100);
        }
        assert_eq!(frames, (super::HAND_OVER * 60.0).round() as i32);
        assert_eq!(super::hand_over(1.0, true, 1.0), 0.0);
        let (human, far, day) = (include_str!("human.wgsl"), include_str!("npc_imp.wgsl"), include_str!("daylight.wgsl"));
        // the same pattern, one side each
        let pattern = "52.9829189 * fract(dot(";
        assert!(human.contains(pattern) && far.contains(pattern));
        assert!(human.contains("return ign(floor(c)) < u.eye.w;") && far.contains("g >= 1.0 - w.hair.w"));
        // and the ground darkens people by the same amount whichever way they are drawn
        let feet = "1.0 - (0.55 * (0.5 - 0.5 * n.y) + 0.18) * exp2(";
        assert!(day.contains(feet) && far.contains(feet));
    }

    use super::*;

    #[test]
    fn what_a_hitch_took_comes_back_at_a_held_60() {
        let mut m = NpcManager::default();
        for _ in 0..40 {
            m.feed_frame_dt(0.12);
        }
        assert!(m.hero_budget == LEAST_HEROES && m.reach < 1.0);
        for _ in 0..60 * 300 {
            m.feed_frame_dt(1.0 / 60.0);
        }
        assert_eq!((m.hero_budget, m.bake_budget), (START_HEROES, START_BAKES));
        assert!((m.reach - 1.0).abs() < 1e-3, "{}", m.reach);
    }
}
