# How real people differ, brought onto our mesh. The differences come from Meta's MHR body model (Apache 2.0, github.com/facebookresearch/MHR):
# 20 ways bodies and 20 ways faces vary, in the order of how much. Our mesh is laid over theirs (bone by bone, then point by point), and every
# difference is read off at the matching place. Writes ../humans_src/mhr/ours.npz, which tools/humans.py puts into body.bin.
# Run: python -I tools/humans_scan.py   (needs mhr-assets-v1-common.zip and mhr-assets-v1-lod1.zip in ../humans_src/mhr)
import io, json, os, site, sys, zipfile

sys.path.append(site.getusersitepackages())
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.normpath(os.path.join(HERE, "..", "..", "humans_src"))
DATA = os.path.join(SRC, "mpfb/src/mpfb/data")
MHR = os.path.join(SRC, "mhr")


def load(f, n):
    return np.load(io.BytesIO(zipfile.ZipFile(os.path.join(MHR, f)).read(n)), allow_pickle=False)


# ---------------------------------------------------------------- theirs, in metres
small = os.path.join(MHR, "lod1_small.npz")
if not os.path.exists(small):
    a, r = load("mhr-assets-v1-lod1.zip", "lod1.npz"), load("mhr-assets-v1-common.zip", "rig.npz")
    np.savez(small, base_shape=a["base_shape"], faces=a["faces"], shape_vectors=a["shape_vectors"], inverse_bind_pose=r["inverse_bind_pose"], joint_names=r["joint_names"])
m = np.load(small, allow_pickle=False)
P, T, D = m["base_shape"] * 0.01, m["faces"], m["shape_vectors"][:40] * 0.01
ib = m["inverse_bind_pose"]
q = ib[:, 3:7] * np.array([-1, -1, -1, 1.0])
v = -ib[:, :3]
J = (v + 2 * np.cross(q[:, :3], np.cross(q[:, :3], v) + q[:, 3:4] * v)) / ib[:, 7:8] * 0.01
JN = {str(n): i for i, n in enumerate(m["joint_names"])}

# ---------------------------------------------------------------- ours
V, quads, helper = [], [], {}
g = None
for l in open(os.path.join(DATA, "3dobjs/base.obj"), encoding="utf8", errors="replace"):
    s = l.split()
    if not s:
        continue
    if s[0] == "v":
        V.append([float(x) * 0.1 for x in s[1:4]])
    elif s[0] == "g":
        g = s[1]
    elif s[0] == "f":
        c = [int(x.split("/")[0]) - 1 for x in s[1:]]
        if g == "body":
            quads.append(c)
        else:
            helper.setdefault(g, set()).update(c)
V, quads = np.array(V, np.float64), np.array(quads, np.int64)
NB = int(quads.max()) + 1
rig = json.load(open(os.path.join(DATA, "rigs/standard/rig.default.json")))
rig = rig.get("bones", rig)
grp = json.load(open(os.path.join(DATA, "mesh_metadata/basemesh_vertex_groups.json")))


def joint(n):
    h = rig[n]["head"]
    if h["strategy"] == "CUBE":
        a, b = grp[h["cube_name"]][0]
        return V[a : b + 1].mean(0)
    return V[[h["vertex_index"]] if h["strategy"] == "VERTEX" else h["vertex_indices"]].mean(0)


def arc(a, b):
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    c, d = np.cross(a, b), a @ b
    K = np.array([[0, -c[2], c[1]], [c[2], 0, -c[0]], [-c[1], c[0], 0]])
    return np.eye(3) + K + K @ K / (1 + d)


# one turn, size and shift per piece of the body: from our joints to theirs
A, B = [], []


def piece(a0, a1, b0, b1):
    R = arc(a1 - a0, b1 - b0) * (np.linalg.norm(b1 - b0) / np.linalg.norm(a1 - a0))
    A.append(R)
    B.append(b0 - R @ a0)
    return len(A) - 1


o, t = joint, lambda n: J[JN[n]]
mid = lambda n: (o(n + ".L") + o(n + ".R")) / 2
seg = {"torso": piece(mid("upperleg01"), o("neck01"), (t("l_upleg") + t("r_upleg")) / 2, t("c_neck")), "neck": piece(o("neck01"), o("head"), t("c_neck"), t("c_head"))}
eye_a = np.stack([V[sorted(helper["helper-%s-eye" % e])].mean(0) for e in "lr"])
top_a, top_b = V[:NB, 1].max(), P[:, 1].max()
ea, eb = eye_a.mean(0), (t("l_eye") + t("r_eye")) / 2
k = (top_b - eb[1]) / (top_a - ea[1])
A.append(np.eye(3) * k)
B.append(eb - k * ea)
seg["head"] = len(A) - 1
for e, f in ((".L", "l_"), (".R", "r_")):
    seg["uparm" + e] = piece(o("upperarm01" + e), o("lowerarm01" + e), t(f + "uparm"), t(f + "lowarm"))
    seg["lowarm" + e] = piece(o("lowerarm01" + e), o("wrist" + e), t(f + "lowarm"), t(f + "wrist"))
    seg["hand" + e] = piece(o("wrist" + e), o("finger3-1" + e), t(f + "wrist"), t(f + "middle1"))
    for i, n in enumerate(("thumb", "index", "middle", "ring", "pinky")):
        seg["finger%d%s" % (i + 1, e)] = piece(o("finger%d-1%s" % (i + 1, e)), o("finger%d-3%s" % (i + 1, e)), t(f + n + "1"), t(f + n + "3"))
    seg["upleg" + e] = piece(o("upperleg01" + e), o("lowerleg01" + e), t(f + "upleg"), t(f + "lowleg"))
    seg["lowleg" + e] = piece(o("lowerleg01" + e), o("foot" + e), t(f + "lowleg"), t(f + "foot"))
    seg["foot" + e] = piece(o("foot" + e), o("toe3-1" + e), t(f + "foot"), t(f + "ball"))


def piece_of(n):
    e = n[-2:] if n.endswith((".L", ".R")) else ""
    while n:
        s = n.split(".")[0]
        for a, b in (("upperarm", "uparm"), ("lowerarm", "lowarm"), ("wrist", "hand"), ("metacarpal", "hand"), ("upperleg", "upleg"), ("lowerleg", "lowleg"), ("foot", "foot"), ("toe", "foot")):
            if s.startswith(a):
                return seg[b + e]
        if s.startswith("finger"):
            return seg["finger" + s[6] + e]
        if s.startswith("neck"):
            return seg["neck"]
        if s == "head":
            return seg["head"]
        n = rig[n]["parent"]
    return seg["torso"]


W = np.zeros((len(V), len(A)))
for n, w in json.load(open(os.path.join(DATA, "rigs/standard/weights.default.json")))["weights"].items():
    if n in rig:
        for i, x in w:
            W[i, piece_of(n)] += x
W = W[:NB] / W[:NB].sum(1, keepdims=True)
A, B = np.array(A), np.array(B)
LIN = np.einsum("vk,kij->vij", W, A)
X = np.einsum("vij,vj->vi", LIN, V[:NB]) + W @ B

# ---------------------------------------------------------------- laying ours over theirs
edges = np.concatenate([quads[:, [0, 1]], quads[:, [1, 2]], quads[:, [2, 3]], quads[:, [3, 0]]])
edges = np.unique(np.concatenate([edges, edges[:, ::-1]]), axis=0)
deg = np.bincount(edges[:, 0], minlength=NB).astype(float)[:, None]


def around(a):
    return np.stack([np.bincount(edges[:, 0], a[edges[:, 1], i], NB) for i in range(a.shape[1])], 1) / deg


def normals(p, f):
    n = np.zeros_like(p)
    c = np.cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]])
    for i in range(f.shape[1]):
        for x in range(3):
            n[:, x] += np.bincount(f[:, i], c[:, x], len(p))
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)


tri = np.concatenate([quads[:, [0, 1, 2]], quads[:, [0, 2, 3]]])
NT = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]])
NT /= np.maximum(np.linalg.norm(NT, axis=1, keepdims=True), 1e-12)
CT = P[T].mean(1)


def on_triangle(p, a, b, c):
    ab, ac, ap = b - a, c - a, p - a
    d1, d2, d3, d4, d5 = (ab * ab).sum(-1), (ab * ac).sum(-1), (ac * ac).sum(-1), (ap * ab).sum(-1), (ap * ac).sum(-1)
    den = np.maximum(d1 * d3 - d2 * d2, 1e-18)
    y, z = (d3 * d4 - d2 * d5) / den, (d1 * d5 - d2 * d4) / den
    b3 = np.clip(np.stack([1 - y - z, y, z], -1), 0, None)  # clamped into the triangle: exact inside, close enough at its rim
    return b3 / b3.sum(-1, keepdims=True)


def nearest(p, n):
    """the matching triangle: near, and facing the same way"""
    ti, bc, dist, ok = np.zeros(NB, np.int64), np.zeros((NB, 3)), np.zeros(NB), np.zeros(NB)
    for s in range(0, NB, 256):
        e = slice(s, s + 256)
        d = ((p[e, None] - CT[None]) ** 2).sum(-1) + 0.0036 * (1 - np.clip(n[e] @ NT.T, -1, 1))
        c = np.argpartition(d, 12, axis=1)[:, :12]
        t3 = P[T[c]]
        b = on_triangle(p[e, None], t3[:, :, 0], t3[:, :, 1], t3[:, :, 2])
        x = (t3 * b[..., None]).sum(2)
        f = (n[e, None] * NT[c]).sum(-1)
        r = np.linalg.norm(x - p[e, None], axis=-1)
        i = np.argmin(r + 0.03 * (1 - f), axis=1)
        j = np.arange(len(i))
        ti[e], bc[e], dist[e], ok[e] = c[j, i], b[j, i], r[j, i], f[j, i]
    return ti, bc, dist, ok


start = X.copy()
for step, (rounds, reach) in enumerate([(160, 0.08), (110, 0.06), (70, 0.05), (45, 0.04), (30, 0.035), (20, 0.03), (12, 0.025), (8, 0.02), (5, 0.02), (4, 0.02)]):
    ti, bc, dist, face = nearest(X, normals(X, tri))
    want = (P[T[ti]] * bc[..., None]).sum(1) - X
    c = ((face > 0.5) & (dist < reach)).astype(float)[:, None]
    # what cannot be matched follows its neighbours
    a, w = want * c, c.copy()
    for _ in range(rounds):
        a, w = 0.5 * a + 0.5 * around(a), 0.5 * w + 0.5 * around(w)
    X += a / np.maximum(w, 1e-3) * np.minimum(w * 8, 1)
    print("fit %2d: middle %.1f mm, worst tenth %.1f mm, facing the same way %.1f%%" % (step, np.median(dist) * 1000, np.quantile(dist, 0.9) * 1000, (face > 0.5).mean() * 100))
ti, bc, dist, face = nearest(X, normals(X, tri))
good = (face > 0.6) & (dist < 0.006)
head = W[:, seg["head"]] > 0.5
print("matched: %.1f%% of the body, %.1f%% of the head; middle distance %.2f mm" % (good.mean() * 100, good[head].mean() * 100, np.median(dist[good]) * 1000))

# landmarks that were not used for the fit: the tips of nose and chin, the ear's farthest point, the corners of the eyes
ph = P[:, 1] > eb[1] - 0.13
nose_a = np.where(head & (np.abs(V[:NB, 0]) < 0.01) & (V[:NB, 1] < ea[1] - 0.01) & (V[:NB, 1] > ea[1] - 0.06))[0]
nose_a = nose_a[V[nose_a, 2].argmax()]
cand = np.where(ph & (np.abs(P[:, 0]) < 0.01) & (P[:, 1] < eb[1] - 0.01) & (P[:, 1] > eb[1] - 0.06))[0]
print("nose tip off by %.1f mm" % (np.linalg.norm(X[nose_a] - P[cand[P[cand, 2].argmax()]]) * 1000))
ear_a = np.where(head & (np.abs(V[:NB, 1] - ea[1]) < 0.04))[0]
ear_a = ear_a[V[ear_a, 0].argmax()]
cand = np.where(np.abs(P[:, 1] - eb[1]) < 0.04)[0]
print("ear tip off by %.1f mm" % (np.linalg.norm(X[ear_a] - P[cand[P[cand, 0].argmax()]]) * 1000))

# ---------------------------------------------------------------- reading the differences off
back = np.linalg.inv(LIN)
out = np.zeros((40, len(V), 3), np.float32)
near_eye = np.zeros((NB, 2))
for e in range(2):
    r = np.linalg.norm(V[:NB] - eye_a[e], axis=1)
    near_eye[:, e] = 1 - np.clip((r - 0.021) / 0.016, 0, 1)
near_eye = near_eye**2 * (3 - 2 * near_eye)
c = good.astype(float)[:, None]
# helpers (joints, what hair and lashes hang on) follow the skin around them
rest = np.arange(NB, len(V))
far = ((V[rest, None] - V[None, :NB:1]) ** 2).sum(-1) if len(rest) < 2000 else None
hi, hw = np.zeros((len(rest), 24), np.int64), np.zeros((len(rest), 24))
for s in range(0, len(rest), 256):
    d = ((V[rest[s : s + 256], None] - V[None, :NB]) ** 2).sum(-1)
    i = np.argpartition(d, 24, axis=1)[:, :24]
    x = np.take_along_axis(d, i, 1)
    hi[s : s + 256], hw[s : s + 256] = i, 1 / (x + 1e-5)
hw /= hw.sum(1, keepdims=True)
solid = [(sorted(helper["helper-%s-eye" % e]), i) for i, e in enumerate("lr")]
mouth = [sorted(helper[n]) for n in helper if "teeth" in n or "tongue" in n]
for i in range(40):
    d = np.einsum("vij,vj->vi", back, (D[i][T[ti]] * bc[..., None]).sum(1)) * c
    w = c.copy()
    fill, fw = d.copy(), w.copy()
    for _ in range(60):  # holes are filled from their rim
        fill, fw = around(fill) * 0.5 + fill * 0.5, around(fw) * 0.5 + fw * 0.5
    d = np.where(good[:, None], d, fill / np.maximum(fw, 1e-6))
    for _ in range(4):
        d = 0.5 * d + 0.5 * around(d)
    # the lids move with the eyeball as one piece, or the eye would show a gap
    for e in range(2):
        h = near_eye[:, e : e + 1]
        mean = (d * h).sum(0) / h.sum()
        d = d * (1 - h) + mean * h
        out[i, solid[e][0]] = mean
    out[i, :NB] = d
    h = (out[i][hi] * hw[..., None]).sum(1)
    keep = out[i, solid[0][0]][0].copy(), out[i, solid[1][0]][0].copy()
    out[i, rest] = h
    for e in range(2):
        out[i, solid[e][0]] = keep[e]
    for g_ in mouth:
        out[i, g_] = out[i, g_].mean(0)
stretch = np.linalg.norm(out[:, edges[:, 0]] - out[:, edges[:, 1]], axis=-1) / np.maximum(np.linalg.norm(V[edges[:, 0]] - V[edges[:, 1]], axis=-1), 1e-4)
print("largest stretch between neighbours, one step of each: middle %.3f, worst %.2f" % (np.median(stretch.max(1)), stretch.max()))
side = out[:, :NB].copy()
print("largest move: body %.1f mm, face %.1f mm" % (np.linalg.norm(side[:20], axis=-1).max() * 1000, np.linalg.norm(side[20:], axis=-1).max() * 1000))
np.savez(os.path.join(MHR, "ours.npz"), d=out)
