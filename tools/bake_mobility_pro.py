"""Bake ALL 304 unique clips from FBX_Mobility_27B_Pro (MotusMan_v55) into treeworld's binary formats:
  - assets/humans/motion.bin      (286 clips: 223 Root_Motion + 63 Split_Jumps, 30 fps MOTN format)
  - assets/humans/aim_offsets.bin (18 clips: 9 Stand + 9 Crouch 3x3 additive Look/Aim offsets, AIMO format)

Retargeting is exact world-space bind-delta retargeting from MotusMan_v55.fbx T-pose onto treeworld's
25-bone canonical MOTN skeleton (metres, Y-up, +Z forward, +X left, 30 fps).
Loop clips (*_Loop, *_Idle*) are seamlessly chained across 3 cycles with cumulative root XZ + yaw
so motion-matching lookahead (+10/+20/+30 frames) and circular arcs work without end-of-clip stalls.
"""
import glob, os, shutil, struct, sys, time
from multiprocessing import Pool
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import fbx

PACK_ROOT = r"D:\Dev\Test\animations\FBX_Mobility_27B_Pro"
BIND_FBX = os.path.join(PACK_ROOT, "MotusMan_v55", "MotusMan_v55.fbx")
ANIM_ROOT = os.path.join(PACK_ROOT, "Animation")
OUT_MOTION = os.path.join(HERE, "..", "assets", "humans", "motion.bin")
BACKUP_MOTION = os.path.join(HERE, "..", "assets", "humans", "motion_legacy.bin.bak")
OUT_AIM = os.path.join(HERE, "..", "assets", "humans", "aim_offsets.bin")

SIDE = ["Shoulder", "Arm", "ForeArm", "Hand", "UpLeg", "Leg", "Foot", "ToeBase"]
BONES = ["Hips", "Spine", "Spine1", "Spine2", "Spine3", "Spine4", "Neck", "Neck1", "Head"] + [
    s + b for s in ("Left", "Right") for b in SIDE
]
BI = {b: i for i, b in enumerate(BONES)}
FPS = 30.0

# Canonical MOTN skeleton hierarchy & rest offsets (matching assets/humans/motion.bin & moves.bin!)
TGT_UP = np.array([-1, 0, 1, 2, 3, 4, 5, 6, 7, 5, 9, 10, 11, 0, 13, 14, 15, 5, 17, 18, 19, 0, 21, 22, 23], dtype=np.int32)
TGT_OFF = np.array([
    [-0.0233,  0.9544,  0.0344],
    [ 0.0000,  0.0368,  0.0000],
    [ 0.0000,  0.0680,  0.0000],
    [ 0.0000,  0.0724,  0.0000],
    [ 0.0000,  0.0852,  0.0000],
    [ 0.0000,  0.1944,  0.0000],
    [ 0.0000,  0.1189,  0.0000],
    [ 0.0000,  0.0511,  0.0000],
    [ 0.0000,  0.0491,  0.0000],
    [ 0.0143,  0.0552, -0.0131],
    [ 0.1401,  0.0000,  0.0000],
    [ 0.2777,  0.0000,  0.0000],
    [ 0.2725,  0.0000,  0.0000],
    [ 0.0997, -0.0237,  0.0011],
    [ 0.0000, -0.4334,  0.0000],
    [ 0.0000, -0.4222,  0.0000],
    [-0.0054, -0.0701,  0.1524],
    [-0.0143,  0.0552, -0.0131],
    [-0.1401,  0.0000,  0.0000],
    [-0.2777,  0.0000,  0.0000],
    [-0.2725,  0.0000,  0.0000],
    [-0.0997, -0.0237,  0.0012],
    [ 0.0000, -0.4334,  0.0000],
    [ 0.0000, -0.4222,  0.0000],
    [ 0.0054, -0.0701,  0.1524],
], dtype=np.float32)
TGT_LEG = float(np.linalg.norm(TGT_OFF[BI["LeftLeg"]]) + np.linalg.norm(TGT_OFF[BI["LeftFoot"]]))

SRC_BONES = [
    "Root", "Hips", "Spine", "Spine1", "Spine2", "Neck", "Head",
    "LeftShoulder", "LeftArm", "LeftForeArm", "LeftHand",
    "LeftUpLeg", "LeftLeg", "LeftFoot", "LeftToeBase",
    "RightShoulder", "RightArm", "RightForeArm", "RightHand",
    "RightUpLeg", "RightLeg", "RightFoot", "RightToeBase",
]


def mat_to_quat(m):
    """(N, 3, 3) -> sign-continuous (N, 4) xyzw unit quaternions."""
    n = len(m)
    m00, m11, m22 = m[:, 0, 0], m[:, 1, 1], m[:, 2, 2]
    t = np.stack([1 + m00 - m11 - m22, 1 - m00 + m11 - m22, 1 - m00 - m11 + m22, 1 + m00 + m11 + m22], 1)
    a, b, c = m[:, 2, 1] - m[:, 1, 2], m[:, 0, 2] - m[:, 2, 0], m[:, 1, 0] - m[:, 0, 1]
    d, e, f = m[:, 0, 1] + m[:, 1, 0], m[:, 0, 2] + m[:, 2, 0], m[:, 1, 2] + m[:, 2, 1]
    q = np.stack([
        np.stack([t[:, 0], d, e, a], 1),
        np.stack([d, t[:, 1], f, b], 1),
        np.stack([e, f, t[:, 2], c], 1),
        np.stack([a, b, c, t[:, 3]], 1),
    ], 1)
    o = q[np.arange(n), t.argmax(1)]
    o /= np.maximum(np.linalg.norm(o, axis=1, keepdims=True), 1e-12)
    for i in range(1, n):
        if o[i] @ o[i - 1] < 0:
            o[i] = -o[i]
    return o


def quat_to_mat(q):
    q = q / np.maximum(np.linalg.norm(q, axis=-1, keepdims=True), 1e-12)
    x, y, z, w = q[..., 0], q[..., 1], q[..., 2], q[..., 3]
    xx, yy, zz = x * x, y * y, z * z
    xy, xz, yz = x * y, x * z, y * z
    wx, wy, wz = w * x, w * y, w * z
    m = np.empty(q.shape[:-1] + (3, 3), dtype=np.float64)
    m[..., 0, 0] = 1 - 2 * (yy + zz); m[..., 0, 1] = 2 * (xy - wz);     m[..., 0, 2] = 2 * (xz + wy)
    m[..., 1, 0] = 2 * (xy + wz);     m[..., 1, 1] = 1 - 2 * (xx + zz); m[..., 1, 2] = 2 * (yz - wx)
    m[..., 2, 0] = 2 * (xz - wy);     m[..., 2, 1] = 2 * (yz + wx);     m[..., 2, 2] = 1 - 2 * (xx + yy)
    return m


def slerp_id_mat(M, frac):
    """Spherical power M^frac for (N, 3, 3) rotation matrices."""
    q = mat_to_quat(M)
    q = np.where(q[:, 3:4] < 0, -q, q)
    w = np.clip(q[:, 3], -1.0, 1.0)
    ang = np.arccos(w)
    s = np.sin(ang)
    small = s < 1e-6
    t0 = np.where(small, 1.0 - frac, np.sin((1.0 - frac) * ang) / np.where(small, 1.0, s))
    t1 = np.where(small, frac, np.sin(frac * ang) / np.where(small, 1.0, s))
    out = q * t1[:, None]
    out[:, 3] += t0
    out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-12)
    return quat_to_mat(out)


def swing_mat(u, v):
    """Minimal rotation matrix taking unit vector u -> unit vector v."""
    u = u / np.maximum(np.linalg.norm(u), 1e-12)
    v = v / np.maximum(np.linalg.norm(v), 1e-12)
    c = float(np.dot(u, v))
    if c > 0.999999:
        return np.eye(3)
    if c < -0.999999:
        ax = np.array([1.0, 0.0, 0.0]) if abs(u[0]) < 0.9 else np.array([0.0, 0.0, 1.0])
        ax = np.cross(u, ax); ax /= np.linalg.norm(ax)
        return 2.0 * np.outer(ax, ax) - np.eye(3)
    cr = np.cross(u, v)
    K = np.array([[0, -cr[2], cr[1]], [cr[2], 0, -cr[0]], [-cr[1], cr[0], 0]])
    return np.eye(3) + K + K @ K / (1.0 + c)


def compute_bind_data():
    """Extract world bind-pose rotations (aligned to MOTN canonical T-pose) & leg scale from MotusMan_v55.fbx."""
    s = fbx.Scene(BIND_FBX)
    ids = {v: k for k, v in s.name.items()}
    t = np.array([0.0])
    world = {}

    def get_w(mid):
        if mid in world:
            return world[mid]
        lr, lp = s.local(mid, t)
        if mid in s.par:
            pr, pp = get_w(s.par[mid])
            wr = pr @ lr
            wp = pp + np.einsum("nij,nj->ni", pr, lp)
        else:
            wr, wp = lr, lp
        world[mid] = (wr, wp)
        return wr, wp

    R_bind = {}
    P_bind = {}
    for b in SRC_BONES:
        wr, wp = get_w(ids[b])
        R_bind[b] = wr[0].copy()
        P_bind[b] = wp[0].copy() / 100.0

    # Align bind-pose A-stance legs (7 deg outward splay) onto MOTN's vertical -Y rest leg direction
    # so G_tgt[b] = R_anim[b] @ R_bind_T[b] maps a vertical leg to Identity!
    R_bind_inv = {b: R_bind[b].T.copy() for b in SRC_BONES}
    for side in ("Left", "Right"):
        v_th = P_bind[side + "Leg"] - P_bind[side + "UpLeg"]
        v_sh = P_bind[side + "Foot"] - P_bind[side + "Leg"]
        # R_canon = S @ R_bind  where S swings actual bind bone dir -> -Y
        # Then G_tgt = R_anim @ R_bind.T @ S.T  so when R_anim == R_bind (A-stance), G_tgt == S.T (splayed out!)
        # and when leg is vertical, R_anim == S @ R_bind => G_tgt == I!
        S_th = swing_mat(v_th, np.array([0.0, -1.0, 0.0]))
        S_sh = swing_mat(v_sh, np.array([0.0, -1.0, 0.0]))
        R_bind_inv[side + "UpLeg"] = R_bind[side + "UpLeg"].T @ S_th.T
        R_bind_inv[side + "Leg"] = R_bind[side + "Leg"].T @ S_sh.T

    src_leg = float(
        np.linalg.norm(P_bind["LeftLeg"] - P_bind["LeftUpLeg"])
        + np.linalg.norm(P_bind["LeftFoot"] - P_bind["LeftLeg"])
    )
    leg_scale = TGT_LEG / max(src_leg, 1e-4)
    return R_bind_inv, leg_scale


BIND_INV, LEG_SCALE = compute_bind_data()


def eval_fbx_world(path, times=None):
    """Evaluate world rotations & positions (metres) for all SRC_BONES at 30 fps (or explicit times)."""
    s = fbx.Scene(path)
    lo, hi, _ = s.span()
    if times is None:
        if lo is None or hi <= lo:
            times = np.array([0.0 if lo is None else float(lo)])
        else:
            n = max(2, int(round((hi - lo) / fbx.TICKS * FPS)) + 1)
            times = lo + np.arange(n) * (fbx.TICKS / FPS)
    ids = {v: k for k, v in s.name.items()}
    world = {}

    def get_w(mid):
        if mid in world:
            return world[mid]
        lr, lp = s.local(mid, times)
        if mid in s.par:
            pr, pp = get_w(s.par[mid])
            wr = pr @ lr
            wp = pp + np.einsum("nij,nj->ni", pr, lp)
        else:
            wr, wp = lr, lp
        world[mid] = (wr, wp)
        return wr, wp

    wr_out = {}
    wp_out = {}
    for b in SRC_BONES:
        wr, wp = get_w(ids[b])
        wr_out[b] = wr
        wp_out[b] = wp / 100.0
    return wr_out, wp_out


def retarget_world_mats(wr, wp):
    """Map MotusMan world matrices -> 25 canonical MOTN world matrices G (25, N, 3, 3) & scaled hip_w (N, 3)."""
    n = len(wp["Hips"])
    # Exact canonical world rotations for every MotusMan bone
    C = {b: wr[b] @ BIND_INV[b] for b in SRC_BONES}
    G = np.empty((25, n, 3, 3), dtype=np.float64)
    G[BI["Hips"]] = C["Hips"]

    # Distribute 3 MotusMan spine joints (Spine, Spine1, Spine2) smoothly across 5 MOTN spine joints
    # so G[Spine4] == C["Spine2"] identically (zero loss of chest orientation!)
    d_sp0 = np.transpose(C["Hips"], (0, 2, 1)) @ C["Spine"]
    d_sp1 = np.transpose(C["Spine"], (0, 2, 1)) @ C["Spine1"]
    d_sp2 = np.transpose(C["Spine1"], (0, 2, 1)) @ C["Spine2"]
    G[BI["Spine"]]  = C["Hips"] @ slerp_id_mat(d_sp0, 0.45)
    G[BI["Spine1"]] = C["Spine"]
    G[BI["Spine2"]] = C["Spine"] @ slerp_id_mat(d_sp1, 0.50)
    G[BI["Spine3"]] = C["Spine1"]
    G[BI["Spine4"]] = C["Spine1"] @ d_sp2  # == C["Spine2"]

    # Distribute Neck smoothly across Neck & Neck1
    d_nk = np.transpose(C["Spine2"], (0, 2, 1)) @ C["Neck"]
    G[BI["Neck"]]  = C["Spine2"] @ slerp_id_mat(d_nk, 0.50)
    G[BI["Neck1"]] = C["Neck"]
    G[BI["Head"]]  = C["Head"]

    # Direct 1:1 limbs
    for side in ("Left", "Right"):
        for part in SIDE:
            nm = side + part
            G[BI[nm]] = C[nm]

    hip_w = wp["Hips"] * LEG_SCALE
    return G, hip_w


def normalize_clip_name(fname):
    """Clean filename -> clip name (fixes upstream typo 'MOB1_Jog_F_Jump_LU_ Air_IPC')."""
    base = os.path.basename(fname)[:-4]
    return base.replace("_ Air_", "_Air_").replace(" ", "")


def is_loop_clip(name):
    return name.endswith("_Loop") or name.endswith("_Idle") or name.endswith("_Idle_v2") or name.endswith("_Idle_V2")


def chain_loop_cycles(root, hip, q, foot, cycles=3):
    """Seamlessly chain a cyclic loop clip `cycles` times, advancing root XZ and root yaw cumulatively."""
    n = len(root)
    if n < 6 or cycles <= 1:
        return root, hip, q, foot
    # Step per cycle (frame n-1 corresponds to frame 0 of the next cycle)
    dx_c = float(root[-1, 0] - root[0, 0])
    dz_c = float(root[-1, 1] - root[0, 1])
    dyaw_c = float(root[-1, 2] - root[0, 2])
    y0 = float(root[0, 2])
    # Express cycle step in frame-0 facing local coordinates
    c0, s0 = np.cos(-y0), np.sin(-y0)
    lx = dx_c * c0 + dz_c * s0
    lz = dz_c * c0 - dx_c * s0

    roots, hips, qs, foots = [], [], [], []
    cur_x, cur_z, cur_yaw = float(root[0, 0]), float(root[0, 1]), y0
    # Relative trajectory inside one cycle (in frame-0 local coordinates)
    rx = root[:, 0] - root[0, 0]
    rz = root[:, 1] - root[0, 1]
    rlx = rx * c0 + rz * s0
    rlz = rz * c0 - rx * s0
    ryaw = root[:, 2] - y0

    for k in range(cycles):
        sl = slice(0, n - 1) if k < cycles - 1 else slice(0, n)
        ck, sk = np.cos(cur_yaw), np.sin(cur_yaw)
        wx = cur_x + rlx[sl] * ck + rlz[sl] * sk
        wz = cur_z + rlz[sl] * ck - rlx[sl] * sk
        wy = cur_yaw + ryaw[sl]
        roots.append(np.stack([wx, wz, wy], 1))
        hips.append(hip[sl].copy())
        qs.append(q[sl].copy())
        foots.append(foot[sl].copy())
        # Advance cycle anchor
        cur_x += lx * ck + lz * sk
        cur_z += lz * ck - lx * sk
        cur_yaw += dyaw_c

    q_all = np.concatenate(qs, 0)
    # Keep quaternion sign continuous across cycle joins
    for b in range(25):
        for i in range(1, len(q_all)):
            if q_all[i, b] @ q_all[i - 1, b] < 0:
                q_all[i, b] = -q_all[i, b]
    return np.concatenate(roots, 0).astype(np.float32), np.concatenate(hips, 0).astype(np.float32), q_all.astype(np.float32), np.concatenate(foots, 0).astype(np.uint8)


def is_turning_clip(name):
    """True for clips whose authored character facing actually rotates (turns-in-place, pivoted starts, mid-motion pivots, circular arcs)."""
    if "_CIR_Loop" in name or "_Turn_In_Place_" in name:
        return True
    for ang in ("45", "90", "135", "180"):
        if f"_L_{ang}" in name or f"_R_{ang}" in name or f"_L{ang}_" in name or f"_R{ang}_" in name:
            return True
    return False


def bake_one_clip(args):
    path, is_split_jump = args
    name = normalize_clip_name(path)
    wr, wp = eval_fbx_world(path)
    G, hip_w = retarget_world_mats(wr, wp)
    n = len(hip_w)

    # Authored facing starts at 0 (+Z) for every clip in Mobility 27B Pro.
    # Non-turning strafe/backpedal clips keep yaw = 0 so Hips preserves its natural oblique stride angle while root moves pure L/R/FL/FR/B!
    # True turning clips (turns-in-place, 90/180 pivots, L45..R180_Fwd starts, CIR loops) integrate relative unwrapped Hips yaw from frame 0.
    yaw = np.zeros(n, dtype=np.float64)
    if is_turning_clip(name):
        fwd = G[0, :, :, 2]
        flen = np.hypot(fwd[:, 0], fwd[:, 2])
        yaw_raw = np.arctan2(fwd[:, 0], fwd[:, 2])
        good = np.where(flen > 0.25)[0]
        if len(good) > 0:
            y_abs = np.zeros(n, dtype=np.float64)
            y_abs[0] = yaw_raw[good[0]]
            for i in range(1, n):
                if flen[i] > 0.25:
                    dy = (yaw_raw[i] - y_abs[i - 1] + np.pi) % (2 * np.pi) - np.pi
                    y_abs[i] = y_abs[i - 1] + dy
                else:
                    y_abs[i] = y_abs[i - 1]
            yaw = y_abs - y_abs[0]

    # Local rotations relative to parent (and root yaw for Hips)
    cy, sy = np.cos(yaw), np.sin(yaw)
    Ry_inv = np.zeros((n, 3, 3), dtype=np.float64)
    Ry_inv[:, 0, 0] = cy;  Ry_inv[:, 0, 2] = -sy
    Ry_inv[:, 1, 1] = 1.0
    Ry_inv[:, 2, 0] = sy;  Ry_inv[:, 2, 2] = cy

    L_mat = np.empty((25, n, 3, 3), dtype=np.float64)
    L_mat[0] = Ry_inv @ G[0]
    for j in range(1, 25):
        u = int(TGT_UP[j])
        L_mat[j] = np.transpose(G[u], (0, 2, 1)) @ G[j]

    # Compute MOTN FK toe heights to anchor floor cleanly
    tp = np.empty((25, n, 3), dtype=np.float64)
    tp[0] = hip_w
    for j in range(1, 25):
        u = int(TGT_UP[j])
        tp[j] = tp[u] + np.einsum("nij,j->ni", G[u], TGT_OFF[j])

    toe_min_y = np.minimum(tp[BI["LeftToeBase"], :, 1], tp[BI["RightToeBase"], :, 1])
    # Preserve airborne arcs & death falls: anchor using grounded reference frames, never shift air-loop clips!
    if "_Air_IPC" in name:
        shift_y = -0.025  # MotusMan sole thickness offset (~2.5 cm) so Air matches Start/Land seamlessly
    elif is_split_jump or "_Jump" in name or "_Hop" in name or "_Death_" in name:
        # Use frame 0..min(5, n) for Start/Full jumps/Deaths, or last 5 frames for Land clips
        if "_Land_IPC" in name:
            floor_y = float(np.min(toe_min_y[max(0, n - 6):]))
        else:
            floor_y = float(np.min(toe_min_y[:min(6, n)]))
        shift_y = float(np.clip(0.005 - floor_y, -0.15, 0.15))
    else:
        floor_y = float(np.percentile(toe_min_y, 2))
        shift_y = float(np.clip(0.005 - floor_y, -0.25, 0.25))

    hip_w = hip_w.copy()
    hip_w[:, 1] += shift_y
    tp[:, :, 1] += shift_y

    # Root XZ starts at origin on frame 0; hip carries vertical height (and zero XZ offset)
    x0, z0 = float(hip_w[0, 0]), float(hip_w[0, 2])
    root = np.stack([hip_w[:, 0] - x0, hip_w[:, 2] - z0, yaw], 1).astype(np.float32)
    hip = np.stack([np.zeros(n), hip_w[:, 1], np.zeros(n)], 1).astype(np.float32)
    q = np.stack([mat_to_quat(L_mat[j]) for j in range(25)], 1).astype(np.float32)

    assert np.isfinite(root).all() and np.isfinite(hip).all() and np.isfinite(q).all(), f"NaN in {name}"

    # Foot contacts (0 for Air_IPC; otherwise speed + toe height with 5-frame median smoothing)
    if "_Air_IPC" in name:
        foot_u8 = np.zeros(n, dtype=np.uint8)
    else:
        foot = []
        way = np.linalg.norm(np.gradient(root[:, :2], axis=0), axis=1) * FPS if n >= 3 else np.zeros(n)
        for b in ("LeftToeBase", "RightToeBase"):
            x = tp[BI[b]]
            v = np.linalg.norm(np.gradient(x, axis=0), axis=1) * FPS if n >= 3 else np.zeros(n)
            down = (v < 0.34 + 0.14 * way) & (x[:, 1] < 0.052)
            if n >= 5:
                w = np.lib.stride_tricks.sliding_window_view(np.pad(down.astype(int), 2, "edge"), 5).sum(1)
                foot.append(w >= 3)
            else:
                foot.append(down)
        foot_u8 = (foot[0].astype(np.uint8) * 1 + foot[1].astype(np.uint8) * 2)

    # Seamlessly tile looping clips (3 cycles) so motion-matching lookahead & circular loops never stall
    if not is_split_jump and is_loop_clip(name):
        cycles = 3 if n < 80 else 2
        root, hip, q, foot_u8 = chain_loop_cycles(root, hip, q, foot_u8, cycles=cycles)

    return name, root, hip, q, foot_u8


def bake_aim_offsets():
    """Bake all 18 Aim_Offsets (9 Stand + 9 Crouch) as relative bone rotation deltas vs Center."""
    aim_dir = os.path.join(ANIM_ROOT, "Aim_Offsets")
    # Grid order: 3 pitch rows (D90, mid=0, U90) x 3 yaw cols (L90, center=0, R90)
    # Wait: pack has Center, L90, R90, U90, D90, LU45, RU45, LD45, RD45!
    SLOTS = [
        "LD45", "D90", "RD45",
        "L90", "Center", "R90",
        "LU45", "U90", "RU45",
    ]
    grids = []
    for prefix in ("MOB1_Stand_Relaxed_Look_", "MOB1_Crouch_Look_"):
        # Compute local bone rotations for each of the 9 poses
        locals_9 = {}
        for slot in SLOTS:
            path = os.path.join(aim_dir, f"{prefix}{slot}.fbx")
            assert os.path.exists(path), f"Missing aim offset: {path}"
            wr, wp = eval_fbx_world(path, times=np.array([0.0]))
            G, _ = retarget_world_mats(wr, wp)
            # Extract local rotations (world for Hips, parent-relative for 1..24)
            L = np.empty((25, 3, 3), dtype=np.float64)
            L[0] = G[0, 0]
            for j in range(1, 25):
                L[j] = G[int(TGT_UP[j]), 0].T @ G[j, 0]
            locals_9[slot] = L

        # Relative delta vs Center: delta[j] = L_slot[j] @ L_center[j].T (so Center == Identity!)
        L_ref = locals_9["Center"]
        grid_q = np.empty((9, 25, 4), dtype=np.float32)
        for si, slot in enumerate(SLOTS):
            L_s = locals_9[slot]
            dM = np.empty((25, 3, 3), dtype=np.float64)
            for j in range(25):
                # Keep legs & hips clean (zero additive drift on lower body); apply full upper-body look (Spine..Head + Shoulders + Arms)
                if j == 0 or (13 <= j <= 16) or (21 <= j <= 24):
                    dM[j] = np.eye(3)
                else:
                    dM[j] = L_s[j] @ L_ref[j].T
            q = mat_to_quat(dM)
            # Ensure positive w for clean additive slerp/nlerp
            q = np.where(q[:, 3:4] < 0, -q, q)
            grid_q[si] = q.astype(np.float32)
        grids.append(grid_q)

    # Pack binary: b"AIMO" + u32 version(1) + u32 n_grids(2) + u32 n_slots(9) + u32 n_bones(25) + float32[2][9][25][4]
    arr = np.stack(grids, 0).astype("<f4")
    with open(OUT_AIM, "wb") as f:
        f.write(b"AIMO" + struct.pack("<4I", 1, 2, 9, 25))
        f.write(arr.tobytes())
    print(f"Wrote {OUT_AIM}: 2 grids (Stand + Crouch) x 9 look poses = 18 aim offsets ({os.path.getsize(OUT_AIM)/1024:.1f} KB)")


def main():
    t0 = time.time()
    rm_files = [(p, False) for p in sorted(glob.glob(os.path.join(ANIM_ROOT, "Root_Motion", "*.fbx")))]
    sj_files = [(p, True)  for p in sorted(glob.glob(os.path.join(ANIM_ROOT, "IPC", "Split_Jumps", "*.fbx")))]
    all_jobs = rm_files + sj_files
    print(f"Baking {len(rm_files)} Root_Motion + {len(sj_files)} Split_Jumps = {len(all_jobs)} clips (plus 18 Aim_Offsets)...")

    with Pool(min(12, max(1, os.cpu_count() // 2))) as pool:
        clips = pool.map(bake_one_clip, all_jobs, chunksize=4)

    # Backup legacy motion.bin once
    if os.path.exists(OUT_MOTION) and not os.path.exists(BACKUP_MOTION):
        shutil.copy2(OUT_MOTION, BACKUP_MOTION)
        print(f"Backed up legacy motion.bin -> {BACKUP_MOTION}")

    names_bytes = "\n".join(f"{c[0]}|{len(c[1])}" for c in clips).encode("utf-8")
    names_bytes += b" " * (-len(names_bytes) % 4)
    total_frames = sum(len(c[1]) for c in clips)

    with open(OUT_MOTION, "wb") as f:
        f.write(b"MOTN" + struct.pack("<4I", len(clips), total_frames, len(BONES), len(names_bytes)) + names_bytes)
        f.write(TGT_UP.astype("<i4").tobytes())
        f.write(TGT_OFF.astype("<f4").tobytes())
        f.write(np.concatenate([c[1] for c in clips]).astype("<f4").tobytes())
        f.write(np.concatenate([c[2] for c in clips]).astype("<f4").tobytes())
        f.write(np.round(np.clip(np.concatenate([c[3] for c in clips]), -1.0, 1.0) * 32767.0).astype("<i2").tobytes())
        f.write(np.concatenate([c[4] for c in clips]).astype("u1").tobytes())

    foot = np.concatenate([c[4] for c in clips])
    print(
        f"Wrote {OUT_MOTION}: {len(clips)} clips, {total_frames} frames ({total_frames/FPS/60:.1f} min), "
        f"{os.path.getsize(OUT_MOTION)/1e6:.1f} MB in {time.time()-t0:.1f}s"
    )
    print(f"  Contacts: left down {(foot & 1).mean()*100:.0f}%, right {(foot >> 1).mean()*100:.0f}%, both up {(foot == 0).mean()*100:.0f}%")

    # Sanity-check key clips
    by_name = {c[0]: c for c in clips}
    for k in ("MOB1_Stand_Relaxed_Idle", "MOB1_Walk_F_Loop", "MOB1_Jog_F_Loop", "MOB1_Run_F_Loop",
              "MOB1_CrouchWalk_F_Loop", "MOB1_Walk_L_CIR_Loop", "MOB1_Run_F_Jump_LU", "MOB1_Run_F_Jump_LU_Air_IPC"):
        _, rt, hp, _, ft = by_name[k]
        dist = float(np.linalg.norm(rt[-1, :2] - rt[0, :2]))
        dur = (len(rt) - 1) / FPS
        dyaw = float(np.degrees(rt[-1, 2] - rt[0, 2]))
        print(f"  {k:30s} {len(rt):3d}f ({dur:.2f}s) dist={dist:.2f}m ({dist/max(dur,1e-4):.2f}m/s) dyaw={dyaw:+.0f}deg hipY=[{hp[:,1].min():.2f},{hp[:,1].max():.2f}] L={(ft&1).mean()*100:.0f}% R={(ft>>1).mean()*100:.0f}%")

    bake_aim_offsets()
    print(f"ALL {len(clips) + 18} / 304 Mobility 27B Pro animations baked cleanly!")


if __name__ == "__main__":
    main()
