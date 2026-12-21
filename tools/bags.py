# Takes for bags, carried in one hand and searched on the floor, on the skeleton of motion.bin. Only in this fork.
#   python -I tools/bags.py                       writes assets/humans/bags.bin
#   python -I tools/bags.py --sheet x.png "cmu:70_03" "cmu:77_08@20-200" "ual:Fixing_Kneeling" ...    draws them as stick figures
#   python -I tools/bags.py --tell "cmu:70_03" ...     in numbers: how fast, which way, where the hands are
# "cmu": the CMU Graphics Lab Motion Capture Database (free for anything), from ../animations/CMU, taken out into clips/cmu.
import os, site, sys
sys.path.append(site.getusersitepackages())
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import numpy as np
import moves as M
from moves import B, SIDE, about_x, base, calm, chain, finish, mirror, slerp
from glb import mul, turn
import retarget_ext as X

CLIPS = os.path.join(HERE, "..", "..", "treeworld-bags", "clips", "cmu")
FPS, ANKLE = 30, M.ANKLE


def cmu(n):
    nodes, ft, data = X.parse_bvh(os.path.join(CLIPS, n + ".bvh"))
    data = data[1:]  # the first picture is the modelled pose
    step = int(round(1 / FPS / ft))
    wr, wp = X.bvh_fk(nodes, data, step=step)
    id = {nd["name"]: i for i, nd in enumerate(nodes)}
    off = lambda b: nodes[id[b]]["off"]
    T = wr.shape[1]

    # a limb is modelled along its offset; ours runs along an axis
    def D(b, child=None, along=None):
        m = wr[id[b]]
        if child:
            m = m @ X.swing_mat(np.array(along, float), off(child))
        return X.mat_to_quat(m)
    G = np.zeros((T, 25, 4))
    put = lambda b, q: G.__setitem__((slice(None), B[b]), q)
    hips, s1, s3 = D("hip"), D("abdomen"), D("chest")
    put("Hips", hips); put("Spine", slerp(hips, s1, 0.6)); put("Spine1", s1); put("Spine2", slerp(s1, s3, 0.5)); put("Spine3", s3); put("Spine4", s3)
    put("Neck", D("neck")); put("Neck1", slerp(D("neck"), D("head"), 0.5)); put("Head", D("head"))
    for a, e, s in (("Left", "l", 1), ("Right", "r", -1)):
        put(a + "Shoulder", D(e + "Collar"))
        put(a + "Arm", D(e + "Shldr", e + "ForeArm", [s, 0, 0]))
        put(a + "ForeArm", D(e + "ForeArm", e + "Hand", [s, 0, 0]))
        put(a + "Hand", D(e + "Hand"))
        put(a + "UpLeg", D(e + "Thigh", e + "Shin", [0, -1, 0]))
        put(a + "Leg", D(e + "Shin", e + "Foot", [0, -1, 0]))
        put(a + "Foot", D(e + "Foot"))
        put(a + "ToeBase", D(e + "Foot"))
    for i in list(range(9)) + [B["LeftShoulder"], B["RightShoulder"]]:
        G[:, i] = mul(G[:, i], np.broadcast_to(about_x(calm[i] if i < 9 else calm[5]), (T, 4)))
    leg = np.linalg.norm(off("lShin")) + np.linalg.norm(off("lFoot"))
    k = -(base.off[B["LeftLeg"]][1] + base.off[B["LeftFoot"]][1]) / leg
    feet = np.minimum(wp[id["lFoot"]][:, 1], wp[id["rFoot"]][:, 1])
    floor = np.percentile(feet, 8)
    mid = (wp[id["lThigh"]] + wp[id["rThigh"]]) * 0.5
    mid = np.stack([mid[:, 0] * k, ANKLE + (mid[:, 1] - floor) * k, mid[:, 2] * k], 1)
    hip = mid - turn(G[:, 0], np.tile((base.off[B["LeftUpLeg"]] + base.off[B["RightUpLeg"]]) * 0.5, (T, 1)))
    w = np.exp(-0.5 * (np.arange(-9, 10) / 3.5) ** 2)
    w /= w.sum()
    soft = lambda x: np.convolve(np.pad(x, 9, mode="edge"), w, mode="valid")
    f = turn(G[:, 0], np.tile([0.0, 0, 1], (T, 1)))
    yaw = soft(np.unwrap(np.arctan2(f[:, 0], f[:, 2])))
    root = np.stack([soft(mid[:, 0]), soft(mid[:, 2])], 1)
    return finish(root, yaw, hip, G)


old = M.get


def get(what):
    src, n = what.split(":", 1)
    if src != "cmu":
        return old(what)
    cut = None
    if "@" in n:
        n, c = n.split("@")
        cut = [int(x) for x in c.split("-")]
    o = cmu(n)
    return tuple(x[cut[0]:cut[1] + 1] for x in o) if cut else o


M.get = get


def tell(n):
    root, hip, q, foot = get(n)
    _, p = chain(root, hip, q)
    v = np.linalg.norm(np.gradient(root[:, :2], axis=0), axis=1) * FPS
    c, s = np.cos(root[:, 2]), np.sin(root[:, 2])

    def local(b):
        d = p[:, B[b]] - p[:, 0]
        return np.stack([c * d[:, 0] - s * d[:, 2], p[:, B[b], 1], s * d[:, 0] + c * d[:, 2]], 1)
    L, R = local("LeftHand"), local("RightHand")
    print("%s: %d frames, %.1f s" % (n, len(q), len(q) / FPS))
    for a in range(0, len(q), 30):
        b = slice(a, a + 30)
        print("  %4d  %.2f m/s  turned %5.0f  hips %.2f  left hand %s +-%s  right %s +-%s  feet %3.0f%% %3.0f%%" % (
            a, v[b].mean(), np.degrees(root[a, 2] - root[0, 2]), p[b, 0, 1].mean(), np.round(L[b].mean(0), 2), np.round(L[b].std(0), 2), np.round(R[b].mean(0), 2), np.round(R[b].std(0), 2),
            (foot[b] & 1).mean() * 100, (foot[b] >> 1).mean() * 100))


# The root stays where it is and faces where the chest does while they are down (frames a..b): the engine then only has to say where that is
def fixed(c, a, b):
    root, hip, q, foot = c
    g, p = chain(root, hip, q)
    # (from the line of the shoulders and that of the hips: a bent chest itself points at the floor)
    x = (p[a:b, B["LeftArm"]] - p[a:b, B["RightArm"]]).mean(0) + (p[a:b, B["LeftUpLeg"]] - p[a:b, B["RightUpLeg"]]).mean(0)
    way = np.arctan2(-x[2], x[0])
    at = p[a:b, 0].mean(0)
    n = len(q)
    return finish(np.tile([[at[0], at[2]]], (n, 1)), np.full(n, way), p[:, 0], g)


# name in the engine, where from, while down
TAKES = [
    ("bag_kneel", "ual:Fixing_Kneeling", 30, 128),
    ("bag_squat", "cmu:77_06@22-96", 36, 70),
    # one hand to the floor and up again: a half squat, and all the way down for what is heavy
    ("bag_bend", "cmu:69_68@58-112", 14, 34),
    ("bag_deep", "cmu:69_70@62-120", 16, 44),
]


def write():
    import struct
    out = []
    for name, src, a, b in TAKES:
        c = fixed(get(src), a, b)
        # straight ahead at 0, in the middle of the room
        c = (c[0] - c[0][:1],) + c[1:]
        out += [(name, c), (name + "_m", mirror(c))]
    names = "\n".join("%s|%d" % (n, len(c[2])) for n, c in out).encode()
    names += b" " * (-len(names) % 4)
    with open(os.path.join(HERE, "..", "assets", "moves", "bags.bin"), "wb") as f:
        f.write(b"MOTN" + struct.pack("<4I", len(out), sum(len(c[2]) for _, c in out), 25, len(names)) + names)
        f.write(base.up.astype("<i4").tobytes() + base.off.astype("<f4").tobytes())
        for i in (0, 1):
            f.write(np.concatenate([c[i] for _, c in out]).astype("<f4").tobytes())
        f.write(np.round(np.concatenate([c[2] for _, c in out]) * 32767).astype("<i2").tobytes())
        f.write(np.concatenate([c[3] for _, c in out]).astype("u1").tobytes())
    for n, c in out:
        _, p = chain(*c[:3])
        k = len(c[2]) // 2
        print("%-12s %d frames, hips %.2f..%.2f; half way: left foot %s right foot %s shoulders %.2f hands %s %s" % (n, len(c[2]), p[:, 0, 1].min(), p[:, 0, 1].max(),
              np.round(p[k, B["LeftFoot"]], 2), np.round(p[k, B["RightFoot"]], 2), p[k, B["LeftArm"], 1], np.round(p[k, B["LeftHand"]], 2), np.round(p[k, B["RightHand"]], 2)))


if __name__ == "__main__":
    if len(sys.argv) == 1:
        write()
    elif "--sheet" in sys.argv:
        i = sys.argv.index("--sheet")
        M.sheet(sys.argv[i + 1], sys.argv[i + 2:])
    elif "--tell" in sys.argv:
        for n in sys.argv[sys.argv.index("--tell") + 1:]:
            tell(n)
