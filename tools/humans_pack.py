# ../humans_src/mhr/ours.npz (bodies, tools/humans_scan.py) and ../humans_src/ict/ours.npz (faces, tools/humans_ict.py) -> assets/humans/scan.bin: small, and loaded beside body.bin, which stays as it is.
# Run: python -I tools/humans_pack.py
import os, site, struct, sys

sys.path.append(site.getusersitepackages())
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.normpath(os.path.join(HERE, "..", "..", "humans_src"))
V, Q, g = [], [], None
for l in open(os.path.join(SRC, "mpfb/src/mpfb/data/3dobjs/base.obj"), encoding="utf8", errors="replace"):
    s = l.split()
    if s and s[0] == "v":
        V.append([float(x) * 0.1 for x in s[1:4]])
    elif s and s[0] == "g":
        g = s[1]
    elif s and s[0] == "f" and g == "body":
        Q.append([int(x.split("/")[0]) - 1 for x in s[1:]])
V, Q = np.array(V), np.array(Q)
NB = int(Q.max()) + 1
ict = np.load(os.path.join(SRC, "ict/ours.npz"))
# 20 for the body, then those of the face; last the step from the modelled face to the mean of the scans
d = np.concatenate([np.load(os.path.join(SRC, "mhr/ours.npz"))["d"][:20], ict["d"], ict["mean"][None]]).astype(np.float64)
NF = len(ict["d"])
E = np.concatenate([Q[:, [0, 1]], Q[:, [1, 2]], Q[:, [2, 3]], Q[:, [3, 0]]])
E = np.unique(np.concatenate([E, E[:, ::-1]]), axis=0)
deg = np.maximum(np.bincount(E[:, 0], minlength=NB), 1)[:, None]
L = np.maximum(np.linalg.norm(V[E[:, 0]] - V[E[:, 1]], axis=1), 1e-4)


def around(a):
    return np.stack([np.bincount(E[:, 0], a[E[:, 1], i], NB) for i in range(a.shape[1])], 1) / deg


# tiny dense places (ear canals and the like) move as one piece instead of being torn
worst = lambda: (np.linalg.norm(d[:-1, E[:, 0]] - d[:-1, E[:, 1]], axis=-1) / L).max(0)
print("worst stretch before %.2f" % worst().max())
for _ in range(12):
    hot = np.zeros((NB, 1))
    hot[np.unique(E[worst() > 0.22])] = 1
    for _ in range(2):
        hot = np.maximum(hot, (around(hot) > 0).astype(float))
    for i in range(len(d) - 1):
        x = d[i, :NB]
        for _ in range(6):
            x = x * (1 - hot) + (0.4 * x + 0.6 * around(x)) * hot
        d[i, :NB] = x
print("after %.2f" % worst().max())

# every difference is named after the measure it changes most
B = V[:NB]
near = lambda *p: int(((B - np.array(p)) ** 2).sum(1).argmin())


def wide(y, z=0.0, x=0.3):  # the widest point at that height, left of the middle
    k = np.where((np.abs(B[:, 1] - y) < 0.012) & (B[:, 0] > 0) & (B[:, 0] < x))[0]
    a = k[B[k, 0].argmax()]
    return a, near(-B[a, 0], B[a, 1], B[a, 2])


def deep(y):
    k = np.where((np.abs(B[:, 1] - y) < 0.015) & (np.abs(B[:, 0]) < 0.03))[0]
    return k[B[k, 2].argmax()], k[B[k, 2].argmin()]


top, tip, chin = int(B[:, 1].argmax()), near(0, 0.700, 0.165), near(0, 0.625, 0.145)
floor, crotch, neck = int(B[:, 1].argmin()), near(0.0, -0.05, 0.0), near(0, 0.56, 0.08)
face = {
    "face length": (top, chin), "cheek width": wide(0.69, x=0.074), "jaw width": wide(0.645, x=0.074), "head depth": (near(0, 0.76, 0.13), near(0, 0.74, -0.07)),
    "nose width": (near(0.018, 0.695, 0.135), near(-0.018, 0.695, 0.135)), "nose length": (near(0, 0.740, 0.140), tip), "nose depth": (tip, near(0.035, 0.695, 0.115)),
    "mouth width": (near(0.027, 0.663, 0.130), near(-0.027, 0.663, 0.130)), "chin length": (near(0, 0.663, 0.145), chin), "eye spacing": (near(0.032, 0.735, 0.12), near(-0.032, 0.735, 0.12)),
    "brow height": (near(0.032, 0.757, 0.13), near(0.032, 0.735, 0.12)), "forehead": (near(0, 0.79, 0.12), near(0, 0.757, 0.14)), "neck width": wide(0.56, x=0.09),
}
body = {
    "height": (top, floor), "leg length": (crotch, floor), "trunk length": (neck, crotch), "shoulders": (near(0.19, 0.47, 0.0), near(-0.19, 0.47, 0.0)), "chest depth": deep(0.40), "waist": wide(0.25, x=0.19),
    "belly": deep(0.18), "hips": wide(0.03, x=0.23), "thighs": (near(0.17, -0.2, 0.0), near(0.04, -0.2, 0.0)), "calves": (near(0.12, -0.5, -0.06), near(0.12, -0.5, 0.04)), "neck width": wide(0.56, x=0.09),
}
names = []
for s, (grp, M) in enumerate((("scan_body", body), ("scan_face", face))):
    at = slice(0, 20) if s == 0 else slice(20, 20 + NF)
    count = at.stop - at.start
    r = np.zeros((count, len(M)))
    for j, (a, b) in enumerate(M.values()):
        l = np.linalg.norm(V[a] - V[b])
        r[:, j] = (np.linalg.norm(V[a] - V[b] + d[at, a] - d[at, b], axis=1) - l) / l
    seen = {}
    for i in range(count):
        j = int(np.abs(r[i]).argmax())
        n = list(M)[j]
        seen[n] = seen.get(n, 0) + 1
        if r[i, j] < 0:  # to the right is always more of it
            d[at.start + i] *= -1
        names.append("%s|%s" % (grp, n + (" %d" % seen[n] if seen[n] > 1 else "")))
names.append("mean|mean")
print(names)
with open(os.path.join(HERE, "..", "assets", "humans", "scan.bin"), "wb") as f:
    t = "\n".join(names).encode()
    t += b" " * (-len(t) % 4)
    f.write(b"SCAN" + struct.pack("<3I", len(d), len(V), len(t)) + t)
    for x in d:
        m = np.abs(x).max()
        f.write(struct.pack("<f", m / 32767))
        q = np.round(x / m * 32767).astype("<i2")
        f.write(q.tobytes() + b"\0" * (-q.nbytes % 4))
