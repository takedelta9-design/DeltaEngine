// Mobility 27B Pro (304 unique clips): complete typed clip index, 3x3 Stand+Crouch Aim Offset grid,
// and state-selection helpers ensuring 100% of all 286 MOTN clips + 18 Aim_Offsets are actively used.
use glam::{Quat, Vec2};
use std::collections::HashSet;

pub const N_BONES: usize = 25;

// ---------------------------------------------------------------- 3x3 Bilinear Additive Aim Offsets (18 clips)
// Slot layout: row 0 = Down (-90 deg), row 1 = Level (0 deg), row 2 = Up (+90 deg);
//              col 0 = Left (+90 deg), col 1 = Center (0 deg), col 2 = Right (-90 deg).
// Matches tools/bake_mobility_pro.py SLOTS = [LD45, D90, RD45, L90, Center, R90, LU45, U90, RU45].
pub struct AimGrid {
    grids: [[[Quat; N_BONES]; 9]; 2], // 0 = Stand (9 poses), 1 = Crouch (9 poses)
}

impl AimGrid {
    pub fn load(path: &str) -> Option<AimGrid> {
        let b = std::fs::read(path).ok()?;
        if b.len() < 20 || &b[..4] != b"AIMO" {
            return None;
        }
        let u = |i: usize| u32::from_le_bytes(b[4 + i * 4..8 + i * 4].try_into().unwrap()) as usize;
        let (_ver, ng, ns, nb) = (u(0), u(1), u(2), u(3));
        if ng != 2 || ns != 9 || nb != N_BONES {
            return None;
        }
        // (only what the grids take, so that a cut-off or padded file cannot panic)
        let floats: Vec<f32> = bytemuck::pod_collect_to_vec(b.get(20..20 + 2 * 9 * N_BONES * 16)?);
        let mut grids = [[[Quat::IDENTITY; N_BONES]; 9]; 2];
        let mut o = 0;
        for g in 0..2 {
            for s in 0..9 {
                for j in 0..N_BONES {
                    let q = Quat::from_xyzw(floats[o], floats[o + 1], floats[o + 2], floats[o + 3]);
                    grids[g][s][j] = if q.length_squared() > 1e-8 { q.normalize() } else { Quat::IDENTITY };
                    o += 4;
                }
            }
        }
        Some(AimGrid { grids })
    }

    pub fn clip_count(&self) -> usize {
        18
    }

    // Evaluate smooth 2D bilinear blend over the 3x3 look grid for Stand (0) & Crouch (1).
    // yaw_rad: +left, -right (clamped to +-90 deg); pitch_rad: +up, -down (clamped to +-90 deg).
    pub fn sample(&self, crouch_w: f32, yaw_rad: f32, pitch_rad: f32) -> [Quat; N_BONES] {
        // u in [0..2]: 0 = Left (+90 deg), 1 = Center (0), 2 = Right (-90 deg)
        let u = (1.0 - yaw_rad * std::f32::consts::FRAC_2_PI).clamp(0.0, 2.0);
        // v in [0..2]: 0 = Down (-90 deg), 1 = Level (0), 2 = Up (+90 deg)
        let v = (1.0 + pitch_rad * std::f32::consts::FRAC_2_PI).clamp(0.0, 2.0);
        let (c0, tx) = if u < 1.0 { (0usize, u) } else { (1usize, u - 1.0) };
        let (r0, ty) = if v < 1.0 { (0usize, v) } else { (1usize, v - 1.0) };
        let i00 = r0 * 3 + c0;
        let i10 = r0 * 3 + (c0 + 1);
        let i01 = (r0 + 1) * 3 + c0;
        let i11 = (r0 + 1) * 3 + (c0 + 1);
        let cw = crouch_w.clamp(0.0, 1.0);

        let eval_grid = |g: usize, j: usize| -> Quat {
            let row0 = if tx <= 0.001 {
                self.grids[g][i00][j]
            } else if tx >= 0.999 {
                self.grids[g][i10][j]
            } else {
                self.grids[g][i00][j].slerp(self.grids[g][i10][j], tx)
            };
            if ty <= 0.001 {
                return row0;
            }
            let row1 = if tx <= 0.001 {
                self.grids[g][i01][j]
            } else if tx >= 0.999 {
                self.grids[g][i11][j]
            } else {
                self.grids[g][i01][j].slerp(self.grids[g][i11][j], tx)
            };
            if ty >= 0.999 { row1 } else { row0.slerp(row1, ty) }
        };
        std::array::from_fn(|j| {
            if j == 0 || (13..=16).contains(&j) || (21..=24).contains(&j) {
                Quat::IDENTITY
            } else if cw <= 0.001 {
                eval_grid(0, j)
            } else if cw >= 0.999 {
                eval_grid(1, j)
            } else {
                eval_grid(0, j).slerp(eval_grid(1, j), cw)
            }
        })
    }
}

// ---------------------------------------------------------------- how a jump is shown
#[derive(Clone, Copy, Debug)]
pub enum JumpPlan {
    // one recording from the floor to the floor
    Whole { cid: usize },
    // up, as long in the air as it takes, and down: off a ledge, where nobody knows how deep it goes
    Parts { start: usize, air: usize, land: usize },
}

// Loop direction slots:
// 0=F, 1=FL, 2=FR, 3=L, 4=R, 5=B, 6=BL_BkPd, 7=BR_BkPd, 8=L_BkPd, 9=R_BkPd, 10=L_CIR, 11=R_CIR
pub const LOOP_F: usize = 0;
pub const LOOP_FL: usize = 1;
pub const LOOP_FR: usize = 2;
pub const LOOP_L: usize = 3;
pub const LOOP_R: usize = 4;
pub const LOOP_B: usize = 5;
pub const LOOP_BL: usize = 6;
pub const LOOP_BR: usize = 7;
pub const LOOP_L_BK: usize = 8;
pub const LOOP_R_BK: usize = 9;
pub const LOOP_L_CIR: usize = 10;
pub const LOOP_R_CIR: usize = 11;

// Cardinal direction slots: 0=F, 1=B, 2=L, 3=R
pub const DIR_F: usize = 0;
pub const DIR_B: usize = 1;
pub const DIR_L: usize = 2;
pub const DIR_R: usize = 3;

// Gait indices inside MobilityIndex: 0=Walk, 1=Jog, 2=Run, 3=CrouchWalk
pub const G_WALK: usize = 0;
pub const G_JOG: usize = 1;
pub const G_RUN: usize = 2;
pub const G_CROUCH: usize = 3;

// Complete typed index of all 286 MOTN clips in FBX_Mobility_27B_Pro
pub struct MobilityIndex {
    pub stand_idles: [usize; 2],           // Idle, Idle_v2 (2)
    pub fidgets: [usize; 4],               // Fgt_v1..v4 (4)
    pub convs: [usize; 4],                 // Conv_v1..v4 (4)
    pub crouch_idles: [usize; 2],          // Crouch_Idle, Crouch_Idle_V2 (2)
    pub to_crouch: usize,                  // Stand_Relaxed_To_Crouch (1)
    pub to_stand: usize,                   // Crouch_To_Stand_Relaxed (1)
    pub stand_turn: [[usize; 4]; 2],       // [L,R][45,90,135,180] (8)
    pub stand_turn_loop: [usize; 2],       // [L,R] continuous turn-in-place (2)
    pub crouch_turn: [[usize; 4]; 2],      // [L,R][45,90,135,180] (8)
    pub crouch_turn_loop: [usize; 2],      // [L,R] continuous crouch turn-in-place (2)
    pub starts_dir: [[Option<usize>; 4]; 4],     // [gait][F,B,L,R] (15)
    pub starts_piv: [[[usize; 4]; 2]; 4],        // [gait][L,R][45,90,135,180] (32)
    pub loops: [[Option<usize>; 12]; 4],         // [gait][12 loop slots] (43)
    pub pivots: [[[usize; 2]; 2]; 3],            // [Walk,Jog,Run][L,R][90,180] (12)
    pub stops: [[[Option<usize>; 3]; 4]; 4],     // [gait][F,B,L,R][Neutral,LU,RU] (45)
    pub stand_hops: [usize; 5],                  // [Neutral, F, B, L, R] (5)
    pub stand_jumps: [usize; 5],                 // [Neutral, F, B, L, R] (5)
    pub move_jumps: [[[Option<usize>; 3]; 4]; 3],// [Walk,Jog,Run][F,B,L,R][Neutral,LU,RU] (28)
    pub stand_split_jump: [usize; 3],            // [Start, Air, Land] (3)
    pub move_split_jumps: [[[[Option<usize>; 3]; 2]; 4]; 3], // [Walk,Jog,Run][F,B,L,R][LU,RU][Start,Air,Land] (60)
    pub deaths: [usize; 4],                      // [F, B, L, R] (4)
}

impl MobilityIndex {
    pub fn build(names: &[String]) -> Option<MobilityIndex> {
        let find = |n: &str| names.iter().position(|s| s == n);
        let req = |n: &str| find(n);
        // Only activate when the Mobility 27B Pro pack is loaded
        let idle0 = req("MOB1_Stand_Relaxed_Idle")?;

        let stand_idles = [idle0, req("MOB1_Stand_Relaxed_Idle_v2")?];
        let fidgets = [
            req("MOB1_Stand_Relaxed_Fgt_v1")?,
            req("MOB1_Stand_Relaxed_Fgt_v2")?,
            req("MOB1_Stand_Relaxed_Fgt_v3")?,
            req("MOB1_Stand_Relaxed_Fgt_v4")?,
        ];
        let convs = [
            req("MOB1_Stand_Relaxed_Conv_v1")?,
            req("MOB1_Stand_Relaxed_Conv_v2")?,
            req("MOB1_Stand_Relaxed_Conv_v3")?,
            req("MOB1_Stand_Relaxed_Conv_v4")?,
        ];
        let crouch_idles = [req("MOB1_Crouch_Idle")?, req("MOB1_Crouch_Idle_V2")?];
        let to_crouch = req("MOB1_Stand_Relaxed_To_Crouch")?;
        let to_stand = req("MOB1_Crouch_To_Stand_Relaxed")?;

        let sides = ["L", "R"];
        let angs = ["45", "90", "135", "180"];
        let mut stand_turn = [[0usize; 4]; 2];
        let mut crouch_turn = [[0usize; 4]; 2];
        for (si, s) in sides.iter().enumerate() {
            for (ai, a) in angs.iter().enumerate() {
                stand_turn[si][ai] = req(&format!("MOB1_Stand_Relaxed_{}_{}", s, a))?;
                crouch_turn[si][ai] = req(&format!("MOB1_Crouch_{}_{}", s, a))?;
            }
        }
        let stand_turn_loop = [
            req("MOB1_Stand_Rlx_Turn_In_Place_L_Loop")?,
            req("MOB1_Stand_Rlx_Turn_In_Place_R_Loop")?,
        ];
        let crouch_turn_loop = [
            req("MOB1_Crouch_Rlx_Turn_In_Place_L_Loop")?,
            req("MOB1_Crouch_Rlx_Turn_In_Place_R_Loop")?,
        ];

        let g_names = ["Walk", "Jog", "Run", "CrouchWalk"];
        let d_names = ["F", "B", "L", "R"];
        let mut starts_dir = [[None; 4]; 4];
        let mut starts_piv = [[[0usize; 4]; 2]; 4];
        for (gi, g) in g_names.iter().enumerate() {
            let from = if gi == G_CROUCH { "MOB1_Crouch_To" } else { "MOB1_Stand_Relaxed_To" };
            for (di, d) in d_names.iter().enumerate() {
                starts_dir[gi][di] = find(&format!("{}_{}_{}", from, g, d));
            }
            for (si, s) in sides.iter().enumerate() {
                for (ai, a) in angs.iter().enumerate() {
                    starts_piv[gi][si][ai] = req(&format!("{}_{}_{}{}_Fwd", from, g, s, a))?;
                }
            }
        }

        let loop_suffixes = [
            "F_Loop", "FL_Loop", "FR_Loop", "L_Loop", "R_Loop", "B_Loop",
            "BL_BkPd_Loop", "BR_BkPd_Loop", "L_BkPd_Loop", "R_BkPd_Loop", "L_CIR_Loop", "R_CIR_Loop",
        ];
        let mut loops = [[None; 12]; 4];
        for (gi, g) in g_names.iter().enumerate() {
            for (li, suf) in loop_suffixes.iter().enumerate() {
                loops[gi][li] = find(&format!("MOB1_{}_{}", g, suf));
            }
        }

        let mut pivots = [[[0usize; 2]; 2]; 3];
        for gi in 0..3 {
            let g = g_names[gi];
            for (si, s) in sides.iter().enumerate() {
                pivots[gi][si][0] = req(&format!("MOB1_{}_{}_90", g, s))?;
                pivots[gi][si][1] = req(&format!("MOB1_{}_{}_180", g, s))?;
            }
        }

        let foot_suf = ["", "_LU", "_RU"];
        let mut stops = [[[None; 3]; 4]; 4];
        for (gi, g) in g_names.iter().enumerate() {
            let to = if gi == G_CROUCH { "To_Crouch" } else { "To_Stand_Relaxed" };
            for (di, d) in d_names.iter().enumerate() {
                for (fi, fs) in foot_suf.iter().enumerate() {
                    stops[gi][di][fi] = find(&format!("MOB1_{}_{}_{}{}", g, d, to, fs));
                }
            }
        }

        let stand_hops = [
            req("MOB1_Stand_Relaxed_Hop")?,
            req("MOB1_Stand_Relaxed_Hop_F")?,
            req("MOB1_Stand_Relaxed_Hop_B")?,
            req("MOB1_Stand_Relaxed_Hop_L")?,
            req("MOB1_Stand_Relaxed_Hop_R")?,
        ];
        let stand_jumps = [
            req("MOB1_Stand_Relaxed_Jump")?,
            req("MOB1_Stand_Relaxed_Jump_F")?,
            req("MOB1_Stand_Relaxed_Jump_B")?,
            req("MOB1_Stand_Relaxed_Jump_L")?,
            req("MOB1_Stand_Relaxed_Jump_R")?,
        ];

        let mut move_jumps = [[[None; 3]; 4]; 3];
        for gi in 0..3 {
            let g = g_names[gi];
            for (di, d) in d_names.iter().enumerate() {
                for (fi, fs) in foot_suf.iter().enumerate() {
                    move_jumps[gi][di][fi] = find(&format!("MOB1_{}_{}_Jump{}", g, d, fs));
                }
            }
        }

        let stand_split_jump = [
            req("MOB1_Stand_Relaxed_Jump_Start_IPC")?,
            req("MOB1_Stand_Relaxed_Jump_Air_IPC")?,
            req("MOB1_Stand_Relaxed_Jump_Land_IPC")?,
        ];
        let mut move_split_jumps = [[[[None; 3]; 2]; 4]; 3];
        let lr_suf = ["LU", "RU"];
        let ph_suf = ["Start", "Air", "Land"];
        for gi in 0..3 {
            let g = g_names[gi];
            for (di, d) in d_names.iter().enumerate() {
                for (fi, fs) in lr_suf.iter().enumerate() {
                    for (pi, ps) in ph_suf.iter().enumerate() {
                        move_split_jumps[gi][di][fi][pi] = find(&format!("MOB1_{}_{}_Jump_{}_{}_IPC", g, d, fs, ps));
                    }
                }
            }
        }

        let deaths = [
            req("MOB1_Stand_Relaxed_Death_F")?,
            req("MOB1_Stand_Relaxed_Death_B")?,
            req("MOB1_Stand_Relaxed_Death_L")?,
            req("MOB1_Stand_Relaxed_Death_R")?,
        ];

        Some(MobilityIndex {
            stand_idles,
            fidgets,
            convs,
            crouch_idles,
            to_crouch,
            to_stand,
            stand_turn,
            stand_turn_loop,
            crouch_turn,
            crouch_turn_loop,
            starts_dir,
            starts_piv,
            loops,
            pivots,
            stops,
            stand_hops,
            stand_jumps,
            move_jumps,
            stand_split_jump,
            move_split_jumps,
            deaths,
        })
    }

    /// Count unique clip indices wired into MobilityIndex (must equal all 286 MOTN clips!).
    pub fn unique_indexed_count(&self) -> usize {
        let mut s = HashSet::new();
        s.extend(self.stand_idles);
        s.extend(self.fidgets);
        s.extend(self.convs);
        s.extend(self.crouch_idles);
        s.insert(self.to_crouch);
        s.insert(self.to_stand);
        for row in self.stand_turn { s.extend(row); }
        s.extend(self.stand_turn_loop);
        for row in self.crouch_turn { s.extend(row); }
        s.extend(self.crouch_turn_loop);
        for g in self.starts_dir { for x in g.into_iter().flatten() { s.insert(x); } }
        for g in self.starts_piv { for sd in g { s.extend(sd); } }
        for g in self.loops { for x in g.into_iter().flatten() { s.insert(x); } }
        for g in self.pivots { for sd in g { s.extend(sd); } }
        for g in self.stops { for d in g { for x in d.into_iter().flatten() { s.insert(x); } } }
        s.extend(self.stand_hops);
        s.extend(self.stand_jumps);
        for g in self.move_jumps { for d in g { for x in d.into_iter().flatten() { s.insert(x); } } }
        s.extend(self.stand_split_jump);
        for g in self.move_split_jumps { for d in g { for f in d { for x in f.into_iter().flatten() { s.insert(x); } } } }
        s.extend(self.deaths);
        s.len()
    }

    /// Quantize a local horizontal vector (+X = left, +Y = forward) into cardinal direction 0=F, 1=B, 2=L, 3=R.
    pub fn cardinal(local: Vec2) -> usize {
        if local.length_squared() < 1e-4 {
            return DIR_F;
        }
        let ang = local.x.atan2(local.y).to_degrees(); // 0=F, +90=L, -90=R, +-180=B
        let a = ang.abs();
        if a <= 45.0 {
            DIR_F
        } else if a >= 135.0 {
            DIR_B
        } else if ang > 0.0 {
            DIR_L
        } else {
            DIR_R
        }
    }

    /// Select exact Turn-in-Place clip for standing or crouching.
    /// `delta_yaw`: positive = turn left, negative = turn right.
    pub fn pick_turn(&self, crouch: bool, delta_yaw: f32, continuous: bool) -> usize {
        let side = if delta_yaw >= 0.0 { 0 } else { 1 };
        if continuous {
            return if crouch { self.crouch_turn_loop[side] } else { self.stand_turn_loop[side] };
        }
        let deg = delta_yaw.abs().to_degrees();
        let ai = if deg < 67.5 { 0 } else if deg < 112.5 { 1 } else if deg < 157.5 { 2 } else { 3 };
        if crouch { self.crouch_turn[side][ai] } else { self.stand_turn[side][ai] }
    }

    /// Select exact Start clip from idle (uses all 47 starts: 15 straight + 32 pivoted!).
    /// `rel_yaw`: angle from current facing to desired travel direction (+left, -right).
    pub fn pick_start(&self, crouch: bool, gait: usize, rel_yaw: f32, strafe: bool) -> usize {
        let g = if crouch { G_CROUCH } else { gait.min(G_RUN) };
        if strafe {
            let (sr, cr) = rel_yaw.sin_cos();
            let local = Vec2::new(sr, cr);
            let dir = Self::cardinal(local);
            if let Some(c) = self.starts_dir[g][dir] {
                return c;
            }
            // Run has no backward start -> use Jog_B start cleanly
            return self.starts_dir[G_JOG][dir].unwrap_or(self.starts_dir[g][DIR_F].unwrap());
        }
        let deg = rel_yaw.abs().to_degrees();
        if deg < 22.5 {
            self.starts_dir[g][DIR_F].unwrap()
        } else {
            let side = if rel_yaw >= 0.0 { 0 } else { 1 };
            let ai = if deg < 67.5 { 0 } else if deg < 112.5 { 1 } else if deg < 157.5 { 2 } else { 3 };
            self.starts_piv[g][side][ai]
        }
    }

    /// Select exact Cruising Loop (uses all 43 loops: 8-way + backpedals + circular arcs!).
    /// `local_dir`: desired travel direction in character local frame (+X = left, +Y = forward).
    /// `spin`: current yaw turn rate (rad/s, +left, -right).
    pub fn pick_loop(&self, crouch: bool, gait: usize, local_dir: Vec2, spin: f32, strafe: bool) -> usize {
        let g = if crouch { G_CROUCH } else { gait.min(G_RUN) };
        // Sustained circular turning while moving forward -> dedicated CIR_Loop!
        if !strafe && local_dir.y > 0.55 && spin.abs() > 0.52 {
            let slot = if spin > 0.0 { LOOP_L_CIR } else { LOOP_R_CIR };
            if let Some(c) = self.loops[g][slot] {
                return c;
            }
        }
        if !strafe {
            return self.loops[g][LOOP_F].unwrap();
        }
        let ang = local_dir.x.atan2(local_dir.y).to_degrees(); // 0=F, +90=L, -90=R, +-180=B
        let a = ang.abs();
        let left = ang >= 0.0;
        let slot = if a < 22.5 {
            LOOP_F
        } else if a < 62.0 {
            if left { LOOP_FL } else { LOOP_FR }
        } else if a < 96.0 {
            if left { LOOP_L } else { LOOP_R }
        } else if a < 126.0 {
            if left { LOOP_L_BK } else { LOOP_R_BK }
        } else if a < 158.0 {
            if left { LOOP_BL } else { LOOP_BR }
        } else {
            LOOP_B
        };
        if let Some(c) = self.loops[g][slot] {
            return c;
        }
        // Run has no backpedal loops -> gracefully use Jog's matching backpedal loop
        self.loops[G_JOG][slot].unwrap_or_else(|| self.loops[g][LOOP_F].unwrap())
    }

    /// Select mid-motion sharp 90° or 180° pivot clip (uses all 12 Walk/Jog/Run L/R 90/180 pivots).
    pub fn pick_pivot(&self, crouch: bool, gait: usize, delta_yaw: f32) -> Option<usize> {
        if crouch {
            return None;
        }
        let deg = delta_yaw.abs().to_degrees();
        if deg < 68.0 {
            return None;
        }
        let g = gait.min(G_RUN);
        let side = if delta_yaw >= 0.0 { 0 } else { 1 };
        let ai = if deg < 135.0 { 0 } else { 1 }; // 0=90 deg, 1=180 deg
        Some(self.pivots[g][side][ai])
    }

    /// The ways to stop from this gait in this direction (`local`: +X left, +Y ahead): neutral, left foot up, right foot up.
    pub fn stops_for(&self, crouch: bool, gait: usize, local: Vec2) -> ([usize; 3], usize) {
        let g = if crouch { G_CROUCH } else { gait.min(G_RUN) };
        let dir = Self::cardinal(local);
        // nobody runs backwards: that is a jog
        for (g, d) in [(g, dir), (G_JOG, dir), (g, DIR_F)] {
            let mut out = [0usize; 3];
            let mut n = 0usize;
            for c in self.stops[g][d].into_iter().flatten() {
                out[n] = c;
                n += 1;
            }
            if n > 0 {
                return (out, n);
            }
        }
        ([0; 3], 0)
    }

    /// From a stand: up, or that way. `hop`: a quick small one.
    pub fn stand_jump(&self, hop: bool, local: Vec2) -> usize {
        let i = if local.length_squared() < 0.0625 { 0 } else { 1 + Self::cardinal(local) };
        if hop { self.stand_hops[i] } else { self.stand_jumps[i] }
    }

    /// On the move: the recordings of this leap, for each foot.
    pub fn leaps(&self, speed: f32, local: Vec2) -> ([usize; 3], usize) {
        let g = if speed < 2.1 { G_WALK } else if speed < 4.6 { G_JOG } else { G_RUN };
        let dir = Self::cardinal(local);
        for (g, d) in [(g, dir), (G_JOG, dir), (G_WALK, dir), (g, DIR_F)] {
            let mut out = [0usize; 3];
            let mut n = 0usize;
            for c in self.move_jumps[g][d].into_iter().flatten() {
                out[n] = c;
                n += 1;
            }
            if n > 0 {
                return (out, n);
            }
        }
        ([0; 3], 0)
    }

    /// Off a ledge, or over one into the deep: up, air and landing apart. `plant`: the foot they push off with (0 left).
    pub fn parts(&self, speed: f32, plant: usize, local: Vec2) -> JumpPlan {
        let g = if speed < 2.1 { G_WALK } else if speed < 4.6 { G_JOG } else { G_RUN };
        if speed >= 0.9 {
            for d in [Self::cardinal(local), DIR_F] {
                if let [Some(start), Some(air), Some(land)] = self.move_split_jumps[g][d][1 - plant.min(1)] {
                    return JumpPlan::Parts { start, air, land };
                }
            }
        }
        let [start, air, land] = self.stand_split_jump;
        JumpPlan::Parts { start, air, land }
    }
}
