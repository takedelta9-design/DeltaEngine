# Packs the recorded movements (../animations/**/*.fbx) into assets/humans/motion.bin for src/motion.rs:  python -I tools/motion.py
# For every frame (30 a second): where the root is on the ground and which way it faces, the hips against the root, the turn of 25 bones
# against their parents, and which foot stands on the floor. Fingers do not move in these recordings and are left out. Metres, Y up, facing +Z.
# The game now takes its motion.bin from tools/bake_mobility_pro.py and reads no recorded movement from a file without those clips (MOB1_*),
# so this program stops rather than write over such a file.
import glob, os, site, struct, sys
from multiprocessing import Pool

sys.path.append(site.getusersitepackages())
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import numpy as np
import fbx

SRC = os.path.join(HERE, "..", "..", "animations")
OUT = os.path.join(HERE, "..", "assets", "humans", "motion.bin")
SIDE = ["Shoulder", "Arm", "ForeArm", "Hand", "UpLeg", "Leg", "Foot", "ToeBase"]
BONES = ["Hips", "Spine", "Spine1", "Spine2", "Spine3", "Spine4", "Neck", "Neck1", "Head"] + [s + b for s in ("Left", "Right") for b in SIDE]
FPS = 30


def quat(m):
    # matrices to x y z w, the largest part first so nothing is divided by a small number
    t = np.stack([1 + m[:, 0, 0] - m[:, 1, 1] - m[:, 2, 2], 1 - m[:, 0, 0] + m[:, 1, 1] - m[:, 2, 2], 1 - m[:, 0, 0] - m[:, 1, 1] + m[:, 2, 2], 1 + m[:, 0, 0] + m[:, 1, 1] + m[:, 2, 2]], 1)
    a, b, c = m[:, 2, 1] - m[:, 1, 2], m[:, 0, 2] - m[:, 2, 0], m[:, 1, 0] - m[:, 0, 1]
    d, e, f = m[:, 0, 1] + m[:, 1, 0], m[:, 0, 2] + m[:, 2, 0], m[:, 1, 2] + m[:, 2, 1]
    q = np.stack([np.stack([t[:, 0], d, e, a], 1), np.stack([d, t[:, 1], f, b], 1), np.stack([e, f, t[:, 2], c], 1), np.stack([a, b, c, t[:, 3]], 1)], 1)
    o = q[np.arange(len(m)), t.argmax(1)]
    o /= np.linalg.norm(o, axis=1, keepdims=True)
    for i in range(1, len(o)):  # no sudden change of sign
        if o[i] @ o[i - 1] < 0:
            o[i] = -o[i]
    return o


def one(path):
    s = fbx.Scene(path)
    lo, hi, _ = s.span()
    n = int(round((hi - lo) / fbx.TICKS * FPS)) + 1
    t = lo + np.arange(n) * fbx.TICKS / FPS
    ids = {v: k for k, v in s.name.items()}
    r, p = s.local(ids["Root"], t)
    yaw = np.unwrap(np.arctan2(r[:, 0, 2], r[:, 2, 2]))
    root = np.stack([p[:, 0] / 100, p[:, 2] / 100, yaw], 1)
    q, at, rest = [], {"Root": (r, p)}, {}
    for b in BONES:
        lr, lp = s.local(ids[b], t)
        if b == "Hips":
            hip = lp / 100
        up = s.name[s.par[ids[b]]]
        at[b] = (at[up][0] @ lr, at[up][1] + np.einsum("nij,nj->ni", at[up][0], lp))
        rest[b] = (up, lp[0] / 100)
        q.append(quat(lr))
    foot = []
    for b in ("LeftToeBase", "RightToeBase"):
        x = at[b][1] / 100
        v = np.linalg.norm(np.gradient(x, axis=0), axis=1) * FPS
        way = np.linalg.norm(np.gradient(root[:, :2], axis=0), axis=1) * FPS
        down = (v < 0.30 + 0.12 * way) & (x[:, 1] < 0.045)
        w = np.lib.stride_tricks.sliding_window_view(np.pad(down.astype(int), 2, "edge"), 5).sum(1)
        foot.append(w >= 3)
    return os.path.basename(path)[:-4], root, hip, np.stack(q, 1), foot[0] * 1 + foot[1] * 2, rest


# whether the file there holds the Mobility clips, by the list of names at its start
def holds_mobility(path):
    if not os.path.exists(path):
        return False
    with open(path, "rb") as f:
        head = f.read(20)
        return head[:4] == b"MOTN" and b"MOB1_Stand_Relaxed_Idle|" in f.read(struct.unpack("<I", head[16:20])[0])


if __name__ == "__main__":
    if holds_mobility(OUT):
        sys.exit("%s holds the clips of tools/bake_mobility_pro.py, which the game needs: nothing written. Move it away first to pack the old set." % os.path.normpath(OUT))
    files = sorted(glob.glob(os.path.join(SRC, "**", "*.fbx"), recursive=True))
    with Pool(min(8, os.cpu_count() // 2)) as pool:
        clips = pool.map(one, files, chunksize=2)
    rest = clips[0][5]
    for c in clips:
        for b in BONES[1:]:
            assert np.abs(rest[b][1] - c[5][b][1]).max() < 1e-3, "%s: another skeleton (%s)" % (c[0], b)
    names = "\n".join("%s|%d" % (c[0], len(c[1])) for c in clips).encode()
    names += b" " * (-len(names) % 4)
    # the skeleton: parent, and where each joint is against it
    up = [BONES.index(rest[b][0]) if rest[b][0] in BONES else -1 for b in BONES]
    frames = sum(len(c[1]) for c in clips)
    with open(OUT, "wb") as f:
        f.write(b"MOTN" + struct.pack("<4I", len(clips), frames, len(BONES), len(names)) + names)
        f.write(np.array(up, "<i4").tobytes())
        f.write(np.array([rest[b][1] for b in BONES], "<f4").tobytes())
        f.write(np.concatenate([c[1] for c in clips]).astype("<f4").tobytes())
        f.write(np.concatenate([c[2] for c in clips]).astype("<f4").tobytes())
        f.write(np.round(np.concatenate([c[3] for c in clips]) * 32767).astype("<i2").tobytes())
        f.write(np.concatenate([c[4] for c in clips]).astype("u1").tobytes())
    foot = np.concatenate([c[4] for c in clips])
    print("%d clips, %d frames (%.0f min), %.1f MB; left foot down %.0f%%, right %.0f%%, both up %.0f%%" % (len(clips), frames, frames / FPS / 60, os.path.getsize(OUT) / 1e6, (foot & 1).mean() * 100, (foot >> 1).mean() * 100, (foot == 0).mean() * 100))
    for n in ("Walk_Fwd_Loop", "Run_Fwd_Loop", "Sprint_Fwd_Loop", "Idle_Loop"):
        c = next(c for c in clips if c[0] == n)[4]
        print("  %-16s left down %.0f%%, right %.0f%%, steps %d" % (n, (c & 1).mean() * 100, (c >> 1).mean() * 100, (np.diff(c & 1) == 1).sum()))
