# Single moves (climbing up, sliding, rolling, crouching...) from several collections, on the skeleton of motion.bin.
#   python -I tools/moves.py                 writes assets/humans/moves.bin, which src/motion.rs reads after motion.bin
#   python -I tools/moves.py --fight         only assets/humans/fight.bin: the fighting stance (the user's three Mixamo takes)
#   python -I tools/moves.py --free-only     without what may not be sold or passed on (LAFAN1, Bandai Namco)
#   python -I tools/moves.py --sheet x.png "ual:Roll" "pack:lafan1_obstacles1_subject1@100-400" ...     draws them from the side
# Sources: "ual" Quaternius Universal Animation Library 1 and 2 (CC0); "pack" the clips of motion_superset.bin (tools/pack_superset.py):
# 100style_* CC BY 4.0 (The 100STYLE Dataset, Ian Mason), cmu_* free, lafan1_* CC BY-NC-ND 4.0 (Ubisoft), bandai* CC BY-NC 4.0.
import os, site, struct, sys
sys.path.append(site.getusersitepackages())
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import numpy as np
from glb import Glb, mul, turn

HUM = os.path.join(HERE, "..", "assets", "humans")
UAL = os.path.join(HERE, "..", "..", "animations", "quaternius")
SIDE = ["Shoulder", "Arm", "ForeArm", "Hand", "UpLeg", "Leg", "Foot", "ToeBase"]
BONES = ["Hips", "Spine", "Spine1", "Spine2", "Spine3", "Spine4", "Neck", "Neck1", "Head"] + [s + b for s in ("Left", "Right") for b in SIDE]
B = {b: i for i, b in enumerate(BONES)}
FPS, ANKLE = 30, 0.0895


def inv(q):
    return q * np.array([-1.0, -1, -1, 1])


def slerp(a, b, k):
    b = np.where((a * b).sum(-1, keepdims=True) < 0, -b, b)
    d = np.clip((a * b).sum(-1, keepdims=True), -1, 1)
    t = np.arccos(d)
    s = np.sin(t)
    o = np.where(s < 1e-4, a + (b - a) * k, (np.sin((1 - k) * t) * a + np.sin(k * t) * b) / np.maximum(s, 1e-6))
    return o / np.linalg.norm(o, axis=-1, keepdims=True)


def about_x(a):
    return np.array([np.sin(a / 2), 0, 0, np.cos(a / 2)])


class Pack:
    def __init__(self, path):
        f = open(path, "rb")
        assert f.read(4) == b"MOTN"
        nc, nf, nb, nt = struct.unpack("<4I", f.read(16))
        names = f.read(nt).decode().strip().splitlines()
        self.up = np.frombuffer(f.read(nb * 4), "<i4")
        self.off = np.frombuffer(f.read(nb * 12), "<f4").reshape(-1, 3).astype(float)
        self.root = np.frombuffer(f.read(nf * 12), "<f4").reshape(-1, 3)
        self.hip = np.frombuffer(f.read(nf * 12), "<f4").reshape(-1, 3)
        self.q = np.frombuffer(f.read(nf * nb * 8), "<i2").reshape(nf, nb, 4)
        self.foot = np.frombuffer(f.read(nf), "u1")
        self.at, at = {}, 0
        for l in names:
            n, k = l.rsplit("|", 1)
            self.at[n] = (at, int(k))
            at += int(k)

    def clip(self, n):
        a, k = self.at[n]
        return self.root[a:a + k].astype(float), self.hip[a:a + k].astype(float), self.q[a:a + k] / 32767.0, self.foot[a:a + k]


base = Pack(os.path.join(HUM, "motion.bin"))


# turns in the room and places of all joints
def chain(root, hip, q):
    g, p = [None] * 25, [None] * 25
    r = np.zeros((len(q), 4))
    r[:, 1], r[:, 3] = np.sin(root[:, 2] / 2), np.cos(root[:, 2] / 2)
    for i in range(25):
        u = base.up[i]
        if u < 0:
            g[i], p[i] = mul(r, q[:, i]), np.stack([root[:, 0], 0 * root[:, 0], root[:, 1]], 1) + turn(r, hip)
        else:
            g[i], p[i] = mul(g[u], q[:, i]), p[u] + turn(g[u], np.tile(base.off[i], (len(q), 1)))
    return np.stack(g, 1), np.stack(p, 1)


# how far each bone leans forward when the recorded person just stands: the engine takes that off again
def leaning():
    idle = next(n for n in ("Idle_Loop", "MOB1_Stand_Relaxed_Idle") if n in base.at)  # (the one the engine measures it by)
    g, _ = chain(*[x[::5] for x in base.clip(idle)[:3]])
    y = turn(g, np.broadcast_to([0.0, 1, 0], g.shape[:2] + (3,)))
    return np.arctan2(y[..., 2], y[..., 1]).mean(0)


calm = leaning()
glbs = {}


def ual(n):
    for d, f in (("ual1", "UAL1_Standard_RM.glb"), ("ual2", "UAL2_Standard_RM.glb")):
        if d not in glbs:
            glbs[d] = Glb(os.path.join(UAL, d, f))
        s = glbs[d]
        k = next((i for i, c in enumerate(s.clips()) if c[0] == n), None)
        if k is not None:
            break
    else:
        raise SystemExit("no clip " + n)
    id = {s.name[i]: i for i in s.g["skins"][0]["joints"]}
    t = np.arange(int(round(s.clips()[k][1] * FPS)) + 1) / FPS
    r = s.room(s.play(k, t))
    z = s.room(s.play(next(i for i, c in enumerate(s.clips()) if c[0] == "A_TPose"), np.zeros(1)))
    D = lambda b: mul(r[id[b]][0], inv(z[id[b]][0]))  # turned how far from standing with the arms out
    P = lambda b: r[id[b]][1]
    G = np.zeros((len(t), 25, 4))
    hips, s1, s2, s3 = D("pelvis"), D("spine_01"), D("spine_02"), D("spine_03")
    put = lambda b, q: G.__setitem__((slice(None), B[b]), q)
    put("Hips", hips); put("Spine", slerp(hips, s1, 0.6)); put("Spine1", s1); put("Spine2", slerp(s1, s2, 0.6)); put("Spine3", slerp(s2, s3, 0.4)); put("Spine4", s3)
    put("Neck", D("neck_01")); put("Neck1", slerp(D("neck_01"), D("Head"), 0.5)); put("Head", D("Head"))
    for a, e in (("Left", "_l"), ("Right", "_r")):
        for b, o in zip(SIDE, ("clavicle", "upperarm", "lowerarm", "hand", "thigh", "calf", "foot", "ball")):
            put(a + b, D(o + e))
    for i in list(range(9)) + [B["LeftShoulder"], B["RightShoulder"]]:
        G[:, i] = mul(G[:, i], np.broadcast_to(about_x(calm[i] if i < 9 else calm[5]), (len(t), 4)))
    # as large as the recorded person
    leg = lambda p: np.linalg.norm(p[0] - p[1]) + np.linalg.norm(p[1] - p[2])
    T = lambda b: z[id[b]][1][0]
    k = -(base.off[B["LeftLeg"]][1] + base.off[B["LeftFoot"]][1]) / leg([T("thigh_l"), T("calf_l"), T("foot_l")])
    mid = (P("thigh_l") + P("thigh_r")) * 0.5
    mid = np.stack([mid[:, 0] * k, ANKLE + (mid[:, 1] - T("foot_l")[1]) * k, mid[:, 2] * k], 1)
    hip = mid - turn(G[:, 0], np.tile((base.off[B["LeftUpLeg"]] + base.off[B["RightUpLeg"]]) * 0.5, (len(t), 1)))
    root = P("root") * k
    way = turn(D("root"), np.tile([0.0, 0, 1], (len(t), 1)))
    yaw = np.unwrap(np.arctan2(way[:, 0], way[:, 2]))
    return finish(root[:, [0, 2]], yaw, hip, G)


# A take on the Mixamo skeleton (../animations/*.fbx, "mixamorig:" bones, centimetres): as `ual`, every bone by how far it is turned
# from standing with the arms out, which in these files is all turns at nought. The root stays where the take begins and does not turn.
def mix(n):
    import fbx
    from motion import quat
    s = fbx.Scene(os.path.join(HERE, "..", "..", "animations", n + ".fbx"))
    lo, hi, _ = s.span()
    t = lo + np.arange(int(round((hi - lo) / fbx.TICKS * FPS)) + 1) * fbx.TICKS / FPS
    ids = {v.split(":")[-1]: k for k, v in s.name.items()}
    R, P, Z, ZP = {}, {}, {}, {}
    par = {a: b for kind, a, b, _ in s.links if kind == b"OO" and a in s.models and b in s.models}  # (a bone hangs on its skin too)

    def at(b):
        if b in R:
            return
        m = ids[b]
        pr = fbx.props(s.models[m])
        v = lambda k: np.array([float(x) for x in pr[k][:3]]) if k in pr else np.zeros(3)
        lr, lp = s.local(m, t)
        zr = fbx.euler(v("PreRotation")) @ fbx.euler(v("PostRotation")).T
        zp = v("Lcl Translation")
        up = s.name.get(par.get(m), "").split(":")[-1]
        if up in ids and "Hips" in ids and (b != "Hips"):
            at(up)
            R[b], P[b] = R[up] @ lr, P[up] + np.einsum("nij,nj->ni", R[up], lp)
            Z[b], ZP[b] = Z[up] @ zr, ZP[up] + Z[up] @ zp
        else:
            R[b], P[b], Z[b], ZP[b] = lr, lp, zr, zp * [0, 1, 0]
    for b in ("Hips", "Spine", "Spine1", "Spine2", "Neck", "Head") + tuple(a + x for a in ("Left", "Right") for x in SIDE):
        at(b)
    D = lambda b: quat(R[b] @ Z[b].T)
    G = np.zeros((len(t), 25, 4))
    hips, s1, s2, s3 = D("Hips"), D("Spine"), D("Spine1"), D("Spine2")
    put = lambda b, q: G.__setitem__((slice(None), B[b]), q)
    put("Hips", hips); put("Spine", slerp(hips, s1, 0.6)); put("Spine1", s1); put("Spine2", slerp(s1, s2, 0.6)); put("Spine3", slerp(s2, s3, 0.4)); put("Spine4", s3)
    put("Neck", D("Neck")); put("Neck1", slerp(D("Neck"), D("Head"), 0.5)); put("Head", D("Head"))
    for a in ("Left", "Right"):
        for b in SIDE:
            put(a + b, D(a + b))
    for i in list(range(9)) + [B["LeftShoulder"], B["RightShoulder"]]:
        G[:, i] = mul(G[:, i], np.broadcast_to(about_x(calm[i] if i < 9 else calm[5]), (len(t), 4)))
    leg = lambda p: np.linalg.norm(p[0] - p[1]) + np.linalg.norm(p[1] - p[2])
    k = -(base.off[B["LeftLeg"]][1] + base.off[B["LeftFoot"]][1]) / leg([ZP["LeftUpLeg"], ZP["LeftLeg"], ZP["LeftFoot"]])
    mid = (P["LeftUpLeg"] + P["RightUpLeg"]) * 0.5
    floor = min(P["LeftFoot"][:, 1].min(), P["RightFoot"][:, 1].min(), P["LeftHand"][:, 1].min(), P["Hips"][:, 1].min() - 8.0)
    mid = np.stack([mid[:, 0] * k, ANKLE * 0.6 + (mid[:, 1] - floor) * k, mid[:, 2] * k], 1)
    hip = mid - turn(G[:, 0], np.tile((base.off[B["LeftUpLeg"]] + base.off[B["RightUpLeg"]]) * 0.5, (len(t), 1)))
    root = np.tile(mid[:1, [0, 2]], (len(t), 1))
    return finish(root, np.zeros(len(t)), hip, G)


# from turns and places in the room to what the file holds
def finish(root, yaw, hip, G):
    r = np.zeros((len(G), 4))
    r[:, 1], r[:, 3] = np.sin(yaw / 2), np.cos(yaw / 2)
    q = np.zeros_like(G)
    for i in range(25):
        u = base.up[i]
        q[:, i] = mul(inv(r if u < 0 else G[:, u]), G[:, i])
        for f in range(1, len(q)):
            if q[f, i] @ q[f - 1, i] < 0:
                q[f, i] *= -1
    h = turn(inv(r), hip - np.stack([root[:, 0], 0 * yaw, root[:, 1]], 1))
    z = np.concatenate([root, yaw[:, None]], 1)
    _, p = chain(z, h, q)
    way = np.linalg.norm(np.gradient(root, axis=0), axis=1) * FPS
    foot = np.zeros(len(q), int)
    for s, b in enumerate(("LeftToeBase", "RightToeBase")):
        x = p[:, B[b]]
        v = np.linalg.norm(np.gradient(x, axis=0), axis=1) * FPS
        foot |= ((v < 0.30 + 0.12 * way) & (x[:, 1] < 0.06)).astype(int) << s
    return z, h, q, foot.astype("u1")


pack = None


def get(what):
    global pack
    src, n = what.split(":", 1)
    cut = None
    if "@" in n:
        n, c = n.split("@")
        cut = [int(x) for x in c.split("-")]
    if src == "ual":
        o = ual(n)
    elif src == "mix":
        o = mix(n)
    else:
        if pack is None:
            pack = Pack(os.path.join(HUM, "motion_superset.bin"))
        o = pack.clip(n)
    if cut:
        o = tuple(x[cut[0]:cut[1] + 1] for x in o)
    return o


def sheet(out, names, many=14):
    from PIL import Image, ImageDraw
    W, H, px = 150, 190, 78
    im = Image.new("RGB", (W * many, (H + 14) * len(names)), (24, 26, 30))
    d = ImageDraw.Draw(im)
    for row, n in enumerate(names):
        root, hip, q, foot = get(n)
        _, p = chain(root, hip, q)
        y0 = row * (H + 14)
        d.text((4, y0 + 1), "%s   %d frames, every %.0f; %.1f m on, hips %.2f..%.2f" % (n, len(q), len(q) / many, np.linalg.norm(root[-1, :2] - root[0, :2]), p[:, 0, 1].min(), p[:, 0, 1].max()), fill=(230, 230, 230))
        go = root[-1, :2] - root[0, :2]
        a = np.arctan2(go[0], go[1]) if np.linalg.norm(go) > 0.5 else root[0, 2]
        for c in range(many):
            f = int(round(c * (len(q) - 1) / (many - 1)))
            x = p[f] - [root[f, 0], 0, root[f, 1]]
            u = np.sin(a) * x[:, 0] + np.cos(a) * x[:, 2]  # seen from their right... ahead is to the right
            P = [(c * W + W / 2 + u[i] * px, y0 + H - 4 - x[i, 1] * px) for i in range(25)]
            d.line([(c * W, y0 + H - 4), (c * W + W - 3, y0 + H - 4)], fill=(80, 80, 80))
            for i in range(1, 25):
                d.line([P[base.up[i]], P[i]], fill=(240, 170, 70) if i in range(9, 17) else (90, 170, 240) if i > 16 else (220, 220, 220), width=3)
            d.ellipse([P[8][0] - 5, P[8][1] - 11, P[8][0] + 5, P[8][1] - 1], outline=(220, 220, 220), width=2)
            d.text((c * W + 4, y0 + 14), str(f), fill=(130, 130, 130))
            for s in (0, 1):
                if foot[f] >> s & 1:
                    i = B[("LeftToeBase", "RightToeBase")[s]]
                    d.ellipse([P[i][0] - 3, P[i][1] - 3, P[i][0] + 3, P[i][1] + 3], fill=(90, 230, 90))
    im.save(out)


# the other way round, left for right
def mirror(c):
    root, hip, q, foot = c
    swap = list(range(9)) + list(range(17, 25)) + list(range(9, 17))
    return root * [-1, 1, -1], hip * [-1, 1, 1], q[:, swap] * [1, -1, -1, 1], (foot >> 1 | (foot & 1) << 1).astype("u1")


# a loop played several times on end
def again(c, n):
    root, hip, q, foot = c
    k = len(q) - 1
    go = root[-1] - root[0]
    return (np.concatenate([root[:k] + go * i for i in range(n)] + [root[-1:] + go * (n - 1)]),) + tuple(np.concatenate([x[:k]] * n + [x[-1:]]) for x in (hip, q, foot))


# Laid out for the engine: the way is straight ahead (z), the root is under the hips and does not turn, and z is 0 at the edge of what is
# climbed (edge: metres from where the take begins; 0 for a jump). The engine then only has to say where the edge is and which way it faces.
def reroot(c, edge):
    root, hip, q, foot = c
    g, p = chain(root, hip, q)
    go = root[-1, :2] - root[0, :2]
    a = np.arctan2(go[0], go[1]) if np.linalg.norm(go) > 0.5 else root[0, 2]
    back = np.broadcast_to([0.0, -np.sin(a / 2), 0, np.cos(a / 2)], (len(q), 4))
    hips = turn(back, p[:, 0] - [root[0, 0], 0, root[0, 1]])
    G = np.stack([mul(back, g[:, i]) for i in range(25)], 1)
    w = np.exp(-0.5 * (np.arange(-7, 8) / 2.5) ** 2)
    s = np.convolve(np.pad(hips[:, 2], 7, mode="edge"), w / w.sum(), mode="valid") - edge
    hips[:, 2] -= edge
    return finish(np.stack([0 * s, s], 1), 0 * s, hips, G)


O = "pack:lafan1_obstacle_obstacles"
# name in the engine, where from, how often on end, also mirrored. "crouch_" is searched like walking, "move_" is played as it is
MOVES = [
    ("move_slide_in", "ual:Slide_Start", 1, False),
    ("move_slide", "ual:Slide_Loop", 1, False),
    ("move_slide_out", "ual:Slide_Exit", 1, False),
    ("move_roll", "ual:Roll", 1, False),
    ("move_up", "ual:ClimbUp_1m", 1, False),
    # a jump from a stand and one at a run (CMU, free for anything); up a step and onto a ledge as high as the hips (LAFAN1: not for anything sold)
    ("move_jump", "pack:cmu_jump_16_03@25-90", 1, False, 0.0),
    ("move_leap", "pack:cmu_jump_127_25@3-57", 1, True, 0.0),
    ("move_step", O + "1_subject1@1675-1745", 1, False, 1.02),
    ("move_mantle", O + "1_subject1@865-945", 1, False, 1.90),
    # up from the floor (the user's two Mixamo takes): from sitting with the legs out; from crouched over the hands
    ("move_getup_sit", "mix:Standing Up (1)@0-115", 1, False),
    ("move_getup_hands", "mix:Standing Up@0-50", 1, False),
    ("crouch_idle", "ual:Crouch_Idle_Loop", 3, True),
    ("crouch_walk", "ual:Crouch_Fwd_Loop", 4, True),
    ("crouch_a", O + "4_subject4@504-697", 1, True),
    ("crouch_b", O + "6_subject5@762-842", 1, True),
    ("crouch_c", O + "6_subject5@1252-1313", 1, True),
    ("crouch_d", O + "6_subject5@2693-2755", 1, True),
    ("crouch_e", O + "6_subject5@2584-2634", 1, True),
    ("crouch_f", O + "5_subject4@1221-1288", 1, True),
]


# the fighting stance: hands up, bouncing on and on, hands down. The engine shows only what is above the waist
FIGHT = [
    ("move_fight_up", "mix:FightUnarmed/Action Idle To Fight Idle", 1, False),
    ("move_fight", "mix:FightUnarmed/Bouncing Fight Idle", 1, False),
    ("move_fight_down", "mix:FightUnarmed/Fight Idle To Standing Idle", 1, False),
]


def write(moves=MOVES, file="moves.bin"):
    out = []
    for name, src, n, two, *edge in moves:
        if "--free-only" in sys.argv and any(w in src for w in ("lafan1", "bandai")):
            continue
        c = get(src)
        if edge:
            c = reroot(c, edge[0])
        if n > 1:
            c = again(c, n)
        out.append((name, c))
        if two:
            out.append((name + "_m", mirror(c)))
    names = "\n".join("%s|%d" % (n, len(c[2])) for n, c in out).encode()
    names += b" " * (-len(names) % 4)
    frames = sum(len(c[2]) for _, c in out)
    path = os.path.join(HUM, file)
    with open(path, "wb") as f:
        f.write(b"MOTN" + struct.pack("<4I", len(out), frames, 25, len(names)) + names)
        f.write(base.up.astype("<i4").tobytes() + base.off.astype("<f4").tobytes())
        for i in (0, 1):
            f.write(np.concatenate([c[i] for _, c in out]).astype("<f4").tobytes())
        f.write(np.round(np.concatenate([c[2] for _, c in out]) * 32767).astype("<i2").tobytes())
        f.write(np.concatenate([c[3] for _, c in out]).astype("u1").tobytes())
    print("%d moves, %.0f s, %.2f MB" % (len(out), frames / FPS, os.path.getsize(path) / 1e6))
    for n, c in out:
        v = np.linalg.norm(np.diff(c[0][:, :2], axis=0), axis=1) * FPS
        print("  %-16s %4d frames, hips %.2f..%.2f, %.1f m/s, feet down %2.0f%% %2.0f%%" % (n, len(c[2]), c[1][:, 1].min(), c[1][:, 1].max(), v.mean(), (c[3] & 1).mean() * 100, (c[3] >> 1).mean() * 100))


if __name__ == "__main__":
    if "--sheet" in sys.argv:
        i = sys.argv.index("--sheet")
        sheet(sys.argv[i + 1], sys.argv[i + 2:])
    elif "--fight" in sys.argv:
        write(FIGHT, "fight.bin")
    else:
        write()
