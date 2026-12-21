"""Pure-NumPy BVH + GLB parser and world-space retargeter onto treeworld's 25-bone skeleton.

Supports:
  - 100STYLE skeleton GLBs (CC BY 4.0, 60 fps -> 30 fps)
  - CMU MoCap BVHs (Public Domain, 120 fps -> 30 fps)
  - Ubisoft LAFAN1 BVHs (CC BY-NC-ND 4.0, 30 fps)
  - Bandai Namco Research Motion Dataset 1 & 2 BVHs (CC BY-NC 4.0, 30 fps)

Outputs clips matching tools/motion.py format (30 fps, metres, Y-up, +Z forward, +X left).
"""
import glob, json, os, struct, sys
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
BASE_MOTION = os.path.join(HERE, "..", "assets", "humans", "motion.bin")
SIDE = ["Shoulder", "Arm", "ForeArm", "Hand", "UpLeg", "Leg", "Foot", "ToeBase"]
BONES = ["Hips", "Spine", "Spine1", "Spine2", "Spine3", "Spine4", "Neck", "Neck1", "Head"] + [
    s + b for s in ("Left", "Right") for b in SIDE
]
BI = {b: i for i, b in enumerate(BONES)}
FPS = 30


# --------------------------------------------------------------------------- quaternion / matrix math (vectorized, xyzw)
def mat_to_quat(m):
    """(N, 3, 3) rotation matrices -> sign-continuous (N, 4) xyzw unit quaternions."""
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
    o /= np.maximum(np.linalg.norm(o, axis=1, keepdims=True), 1e-8)
    for i in range(1, n):
        if o[i] @ o[i - 1] < 0:
            o[i] = -o[i]
    return o


def quat_to_mat(q):
    """(N, 4) xyzw -> (N, 3, 3)."""
    q = q / np.maximum(np.linalg.norm(q, axis=-1, keepdims=True), 1e-8)
    x, y, z, w = q[..., 0], q[..., 1], q[..., 2], q[..., 3]
    xx, yy, zz = x * x, y * y, z * z
    xy, xz, yz = x * y, x * z, y * z
    wx, wy, wz = w * x, w * y, w * z
    m = np.empty(q.shape[:-1] + (3, 3), dtype=np.float64)
    m[..., 0, 0] = 1 - 2 * (yy + zz); m[..., 0, 1] = 2 * (xy - wz);     m[..., 0, 2] = 2 * (xz + wy)
    m[..., 1, 0] = 2 * (xy + wz);     m[..., 1, 1] = 1 - 2 * (xx + zz); m[..., 1, 2] = 2 * (yz - wx)
    m[..., 2, 0] = 2 * (xz - wy);     m[..., 2, 1] = 2 * (yz + wx);     m[..., 2, 2] = 1 - 2 * (xx + yy)
    return m


def q_slerp_id(q, frac):
    """Spherical interpolate from identity to q by frac in [0, 1]. q: (N, 4) xyzw."""
    q = q / np.maximum(np.linalg.norm(q, axis=-1, keepdims=True), 1e-8)
    q = np.where(q[:, 3:4] < 0, -q, q)
    w = np.clip(q[:, 3], -1.0, 1.0)
    ang = np.arccos(w)
    s = np.sin(ang)
    small = s < 1e-6
    t0 = np.where(small, 1.0 - frac, np.sin((1.0 - frac) * ang) / np.where(small, 1.0, s))
    t1 = np.where(small, frac, np.sin(frac * ang) / np.where(small, 1.0, s))
    out = q * t1[:, None]
    out[:, 3] += t0
    out /= np.maximum(np.linalg.norm(out, axis=-1, keepdims=True), 1e-8)
    return out


def swing_mat(u, v):
    """Minimal rotation matrix rotating unit vector u -> unit vector v."""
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


def euler_batch(vals_deg, order):
    """vals_deg: (N, 3) degrees, order: list of 'Xrotation'/'Yrotation'/'Zrotation' -> (N, 3, 3)."""
    n = len(vals_deg)
    R = np.broadcast_to(np.eye(3), (n, 3, 3)).copy()
    for k, ch in enumerate(order):
        a = np.deg2rad(vals_deg[:, k])
        c, s = np.cos(a), np.sin(a)
        m = np.zeros((n, 3, 3), dtype=np.float64)
        if ch == "Xrotation":
            m[:, 0, 0] = 1; m[:, 1, 1] = c; m[:, 1, 2] = -s; m[:, 2, 1] = s; m[:, 2, 2] = c
        elif ch == "Yrotation":
            m[:, 0, 0] = c; m[:, 0, 2] = s; m[:, 1, 1] = 1; m[:, 2, 0] = -s; m[:, 2, 2] = c
        elif ch == "Zrotation":
            m[:, 0, 0] = c; m[:, 0, 1] = -s; m[:, 1, 0] = s; m[:, 1, 1] = c; m[:, 2, 2] = 1
        R = R @ m
    return R


def load_target_rest(path=BASE_MOTION):
    with open(path, "rb") as f:
        assert f.read(4) == b"MOTN"
        nc, nf, nb, nt = struct.unpack("<4I", f.read(16))
        f.read(nt)
        up = np.frombuffer(f.read(nb * 4), "<i4").copy()
        off = np.frombuffer(f.read(nb * 12), "<f4").reshape(nb, 3).copy()
    leg_len = float(np.linalg.norm(off[BI["LeftLeg"]]) + np.linalg.norm(off[BI["LeftFoot"]]))
    return up, off, leg_len


TGT_UP, TGT_OFF, TGT_LEG = load_target_rest()


# --------------------------------------------------------------------------- BVH parser (fast vectorized FK)
def parse_bvh(path):
    with open(path, "r", encoding="utf-8", errors="ignore") as f:
        text = f.read()
    mi = text.index("MOTION")
    hdr = text[:mi].splitlines()
    stack, nodes = [], []
    for line in hdr:
        s = line.strip()
        if s.startswith("ROOT ") or s.startswith("JOINT "):
            nodes.append({"name": s.split()[1], "par": stack[-1] if stack else -1, "off": np.zeros(3), "ch": []})
            stack.append(len(nodes) - 1)
        elif s.startswith("End Site"):
            stack.append(-2)
        elif s.startswith("OFFSET "):
            if stack and stack[-1] >= 0:
                nodes[stack[-1]]["off"] = np.array([float(x) for x in s.split()[1:4]], dtype=np.float64)
        elif s.startswith("CHANNELS "):
            parts = s.split()
            if stack and stack[-1] >= 0:
                nodes[stack[-1]]["ch"] = parts[2:2 + int(parts[1])]
        elif s == "}":
            if stack:
                stack.pop()
    mlines = text[mi:].splitlines()
    nfr = int(mlines[1].split()[1])
    ft = float(mlines[2].split()[2])
    nch = sum(len(nd["ch"]) for nd in nodes)
    data = np.fromstring(" ".join(mlines[3:]), sep=" ", dtype=np.float64)
    if data.size < nfr * nch:
        nfr = data.size // nch
    data = data[:nfr * nch].reshape(nfr, nch)
    return nodes, ft, data


def bvh_fk(nodes, data, step=1):
    """Compute local & world rotations (N, 3, 3) and positions (N, 3) for every joint, optionally subsampled."""
    if step > 1:
        data = data[::step]
    n = len(data)
    nj = len(nodes)
    wr = np.empty((nj, n, 3, 3), dtype=np.float64)
    wp = np.empty((nj, n, 3), dtype=np.float64)
    o = 0
    for j, nd in enumerate(nodes):
        ch = nd["ch"]
        k = len(ch)
        vals = data[:, o:o + k]; o += k
        pos = np.broadcast_to(nd["off"], (n, 3)).copy()
        rc, rv = [], []
        for ci, c in enumerate(ch):
            if c == "Xposition": pos[:, 0] = vals[:, ci]
            elif c == "Yposition": pos[:, 1] = vals[:, ci]
            elif c == "Zposition": pos[:, 2] = vals[:, ci]
            else: rc.append(c); rv.append(vals[:, ci])
        lr = euler_batch(np.stack(rv, 1), rc) if rv else np.broadcast_to(np.eye(3), (n, 3, 3)).copy()
        p = nd["par"]
        if p < 0:
            wr[j] = lr; wp[j] = pos
        else:
            wr[j] = wr[p] @ lr
            wp[j] = wp[p] + np.einsum("nij,nj->ni", wr[p], pos)
    return wr, wp


# --------------------------------------------------------------------------- final packing from target world rotations
def finalize_clip(name, G_tgt, hip_w, dt_in, anchor_mode="p2"):
    """Convert target world rotations G_tgt (25, N, 3, 3) and hip_w (N, 3) to MOTN arrays at 30 fps.

    Resamples if dt_in doesn't match 1/30 s cleanly.
    """
    n_in = len(hip_w)
    if n_in < 10:
        return None
    dur = (n_in - 1) * dt_in
    n_out = int(round(dur * FPS)) + 1
    if n_out < 10:
        return None
    t_in = np.arange(n_in) * dt_in
    t_out = np.arange(n_out) / FPS
    if abs(dt_in - 1.0 / FPS) > 1e-4:
        # Linearly resample hip_w and slerp-free normalized quat lerp for G_tgt
        idx_f = np.clip(t_out / dt_in, 0, n_in - 1)
        i0 = np.floor(idx_f).astype(int)
        i1 = np.minimum(i0 + 1, n_in - 1)
        a = (idx_f - i0)[:, None]
        hip_w = hip_w[i0] * (1 - a) + hip_w[i1] * a
        G_new = np.empty((25, n_out, 3, 3), dtype=np.float64)
        for j in range(25):
            qj = mat_to_quat(G_tgt[j])
            qb = qj[i0] * (1 - a) + qj[i1] * a
            qb /= np.maximum(np.linalg.norm(qb, axis=1, keepdims=True), 1e-8)
            G_new[j] = quat_to_mat(qb)
        G_tgt = G_new
    n = len(hip_w)

    # Extract smooth root yaw from Hips world forward (+Z) projected onto XZ
    fwd = G_tgt[0, :, :, 2]  # (N, 3)
    flen = np.hypot(fwd[:, 0], fwd[:, 2])
    yaw_raw = np.arctan2(fwd[:, 0], fwd[:, 2])
    yaw = np.zeros(n, dtype=np.float64)
    # Seed first valid yaw
    good = np.where(flen > 0.25)[0]
    if len(good) == 0:
        return None
    yaw[0] = yaw_raw[good[0]]
    for i in range(1, n):
        if flen[i] > 0.25:
            dy = (yaw_raw[i] - yaw[i - 1] + np.pi) % (2 * np.pi) - np.pi
            yaw[i] = yaw[i - 1] + dy
        else:
            yaw[i] = yaw[i - 1]

    # World positions of toes to anchor the floor height (constant per clip — preserves jumps & climbs!)
    cy, sy = np.cos(yaw), np.sin(yaw)
    Ry_inv = np.zeros((n, 3, 3), dtype=np.float64)
    Ry_inv[:, 0, 0] = cy;  Ry_inv[:, 0, 2] = -sy
    Ry_inv[:, 1, 1] = 1.0
    Ry_inv[:, 2, 0] = sy;  Ry_inv[:, 2, 2] = cy

    # Build local rotations relative to parent (and root yaw for Hips)
    L_mat = np.empty((25, n, 3, 3), dtype=np.float64)
    L_mat[0] = Ry_inv @ G_tgt[0]
    for j in range(1, 25):
        u = int(TGT_UP[j])
        L_mat[j] = np.transpose(G_tgt[u], (0, 2, 1)) @ G_tgt[j]

    # Compute target FK positions (with unshifted hip_w) to measure floor height & foot contacts
    wp = np.empty((25, n, 3), dtype=np.float64)
    wp[0] = hip_w
    for j in range(1, 25):
        u = int(TGT_UP[j])
        wp[j] = wp[u] + np.einsum("nij,j->ni", G_tgt[u], TGT_OFF[j])

    toe_min_y = np.minimum(wp[BI["LeftToeBase"], :, 1], wp[BI["RightToeBase"], :, 1])
    if anchor_mode == "start":
        floor_y = float(np.percentile(toe_min_y[:min(30, n)], 10))
    else:
        floor_y = float(np.percentile(toe_min_y, 2))
    shift_y = 0.005 - floor_y
    if abs(shift_y) < 0.35:
        hip_w = hip_w.copy()
        hip_w[:, 1] += shift_y
        wp[:, :, 1] += shift_y

    # Shift root XZ so frame 0 starts near origin? (Not required by motion.rs, but keeps float32 precision sharp!)
    x0, z0 = float(hip_w[0, 0]), float(hip_w[0, 2])
    root = np.stack([hip_w[:, 0] - x0, hip_w[:, 2] - z0, yaw], 1).astype(np.float32)
    hip = np.stack([np.zeros(n), hip_w[:, 1], np.zeros(n)], 1).astype(np.float32)
    # Local quaternions: (N, 25, 4)
    q = np.stack([mat_to_quat(L_mat[j]) for j in range(25)], 1).astype(np.float32)

    if not (np.isfinite(root).all() and np.isfinite(hip).all() and np.isfinite(q).all()):
        return None

    # Foot contacts matching tools/motion.py
    foot = []
    way = np.linalg.norm(np.gradient(root[:, :2], axis=0), axis=1) * FPS
    for b in ("LeftToeBase", "RightToeBase"):
        x = wp[BI[b]]
        v = np.linalg.norm(np.gradient(x, axis=0), axis=1) * FPS
        down = (v < 0.30 + 0.12 * way) & (x[:, 1] < 0.045)
        w = np.lib.stride_tricks.sliding_window_view(np.pad(down.astype(int), 2, "edge"), 5).sum(1)
        foot.append(w >= 3)
    foot_u8 = (foot[0].astype(np.uint8) * 1 + foot[1].astype(np.uint8) * 2)
    return name, root, hip, q, foot_u8


def compose_parent_world(L_list, G_hip):
    """Unused placeholder."""
    pass


# --------------------------------------------------------------------------- 1) 100STYLE GLB retargeter (CC BY 4.0)
def parse_glb_anim(path):
    with open(path, "rb") as f:
        magic, ver, length = struct.unpack("<3I", f.read(12))
        assert magic == 0x46546C67
        jlen, jtype = struct.unpack("<2I", f.read(8))
        j = json.loads(f.read(jlen).decode("utf-8"))
        blen, btype = struct.unpack("<2I", f.read(8))
        blob = f.read(blen)

    def read_acc(ai):
        acc = j["accessors"][ai]
        bv = j["bufferViews"][acc["bufferView"]]
        off = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
        cnt = acc["count"]
        comp = {5126: np.float32, 5123: np.uint16, 5121: np.uint8, 5122: np.int16}[acc["componentType"]]
        nc = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[acc["type"]]
        stride = bv.get("byteStride", 0)
        item = np.dtype(comp).itemsize * nc
        if stride and stride != item:
            raw = np.frombuffer(blob, np.uint8, count=cnt * stride, offset=off).reshape(cnt, stride)[:, :item]
            arr = raw.copy().view(comp).reshape(cnt, nc)
        else:
            arr = np.frombuffer(blob, comp, count=cnt * nc, offset=off).reshape(cnt, nc)
        if acc.get("normalized", False):
            if comp == np.int16: arr = arr.astype(np.float32) / 32767.0
            elif comp == np.uint16: arr = arr.astype(np.float32) / 65535.0
            elif comp == np.uint8: arr = arr.astype(np.float32) / 255.0
        return arr.astype(np.float64)

    nodes = j["nodes"]
    nmap = {nd["name"]: i for i, nd in enumerate(nodes) if "name" in nd}
    anim = j["animations"][0]
    trans, rots = {}, {}
    times = None
    for ch in anim["channels"]:
        samp = anim["samplers"][ch["sampler"]]
        ti = read_acc(samp["input"]).reshape(-1)
        vi = read_acc(samp["output"])
        ni = ch["target"]["node"]
        if times is None or len(ti) > len(times):
            times = ti
        nm = nodes[ni]["name"]
        if ch["target"]["path"] == "translation":
            trans[nm] = (ti, vi)
        elif ch["target"]["path"] == "rotation":
            rots[nm] = (ti, vi)
    return nodes, nmap, times, trans, rots


def retarget_100style(path, name, stride=2):
    """100STYLE is already canonical T-pose Y-up/+Z-forward/+X-left in metres at 60 fps."""
    nodes, nmap, times, trans, rots = parse_glb_anim(path)
    t_s = times[::stride]
    n = len(t_s)
    dt = float(np.median(np.diff(t_s))) if n > 1 else 1.0 / FPS

    def get_t(nm):
        if nm in trans:
            return trans[nm][1][::stride] if len(trans[nm][0]) == len(times) else np.tile(trans[nm][1][0], (n, 1))
        return np.tile(np.array(nodes[nmap[nm]].get("translation", [0, 0, 0]), dtype=np.float64), (n, 1))

    def get_q(nm):
        if nm in rots and len(rots[nm][0]) == len(times):
            q = rots[nm][1][::stride].copy()
        elif nm in rots:
            q = np.tile(rots[nm][1][0], (n, 1))
        else:
            q = np.tile(np.array(nodes[nmap[nm]].get("rotation", [0, 0, 0, 1]), dtype=np.float64), (n, 1))
        q /= np.maximum(np.linalg.norm(q, axis=1, keepdims=True), 1e-8)
        return q

    # Compute source leg length & scale to target
    src_leg = np.linalg.norm(nodes[nmap["LeftKnee"]]["translation"]) + np.linalg.norm(nodes[nmap["LeftAnkle"]]["translation"])
    sc = TGT_LEG / max(src_leg, 1e-4)
    hip_w = get_t("Hips") * sc

    # Build local target quaternions directly (exact canonical T-pose match!)
    L = np.tile(np.array([0.0, 0.0, 0.0, 1.0]), (25, n, 1))
    L[BI["Hips"]] = get_q("Hips")
    L[BI["Spine"]] = np.tile([0, 0, 0, 1.0], (n, 1))
    L[BI["Spine1"]] = get_q("Chest")
    L[BI["Spine2"]] = get_q("Chest2")
    L[BI["Spine3"]] = get_q("Chest3")
    L[BI["Spine4"]] = get_q("Chest4")
    nq = get_q("Neck")
    nh = q_slerp_id(nq, 0.5)
    L[BI["Neck"]] = nh
    L[BI["Neck1"]] = nh
    L[BI["Head"]] = get_q("Head")
    for side in ("Left", "Right"):
        L[BI[side + "Shoulder"]] = get_q(side + "Collar")
        L[BI[side + "Arm"]] = get_q(side + "Shoulder")
        L[BI[side + "ForeArm"]] = get_q(side + "Elbow")
        L[BI[side + "Hand"]] = get_q(side + "Wrist")
        L[BI[side + "UpLeg"]] = get_q(side + "Hip")
        L[BI[side + "Leg"]] = get_q(side + "Knee")
        L[BI[side + "Foot"]] = get_q(side + "Ankle")
        L[BI[side + "ToeBase"]] = get_q(side + "Toe")

    # Convert to world matrices for finalize_clip
    G = np.empty((25, n, 3, 3), dtype=np.float64)
    G[0] = quat_to_mat(L[0])
    for j in range(1, 25):
        G[j] = G[int(TGT_UP[j])] @ quat_to_mat(L[j])
    return finalize_clip(name, G, hip_w, dt, anchor_mode="p2")


# --------------------------------------------------------------------------- 2) CMU BVH retargeter (Public Domain)
def retarget_cmu(path, name, anchor_mode="p2"):
    nodes, ft, data = parse_bvh(path)
    step = max(1, int(round((1.0 / FPS) / ft)))
    dt = ft * step
    wr, wp = bvh_fk(nodes, data, step=step)
    nmap = {nd["name"]: i for i, nd in enumerate(nodes)}
    if "LeftUpLeg" not in nmap or "LeftLeg" not in nmap or "LeftFoot" not in nmap:
        return None
    n = wp.shape[1]
    src_leg = np.linalg.norm(nodes[nmap["LeftLeg"]]["off"]) + np.linalg.norm(nodes[nmap["LeftFoot"]]["off"])
    sc = TGT_LEG / max(src_leg, 1e-4)
    hip_w = wp[nmap["Hips"]] * sc

    # Swing correction for rest-splayed CMU legs/feet so T-pose aligns cleanly
    def rest_swing(src_nm, child_nm, tgt_dir):
        if src_nm not in nmap or child_nm not in nmap:
            return np.eye(3)
        v = nodes[nmap[child_nm]]["off"]
        if np.linalg.norm(v) < 1e-5:
            return np.eye(3)
        return swing_mat(np.array(tgt_dir, dtype=np.float64), v)

    G = np.empty((25, n, 3, 3), dtype=np.float64)
    def copy_w(tgt_nm, src_nm, S=None):
        M = wr[nmap[src_nm]]
        G[BI[tgt_nm]] = M if S is None else M @ S

    copy_w("Hips", "Hips")
    copy_w("Spine", "LowerBack" if "LowerBack" in nmap else "Spine")
    copy_w("Spine1", "Spine")
    copy_w("Spine2", "Spine")
    copy_w("Spine3", "Spine1" if "Spine1" in nmap else "Spine")
    copy_w("Spine4", "Spine1" if "Spine1" in nmap else "Spine")
    copy_w("Neck", "Neck")
    copy_w("Neck1", "Neck1" if "Neck1" in nmap else "Neck")
    copy_w("Head", "Head")
    for side, sgn in (("Left", 1.0), ("Right", -1.0)):
        copy_w(side + "Shoulder", side + "Shoulder")
        copy_w(side + "Arm", side + "Arm", rest_swing(side + "Arm", side + "ForeArm", [sgn, 0, 0]))
        copy_w(side + "ForeArm", side + "ForeArm", rest_swing(side + "ForeArm", side + "Hand", [sgn, 0, 0]))
        copy_w(side + "Hand", side + "Hand")
        # Crucial: CMU UpLeg rests splayed ~20 deg outward; swing aligns it to vertical -Y
        copy_w(side + "UpLeg", side + "UpLeg", rest_swing(side + "UpLeg", side + "Leg", [0, -1, 0]))
        copy_w(side + "Leg", side + "Leg", rest_swing(side + "Leg", side + "Foot", [0, -1, 0]))
        copy_w(side + "Foot", side + "Foot", rest_swing(side + "Foot", side + "ToeBase", [0, -0.418, 0.908]))
        copy_w(side + "ToeBase", side + "ToeBase")
    return finalize_clip(name, G, hip_w, dt, anchor_mode=anchor_mode)


# --------------------------------------------------------------------------- 3) LAFAN1 BVH retargeter (CC BY-NC-ND 4.0)
_LAFAN_FOOT_BASE = np.array([[0, 0, -1], [0, 1, 0], [1, 0, 0]], dtype=np.float64)  # X->+Z, Y->+Y, Z->-X
_LAFAN_FOOT_FLAT = swing_mat(np.array([0.0, 0.0, 1.0]), np.array([0.0, -0.40, 0.9165])) @ _LAFAN_FOOT_BASE
LAFAN_TP = {
    "spine": np.array([[0, 0, 1], [1, 0, 0], [0, 1, 0]], dtype=np.float64),
    "leg":   np.array([[0, 0, -1], [-1, 0, 0], [0, 1, 0]], dtype=np.float64),
    "foot":  _LAFAN_FOOT_FLAT,
    "toe":   _LAFAN_FOOT_BASE,
    "larm":  np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], dtype=np.float64),
    "rarm":  np.array([[-1, 0, 0], [0, 0, -1], [0, -1, 0]], dtype=np.float64),
}


def retarget_lafan1(path, name, anchor_mode="p2"):
    nodes, ft, data = parse_bvh(path)
    wr, wp = bvh_fk(nodes, data, step=1)
    nmap = {nd["name"]: i for i, nd in enumerate(nodes)}
    n = wp.shape[1]
    src_leg = np.linalg.norm(nodes[nmap["LeftLeg"]]["off"]) + np.linalg.norm(nodes[nmap["LeftFoot"]]["off"])
    sc = TGT_LEG / max(src_leg, 1e-4)
    hip_w = wp[nmap["Hips"]] * sc

    G = np.empty((25, n, 3, 3), dtype=np.float64)
    def copy_w(tgt_nm, src_nm, key):
        G[BI[tgt_nm]] = wr[nmap[src_nm]] @ LAFAN_TP[key].T

    copy_w("Hips", "Hips", "spine")
    copy_w("Spine", "Spine", "spine")
    copy_w("Spine1", "Spine", "spine")
    copy_w("Spine2", "Spine1", "spine")
    copy_w("Spine3", "Spine1", "spine")
    copy_w("Spine4", "Spine2", "spine")
    copy_w("Neck", "Neck", "spine")
    copy_w("Neck1", "Neck", "spine")
    copy_w("Head", "Head", "spine")
    for side, akey in (("Left", "larm"), ("Right", "rarm")):
        copy_w(side + "Shoulder", side + "Shoulder", akey)
        copy_w(side + "Arm", side + "Arm", akey)
        copy_w(side + "ForeArm", side + "ForeArm", akey)
        copy_w(side + "Hand", side + "Hand", akey)
        copy_w(side + "UpLeg", side + "UpLeg", "leg")
        copy_w(side + "Leg", side + "Leg", "leg")
        copy_w(side + "Foot", side + "Foot", "foot")
        copy_w(side + "ToeBase", side + "Toe", "toe")
    return finalize_clip(name, G, hip_w, ft, anchor_mode=anchor_mode)


# --------------------------------------------------------------------------- 4) Bandai Namco BVH retargeter (CC BY-NC 4.0)
_BANDAI_LTOE = np.array([[0, 1, 0], [0, 0, 1], [1, 0, 0]], dtype=np.float64)    # X->+Z, Y->+X, Z->+Y
_BANDAI_RTOE = np.array([[0, 1, 0], [0, 0, -1], [-1, 0, 0]], dtype=np.float64)  # X->-Z, Y->+X, Z->-Y
_BANDAI_LFOOT_FLAT = swing_mat(np.array([0.0, 0.0, 1.0]), np.array([0.0, -0.62, 0.785])) @ _BANDAI_LTOE
_BANDAI_RFOOT_FLAT = swing_mat(np.array([0.0, 0.0, 1.0]), np.array([0.0, -0.62, 0.785])) @ _BANDAI_RTOE
BANDAI_TP = {
    "hips":  np.array([[0, -1, 0], [1, 0, 0], [0, 0, 1]], dtype=np.float64),   # X->+Y, Y->-X, Z->+Z
    "spine": np.array([[0, 0, 1], [1, 0, 0], [0, 1, 0]], dtype=np.float64),    # X->+Y, Y->+Z, Z->+X
    "larm":  np.array([[1, 0, 0], [0, 1, 0], [0, 0, 1]], dtype=np.float64),    # X->+X, Y->+Y, Z->+Z
    "rarm":  np.array([[1, 0, 0], [0, -1, 0], [0, 0, -1]], dtype=np.float64),  # X->+X, Y->-Y, Z->-Z
    "lleg":  np.array([[0, 1, 0], [-1, 0, 0], [0, 0, 1]], dtype=np.float64),   # X->-Y, Y->+X, Z->+Z
    "rleg":  np.array([[0, 1, 0], [1, 0, 0], [0, 0, -1]], dtype=np.float64),   # X->+Y, Y->+X, Z->-Z
    "lfoot": _BANDAI_LFOOT_FLAT,
    "rfoot": _BANDAI_RFOOT_FLAT,
    "ltoe":  _BANDAI_LTOE,
    "rtoe":  _BANDAI_RTOE,
}


def retarget_bandai(path, name):
    nodes, ft, data = parse_bvh(path)
    wr, wp = bvh_fk(nodes, data, step=1)
    nmap = {nd["name"]: i for i, nd in enumerate(nodes)}
    n = wp.shape[1]
    src_leg = np.linalg.norm(nodes[nmap["LowerLeg_L"]]["off"]) + np.linalg.norm(nodes[nmap["Foot_L"]]["off"])
    sc = TGT_LEG / max(src_leg, 1e-4)
    hip_w = wp[nmap["Hips"]] * sc

    G = np.empty((25, n, 3, 3), dtype=np.float64)
    def copy_w(tgt_nm, src_nm, key):
        G[BI[tgt_nm]] = wr[nmap[src_nm]] @ BANDAI_TP[key].T

    copy_w("Hips", "Hips", "hips")
    copy_w("Spine", "Spine", "spine")
    copy_w("Spine1", "Spine", "spine")
    copy_w("Spine2", "Spine", "spine")
    copy_w("Spine3", "Chest", "spine")
    copy_w("Spine4", "Chest", "spine")
    copy_w("Neck", "Neck", "spine")
    copy_w("Neck1", "Neck", "spine")
    copy_w("Head", "Head", "spine")
    copy_w("LeftShoulder", "Shoulder_L", "larm")
    copy_w("LeftArm", "UpperArm_L", "larm")
    copy_w("LeftForeArm", "LowerArm_L", "larm")
    copy_w("LeftHand", "Hand_L", "larm")
    copy_w("RightShoulder", "Shoulder_R", "rarm")
    copy_w("RightArm", "UpperArm_R", "rarm")
    copy_w("RightForeArm", "LowerArm_R", "rarm")
    copy_w("RightHand", "Hand_R", "rarm")
    copy_w("LeftUpLeg", "UpperLeg_L", "lleg")
    copy_w("LeftLeg", "LowerLeg_L", "lleg")
    copy_w("LeftFoot", "Foot_L", "lfoot")
    copy_w("LeftToeBase", "Toes_L", "ltoe")
    copy_w("RightUpLeg", "UpperLeg_R", "rleg")
    copy_w("RightLeg", "LowerLeg_R", "rleg")
    copy_w("RightFoot", "Foot_R", "rfoot")
    copy_w("RightToeBase", "Toes_R", "rtoe")
    return finalize_clip(name, G, hip_w, ft, anchor_mode="p2")


def sanity_check(clip, label=""):
    """Verify bone rest-pose sanity, hip heights, speed, and foot contacts."""
    name, root, hip, q, foot = clip
    n = len(root)
    # Forward kinematics check at frame 0 & mid
    G = np.empty((25, n, 3, 3), dtype=np.float64)
    cy, sy = np.cos(root[:, 2]), np.sin(root[:, 2])
    Ry = np.zeros((n, 3, 3)); Ry[:, 0, 0] = cy; Ry[:, 0, 2] = sy; Ry[:, 1, 1] = 1; Ry[:, 2, 0] = -sy; Ry[:, 2, 2] = cy
    G[0] = Ry @ quat_to_mat(q[:, 0])
    wp = np.empty((25, n, 3))
    wp[0] = np.stack([root[:, 0], hip[:, 1], root[:, 1]], 1)
    for j in range(1, 25):
        u = int(TGT_UP[j])
        G[j] = G[u] @ quat_to_mat(q[:, j])
        wp[j] = wp[u] + np.einsum("nij,j->ni", G[u], TGT_OFF[j])
    spd = np.linalg.norm(np.diff(root[:, :2], axis=0), axis=1) * FPS
    head_y = wp[BI["Head"], :, 1]
    toe_y = np.minimum(wp[BI["LeftToeBase"], :, 1], wp[BI["RightToeBase"], :, 1])
    hand_y = np.minimum(wp[BI["LeftHand"], :, 1], wp[BI["RightHand"], :, 1])
    print(f"  {label or name:42s} {n:5d}fr hipY={hip[:,1].min():.2f}..{hip[:,1].max():.2f} "
          f"headY={head_y.min():.2f}..{head_y.max():.2f} toeY={toe_y.min():+.3f}..{toe_y.max():+.2f} "
          f"handY={hand_y.min():.2f}..{hand_y.max():.2f} "
          f"spd={np.median(spd):.2f}/{spd.max():.2f} L={100*(foot&1).mean():.0f}% R={100*((foot>>1)&1).mean():.0f}%")


if __name__ == "__main__":
    print("Self-testing retarget_ext.py on 1 sample from each source:")
    s100 = glob.glob(r"d:\Dev\Test\animations_ext\100style\Neutral_FW_skeleton.glb")
    if s100: sanity_check(retarget_100style(s100[0], "100style_Neutral_FW"))
    s100c = glob.glob(r"d:\Dev\Test\animations_ext\100style\Crouched_FW_skeleton.glb")
    if s100c: sanity_check(retarget_100style(s100c[0], "100style_Crouched_FW"))
    s100j = glob.glob(r"d:\Dev\Test\animations_ext\100style\TwoFootJump_FW_skeleton.glb")
    if s100j: sanity_check(retarget_100style(s100j[0], "100style_TwoFootJump_FW"))
    cmu_f = r"d:\Dev\Test\animations_ext\cmu\106_01.bvh"
    if os.path.exists(cmu_f): sanity_check(retarget_cmu(cmu_f, "cmu_106_01"))
    cmu_cr = r"d:\Dev\Test\animations_ext\cmu\111_03.bvh"
    if os.path.exists(cmu_cr): sanity_check(retarget_cmu(cmu_cr, "cmu_111_03_crawl"))
    cmu_cu = r"d:\Dev\Test\animations_ext\cmu\136_09.bvh"
    if os.path.exists(cmu_cu): sanity_check(retarget_cmu(cmu_cu, "cmu_136_09_crouch"))
    laf_w = r"d:\Dev\Test\animations_ext\lafan1\walk1_subject1.bvh"
    if os.path.exists(laf_w): sanity_check(retarget_lafan1(laf_w, "lafan1_walk1_subject1"))
    laf_g = r"d:\Dev\Test\animations_ext\lafan1\ground1_subject1.bvh"
    if os.path.exists(laf_g): sanity_check(retarget_lafan1(laf_g, "lafan1_ground1_subject1"))
    laf_j = r"d:\Dev\Test\animations_ext\lafan1\jumps1_subject1.bvh"
    if os.path.exists(laf_j): sanity_check(retarget_lafan1(laf_j, "lafan1_jumps1_subject1"))
    b1 = r"d:\Dev\Test\animations_ext\bandai_raw\dataset\Bandai-Namco-Research-Motiondataset-1\data\dataset-1_walk_feminine_001.bvh"
    if os.path.exists(b1): sanity_check(retarget_bandai(b1, "bandai1_walk_feminine_001"))
    b2 = r"d:\Dev\Test\animations_ext\bandai_raw\dataset\Bandai-Namco-Research-Motiondataset-2\data\dataset-2_walk_feminine_001.bvh"
    if os.path.exists(b2): sanity_check(retarget_bandai(b2, "bandai2_walk_feminine_001"))
