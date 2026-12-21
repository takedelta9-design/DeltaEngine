# The face of real people: ICT-FaceKit (MIT, USC Institute for Creative Technologies), the mean and the main differences of Light Stage scans.
# Our average young adult's face is laid onto the scans' mean: first 23 landmarks, then every point. Writes ../humans_src/ict/ours.npz.
# Run: python -I tools/humans_ict.py   (needs ICT-FaceKit-master in ../humans_src/ict), then tools/humans_pack.py
import json, os, site, struct, sys

sys.path.append(site.getusersitepackages())
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.normpath(os.path.join(HERE, "..", "..", "humans_src"))
ICT = os.path.join(SRC, "ict/ICT-FaceKit-master/FaceXModel")
MODES = 30
b = open(os.path.join(HERE, "..", "assets/humans/body.bin"), "rb").read()
S = {}
for i in range(struct.unpack("<I", b[4:8])[0]):
    o = 8 + i * 32
    a, l = struct.unpack("<2I", b[o + 24 : o + 32])
    S[b[o : o + 24].rstrip(b"\0").decode()] = b[a : a + l]
P = np.frombuffer(S["pos"], "<f4").reshape(-1, 3).astype(np.float64)
Q = np.frombuffer(S["face"], "<u4").reshape(-1, 4).astype(np.int64)
NB = int(Q.max()) + 1
tab = np.frombuffer(S["tgt_tab"], "<u4").reshape(-1, 3)
idx, td = np.frombuffer(S["tgt_idx"], "<u2"), np.frombuffer(S["tgt_d"], "<i2").reshape(-1, 3)
names = {n: i for i, n in enumerate(S["tgt_names"].decode().split("\n"))}


def add(p, n, w):
    if n in names:
        a, k, s = tab[names[n]]
        p[idx[a : a + k]] += td[a : a + k] * (np.array([s], "<u4").view("<f4")[0] * w)


A = P.copy()  # the average: half woman, half man, of all origins
for g in ("female", "male"):
    for r in ("african", "asian", "caucasian"):
        add(A, "%s-%s-young" % (r, g), 1 / 6)
    add(A, "universal-%s-young-averagemuscle-averageweight" % g, 0.5)


def read(f):
    v, t = [], []
    for l in open(os.path.join(ICT, f)):
        if l.startswith("v "):
            v.append([float(x) for x in l.split()[1:4]])
        elif l.startswith("f "):
            c = [int(x.split("/")[0]) - 1 for x in l.split()[1:]]
            t += [[c[0], c[i], c[i + 1]] for i in range(1, len(c) - 1)]
    return np.array(v), np.array(t)


M, T = read("generic_neutral_mesh.obj")
T = T[(T < 11248).all(1)]  # face, head and neck
lm = json.load(open(os.path.join(ICT, "vertex_indices.json")))["idx_to_landmark_verts"]
mirror = lambda i: int(((P[:NB] - P[i] * [-1, 1, 1]) ** 2).sum(1).argmin())
m2 = lambda *k: np.mean([M[lm[i]] for i in k], 0)
pairs = [(297, m2(30)), (5072, m2(33)), (362, m2(51)), (474, m2(62)), (493, m2(66)), (492, m2(57)), (5296, m2(8)), (132, m2(27))]
for i, r, l in ((6785, (43, 44), (37, 38)), (6828, (46, 47), (40, 41)), (6853, (42,), (39,)), (6805, (45,), (36,)), (7248, (54,), (48,)), (7002, (24,), (19,))):
    s = 1 if P[i, 0] > 0 else -1
    pairs += [(i, m2(*r)), (mirror(i), m2(*l))]
mine = np.array([A[i] for i, _ in pairs])
goal = np.array([g for _, g in pairs])
# the scans brought to our size and place
ca, cg = mine.mean(0), goal.mean(0)
u, s, vt = np.linalg.svd((goal - cg).T @ (mine - ca))
R = (u @ np.diag([1, 1, np.sign(np.linalg.det(u @ vt))]) @ vt).T
k = (s * [1, 1, np.sign(np.linalg.det(u @ vt))]).sum() / ((goal - cg) ** 2).sum()
put = lambda v: (v - cg) @ R.T * k + ca
Y = put(M)
goal = put(goal)
print("one unit of the scans is %.2f mm of ours; landmarks off by %.1f mm before the warp" % (k * 1000, np.linalg.norm(goal - mine, axis=1).mean() * 1000))

ss = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))
W = ss(0.030, 0.085, P[:, 2]) * ss(0.598, 0.622, P[:, 1]) * ss(0.845, 0.800, P[:, 1])  # the face; ears, skull and neck keep their own shape
# a smooth warp through the landmarks
dist = lambda a, b: np.linalg.norm(a[:, None] - b[None], axis=-1)
n = len(mine)
H = np.hstack([np.ones((n, 1)), mine])
K = np.block([[dist(mine, mine) + np.eye(n) * 1e-4, H], [H.T, np.zeros((4, 4))]])
c = np.linalg.solve(K, np.vstack([goal - mine, np.zeros((4, 3))]))
warp = lambda p: dist(p, mine) @ c[:n] + np.hstack([np.ones((len(p), 1)), p]) @ c[n:]
X = A[:NB] + warp(A[:NB]) * W[:NB, None]

use = np.nonzero(W[:NB] > 0.01)[0]
E = np.concatenate([Q[:, [0, 1]], Q[:, [1, 2]], Q[:, [2, 3]], Q[:, [3, 0]]])
E = np.unique(np.concatenate([E, E[:, ::-1]]), axis=0)
deg = np.maximum(np.bincount(E[:, 0], minlength=NB), 1)[:, None]
around = lambda a: np.stack([np.bincount(E[:, 0], a[E[:, 1], i], NB) for i in range(a.shape[1])], 1) / deg


def normals(p):
    n = np.zeros_like(p)
    c = np.cross(p[Q[:, 2]] - p[Q[:, 0]], p[Q[:, 3]] - p[Q[:, 1]])
    for i in range(4):
        for x in range(3):
            n[:, x] += np.bincount(Q[:, i], c[:, x], len(p))
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)


NT = np.cross(Y[T[:, 1]] - Y[T[:, 0]], Y[T[:, 2]] - Y[T[:, 0]])
NT /= np.maximum(np.linalg.norm(NT, axis=1, keepdims=True), 1e-12)
near = Y[T].mean(1)
T, NT = T[near[:, 2] > 0.0], NT[near[:, 2] > 0.0]
CT = Y[T].mean(1)
if (normals(X)[use] * NT[[((CT - X[i]) ** 2).sum(1).argmin() for i in use]]).sum(1).mean() < 0:
    NT = -NT


def nearest(p, n):
    ti, bc, d0, ok = np.zeros(NB, np.int64), np.zeros((NB, 3)), np.full(NB, 9.0), np.zeros(NB)
    for s in range(0, len(use), 256):
        e = use[s : s + 256]
        d = ((p[e, None] - CT[None]) ** 2).sum(-1) + 0.0004 * (1 - np.clip(n[e] @ NT.T, -1, 1))
        c = np.argpartition(d, 12, axis=1)[:, :12]
        t3 = Y[T[c]]
        ab, ac, ap = t3[:, :, 1] - t3[:, :, 0], t3[:, :, 2] - t3[:, :, 0], p[e, None] - t3[:, :, 0]
        d1, d2, d3, d4, d5 = (ab * ab).sum(-1), (ab * ac).sum(-1), (ac * ac).sum(-1), (ap * ab).sum(-1), (ap * ac).sum(-1)
        den = np.maximum(d1 * d3 - d2 * d2, 1e-18)
        y, z = (d3 * d4 - d2 * d5) / den, (d1 * d5 - d2 * d4) / den
        w = np.clip(np.stack([1 - y - z, y, z], -1), 0, None)
        w /= w.sum(-1, keepdims=True)
        x = (t3 * w[..., None]).sum(2)
        f = (n[e, None] * NT[c]).sum(-1)
        r = np.linalg.norm(x - p[e, None], axis=-1)
        i = np.argmin(r + 0.01 * (1 - f), axis=1)
        j = np.arange(len(i))
        ti[e], bc[e], d0[e], ok[e] = c[j, i], w[j, i], r[j, i], f[j, i]
    return ti, bc, d0, ok


# inside the mouth, the nostrils and the eye sockets: looking straight out, the skin sees itself close by. Nothing in the scans belongs there
tri = np.concatenate([Q[:, [0, 1, 2]], Q[:, [0, 2, 3]]])
tri = tri[(W[tri] > 0).any(1)]
n0 = normals(A[:NB])
if (n0[297] * [0, 0, 1]).sum() < 0:
    n0 = -n0
a0, e1, e2 = A[tri[:, 0]], A[tri[:, 1]] - A[tri[:, 0]], A[tri[:, 2]] - A[tri[:, 0]]
inside = np.zeros(NB, bool)
for i in use:
    o, g_ = A[i] + n0[i] * 0.0004, n0[i]
    h = np.cross(g_, e2)
    det = (e1 * h).sum(1)
    det = np.where(np.abs(det) < 1e-14, 1e-14, det)
    s_ = o - a0
    u_ = (s_ * h).sum(1) / det
    q_ = np.cross(s_, e1)
    v_ = (q_ @ g_) / det
    t_ = (e2 * q_).sum(1) / det
    inside[i] = ((u_ >= 0) & (v_ >= 0) & (u_ + v_ <= 1) & (t_ > 0) & (t_ < 0.05) & ~(tri == i).any(1)).any()
print("hidden surfaces: %d points" % inside.sum())
for step, (rounds, reach) in enumerate([(60, 0.015), (40, 0.012), (25, 0.010), (16, 0.008), (10, 0.006), (6, 0.005), (4, 0.004), (3, 0.004)]):
    ti, bc, d0, ok = nearest(X, normals(X))
    want = (Y[T[ti]] * bc[..., None]).sum(1) - X
    good = ((ok > 0.6) & (d0 < reach) & ~inside).astype(float)[:, None]
    a, w = want * good, good.copy()
    for _ in range(rounds):
        a, w = 0.5 * a + 0.5 * around(a), 0.5 * w + 0.5 * around(w)
    X += a / np.maximum(w, 1e-3) * np.minimum(w * 8, 1) * W[:NB, None]
    f = use[(W[use] > 0.9) & ~inside[use]]
    print("fit %d: middle %.2f mm, worst tenth %.2f mm, same way %.0f%%" % (step, np.median(d0[f]) * 1000, np.quantile(d0[f], 0.9) * 1000, (ok[f] > 0.6).mean() * 100))
ti, bc, d0, ok = nearest(X, normals(X))
good = (ok > 0.6) & (d0 < 0.002) & ~inside


def fill(d, smooth):
    d, w = d * good[:, None], good.astype(float)[:, None]
    a, f = d.copy(), w.copy()
    for _ in range(40):
        a, f = 0.5 * a + 0.5 * around(a), 0.5 * f + 0.5 * around(f)
    d = np.where(good[:, None], d, a / np.maximum(f, 1e-6))
    for _ in range(smooth):
        d = 0.5 * d + 0.5 * around(d)
    return d


# the rest: hair roots, lashes and joints follow the skin near them; eyeballs move and grow as balls
helper, g = {}, None
for l in open(os.path.join(SRC, "mpfb/src/mpfb/data/3dobjs/base.obj"), encoding="utf8", errors="replace"):
    if l.startswith("g "):
        g = l.split()[1]
    elif l.startswith("f ") and g != "body":
        helper.setdefault(g, set()).update(int(x.split("/")[0]) - 1 for x in l.split()[1:])
rest = np.arange(NB, len(P))
hi, hw = np.zeros((len(rest), 12), np.int64), np.zeros((len(rest), 12))
for s in range(0, len(rest), 256):
    d = ((A[rest[s : s + 256], None] - A[None, :NB]) ** 2).sum(-1)
    i = np.argpartition(d, 12, axis=1)[:, :12]
    hi[s : s + 256], hw[s : s + 256] = i, 1 / (np.take_along_axis(d, i, 1) + 2e-6)
hw /= hw.sum(1, keepdims=True)


def ball(v):  # the sphere through these points
    r = np.linalg.lstsq(np.hstack([2 * v, np.ones((len(v), 1))]), (v**2).sum(1), rcond=None)[0]
    return r[:3], float(np.sqrt(r[3] + (r[:3] ** 2).sum()))


eyes = []
for e, (a, z) in (("l", (21451, 22221)), ("r", (23021, 23791))):
    v = sorted(helper["helper-%s-eye" % e])
    c0, r0 = ball(A[v])
    if (put(M[a:z]).mean(0)[0] > 0) != (c0[0] > 0):
        a, z = (23021, 23791) if a == 21451 else (21451, 22221)
    c1, r1 = ball(put(M[a:z]))
    print("eye: middle moves %s mm, radius %.1f -> %.1f mm" % ((1000 * (c1 - c0)).round(1), r0 * 1000, r1 * 1000))
    eyes.append((v, c0, r0, c1, r1, (a, z)))


def whole(d, eye):
    o = np.zeros_like(P)
    o[:NB] = d
    o[rest] = (d[hi] * hw[..., None]).sum(1)
    for q, e in zip(eyes, eye):
        o[q[0]] = e
    for n in helper:
        if "teeth" in n or "tongue" in n:
            v = sorted(helper[n])
            o[v] = o[v].mean(0)
    return o


teeth = [i for n in helper if "teeth" in n or "tongue" in n for i in helper[n]]


mean = whole(X - A[:NB], [q[3] + (A[q[0]] - q[1]) * (q[4] / q[2]) - A[q[0]] for q in eyes])
mean[teeth] -= [0, 0, 0.004]  # the scanned lips are thinner: room for them
out = np.zeros((MODES, len(P), 3), np.float32)
for i in range(MODES):
    v, _ = read("identity%03d.obj" % i)
    D = (v - M) @ R.T * k
    d = fill((D[T[ti]] * bc[..., None]).sum(1) * W[:NB, None], 2)
    out[i] = whole(d, [D[q[5][0] : q[5][1]].mean(0) for q in eyes])
print("matched %.0f%% of the face; the mean moves us by up to %.1f mm; differences up to %.1f mm" % (good[f].mean() * 100, np.linalg.norm(mean[:NB], axis=1).max() * 1000, np.linalg.norm(out, axis=-1).max() * 1000))
np.savez(os.path.join(SRC, "ict/ours.npz"), mean=mean.astype(np.float32), d=out)
