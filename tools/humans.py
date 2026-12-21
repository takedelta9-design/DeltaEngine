# Turns the CC0 human data (tools/fetch_humans.py -> ../humans_src) into assets/humans: body.bin and the textures.
# Adults only: every target for babies and children is left out, and the ages in between are never reachable.
# Run: python -I tools/humans.py
import glob, gzip, json, os, shutil, site, struct, sys

sys.path.append(site.getusersitepackages())
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.normpath(os.path.join(HERE, "..", "..", "humans_src"))
DATA = os.path.join(SRC, "mpfb/src/mpfb/data")
SYS = os.path.join(SRC, "system")
OUT = os.path.join(HERE, "..", "assets", "humans")
os.makedirs(OUT, exist_ok=True)
U = 0.1  # the source is in decimetres


def obj(path):
    v, vt, f, g = [], [], [], None
    for l in open(path, encoding="utf8", errors="replace"):
        s = l.split()
        if not s:
            continue
        if s[0] == "v":
            v.append([float(x) * U for x in s[1:4]])
        elif s[0] == "vt":
            vt.append([float(s[1]), 1.0 - float(s[2])])
        elif s[0] == "g":
            g = s[1]
        elif s[0] == "f":
            f.append((g, [[int(x) - 1 for x in c.split("/")[:2]] for c in s[1:]]))
    return np.array(v, np.float32), np.array(vt, np.float32), f


sec = []


def put(name, a):
    sec.append((name, a.encode("utf8") if isinstance(a, str) else np.ascontiguousarray(a).tobytes()))


# ---------------------------------------------------------------- body
V, VT, F = obj(os.path.join(DATA, "3dobjs/base.obj"))
body = [c for g, c in F if g == "body"]
fv = np.array([[p[0] for p in c] for c in body], np.uint32)
ft = np.array([[p[1] for p in c] for c in body], np.uint32)
used, ft = np.unique(ft, return_inverse=True)
NB = int(fv.max()) + 1
put("pos", V)
put("face", fv)
put("face_uv", ft.reshape(fv.shape).astype(np.uint32))
put("uv", VT[used])

# ---------------------------------------------------------------- morph targets
T = os.path.join(DATA, "targets")
names, tab, ti, td = [], [], [], []
where = {}
at = 0


def target(path, name):
    global at
    rows = []
    for l in gzip.open(path, "rt", encoding="utf8", errors="replace"):
        s = l.split()
        if len(s) == 4 and s[0].isdigit():
            rows.append((int(s[0]), float(s[1]) * U, float(s[2]) * U, float(s[3]) * U))
    if not rows or name in where:
        return
    a = np.array(rows, np.float64)
    d = a[:, 1:]
    top = max(np.abs(d).max(), 1e-9)
    q = np.round(d / top * 32767).astype(np.int16)
    keep = np.abs(q).max(1) > 0
    where[name] = len(names)
    names.append(name)
    tab.append((at, int(keep.sum()), top / 32767))
    ti.append(a[keep, 0].astype(np.uint16))
    td.append(q[keep])
    at += int(keep.sum())


for p in sorted(glob.glob(T + "/**/*.target.gz", recursive=True)):
    r = os.path.relpath(p, T).replace("\\", "/")
    n = os.path.basename(p)[: -len(".target.gz")]
    if "baby" in n or "child" in n or r.startswith(("genitals", "measure")) or "nipple" in n:
        continue
    if r.startswith("expression"):
        if "/caucasian/" not in r:
            continue
        n = "expr-" + n
    target(p, n)
put("tgt_names", "\n".join(names))
put("tgt_tab", np.array([struct.unpack("<3I", struct.pack("<IIf", *t)) for t in tab], np.uint32))
put("tgt_idx", np.concatenate(ti))
put("tgt_d", np.concatenate(td))

# the sliders: every pair of opposite targets, left and right together
ORDER = ["head", "forehead", "eyebrows", "eyes", "nose", "cheek", "mouth", "chin", "ears", "neck", "torso", "breast", "stomach", "hip", "pelvis", "buttocks", "arms", "hands", "legs", "feet", "asym"]
meta = json.load(open(os.path.join(T, "target.json")))
lines = []
for g in ORDER:
    for c in sorted(meta[g]["categories"], key=lambda c: c["name"]):
        o = c.get("opposites") or {"positive-unsided": c["targets"][0]}
        neg = [where[o[k]] for k in ("negative-unsided", "negative-left", "negative-right") if o.get(k) in where]
        pos = [where[o[k]] for k in ("positive-unsided", "positive-left", "positive-right") if o.get(k) in where]
        if not neg and not pos:
            continue
        n = c["name"]
        way = ""
        for e, word in (("-decr-incr", "size"), ("-down-up", "up"), ("-in-out", "out"), ("-backward-forward", "forward"), ("-l-r", "sideways")):
            if e in n:
                n, way = n.replace(e, ""), word
        for e in ("measure-", g + "-", g.rstrip("s") + "-"):
            if n.startswith(e) and len(n) > len(e):
                n = n[len(e):]
        lines.append((g, n.replace("-", " ").replace("trans", "move").strip(), way, "|%s|%s" % (",".join(map(str, neg)), ",".join(map(str, pos)))))
# every name once in its group: those that share one also say which way they go
names = [x[:2] for x in lines]
lines = ["%s|%s%s" % (g, n + " " + w if names.count((g, n)) > 1 else n, r) for g, n, w, r in lines]
assert len({tuple(x.split("|")[:2]) for x in lines}) == len(lines), "two sliders with one name"
put("sliders", "\n".join(lines))

# ---------------------------------------------------------------- bones and weights
rig = json.load(open(os.path.join(DATA, "rigs/standard/rig.default.json")))
rig = rig.get("bones", rig)
grp = json.load(open(os.path.join(DATA, "mesh_metadata/basemesh_vertex_groups.json")))
order = []


def visit(n):
    if n in order:
        return
    if rig[n]["parent"]:
        visit(rig[n]["parent"])
    order.append(n)


for n in sorted(rig):
    visit(n)


def verts_of(h):
    if h["strategy"] == "CUBE":
        a, b = grp[h["cube_name"]][0]
        return list(range(a, b + 1))
    if h["strategy"] == "VERTEX":
        return [h["vertex_index"]]
    return h["vertex_indices"]


# the exchangeable parts: 0 head, 1 torso, 2 arms, 3 hands, 4 legs, 5 feet. A bone belongs to one; children follow unless they start a new part
START = {"neck02": 0, "upperarm01": 2, "wrist": 3, "upperleg01": 4, "foot": 5}
part = {}
bl = []
for n in order:
    p = rig[n]["parent"]
    part[n] = START.get(n.split(".")[0], part[p] if p else 1)
    bl.append("%s|%d|%d|%s" % (n, order.index(p) if p else -1, part[n], ",".join(map(str, verts_of(rig[n]["head"])))))
put("bones", "\n".join(bl))
W = np.zeros((len(V), len(order)), np.float32)
for n, w in json.load(open(os.path.join(DATA, "rigs/standard/weights.default.json")))["weights"].items():
    if n in order:
        for i, x in w:
            W[i, order.index(n)] = x
# joint cubes and helpers without weights follow the nearest body vertex
bare = np.nonzero(W.sum(1) < 1e-4)[0]
print("vertices without weights:", len(bare), "on the body:", int((bare < NB).sum()))
for i in bare:
    W[i] = W[np.argmin(((V[:NB] - V[i]) ** 2).sum(1) + (W[:NB].sum(1) < 1e-4) * 9.0)]
W /= W.sum(1, keepdims=True)


def top4(w):
    i = np.argsort(-w, axis=1)[:, :4]
    x = np.take_along_axis(w, i, 1)
    return i.astype(np.uint8), (x / x.sum(1, keepdims=True)).astype(np.float32)


i4, w4 = top4(W)
put("bone_i", i4)
put("bone_w", w4)
# how much each vertex belongs to each part, softened over the joints so a swapped part flows into its neighbour
edges = np.concatenate([fv[:, [0, 1]], fv[:, [1, 2]], fv[:, [2, 3]], fv[:, [3, 0]]]).astype(np.int64)
edges = np.concatenate([edges, edges[:, ::-1]])
deg = np.bincount(edges[:, 0], minlength=len(V)).astype(np.float32)


def soften(a, n):
    a = a.copy()
    for _ in range(n):
        s = np.zeros_like(a)
        np.add.at(s, edges[:, 0], a[edges[:, 1]])
        a = np.where(deg[:, None] > 0, 0.5 * a + 0.5 * s / np.maximum(deg, 1)[:, None], a)
    return a


M = np.zeros((len(V), 6), np.float32)
for k, n in enumerate(order):
    M[:, part[n]] += W[:, k]
M = soften(M, 6)
put("part_w", (M / M.sum(1, keepdims=True)).astype(np.float32))

# ---------------------------------------------------------------- where the body is soft (the morphs themselves say where fat sits)
def reach(*ns):
    a = np.zeros(len(V))
    for n in ns:
        s, c, q = tab[where[n]]
        k = where[n]
        np.maximum.at(a, ti[k].astype(int), np.linalg.norm(td[k] * q, axis=1))
    a = np.clip(a / np.percentile(a[a > a.max() * 0.2], 80), 0, 1)
    return a


bw = lambda *b: sum(W[:, order.index(n + s)] for n in b for s in (".L", ".R"))
back = np.clip((0.02 - V[:, 2]) / 0.08, 0, 1)
# the belly and the sides, from the hips to under the ribs; the back stays firm
ss = lambda a, b, q: (lambda t: t * t * (3 - 2 * t))(np.clip((q - a) / (b - a), 0, 1))
trunk = np.clip(1 - bw("upperarm01", "upperarm02", "lowerarm01", "lowerarm02", "wrist", "upperleg01", "upperleg02") * 1.5, 0, 1)
belly = ss(0.00, 0.08, V[:, 1]) * ss(0.30, 0.20, V[:, 1]) * ss(-0.05, 0.03, V[:, 2]) * ss(0.20, 0.15, np.abs(V[:, 0])) * trunk
soft = np.stack([
    np.maximum(reach("stomach-pregnant-incr"), belly * 0.9),
    reach("buttocks-volume-incr"),
    np.clip(bw("breast") * 1.3, 0, 1),
    np.maximum(reach("l-upperleg-fat-incr"), reach("r-upperleg-fat-incr")),
    np.maximum(reach("l-upperarm-fat-incr"), reach("r-upperarm-fat-incr")),
    np.maximum(reach("l-lowerleg-fat-incr"), reach("r-lowerleg-fat-incr")) * back,
], 1).astype(np.float32)
soft[NB:] = 0
put("soft", np.clip(soften(soft, 3), 0, 1).astype(np.float32))
print("soft vertices per region:", (soft > 0.1).sum(0))

# ---------------------------------------------------------------- what is fitted onto the body: eyes, teeth, lashes, brows, hair
pl, pr, pw, po, pbi, pbw, puv, ptri, pweld = [], [], [], [], [], [], [], [], []
nv = ni = 0
TEX = {}


def fitted(kind, folder, tex):
    global nv, ni
    c = glob.glob(os.path.join(SYS, folder, "*.mhclo"))
    o = glob.glob(os.path.join(SYS, folder, "*.obj"))
    if not c or not o:
        print("missing", folder)
        return
    v, vt, f = obj(o[0])
    ref, scale, on = [], {}, False
    for l in open(c[0], encoding="utf8", errors="replace"):
        s = l.split()
        if not s:
            continue
        if s[0] in ("x_scale", "y_scale", "z_scale"):
            scale["xyz".index(s[0][0])] = (int(s[1]), int(s[2]), float(s[3]) * U)
        elif s[0] == "verts":
            on = True
        elif on and (s[0].isdigit()):
            if len(s) == 1:
                ref.append((int(s[0]),) * 3 + (1.0, 0.0, 0.0, 0.0, 0.0, 0.0))
            elif len(s) >= 9:
                ref.append(tuple(int(x) for x in s[:3]) + tuple(float(x) for x in s[3:9]))
            else:
                break
        elif s[0] == "delete_verts":
            break
    assert len(ref) == len(v), (folder, len(ref), len(v))
    ref = np.array(ref)
    seen, idx = {}, []
    for _, cor in f:
        q = [seen.setdefault(tuple(p), len(seen)) for p in cor]
        for k in range(1, len(q) - 1):
            idx += [q[0], q[k], q[k + 1]]
    keys = np.array(list(seen))
    r = ref[keys[:, 0]]
    R = r[:, :3].astype(np.uint32)
    w = r[:, 3:6]
    b = sum(W[R[:, k]] * w[:, k : k + 1] for k in range(3)).clip(0)
    if kind != "hair":
        b[:] = b.mean(0) if kind in ("teeth",) else b
    else:
        pass
    b /= np.maximum(b.sum(1, keepdims=True), 1e-6)
    i, x = top4(b)
    s = [scale.get(k, (0, 0, 0.0)) for k in range(3)]
    name = os.path.basename(folder)
    pl.append("%s|%s|%s|%d|%d|%d|%d|%s" % (kind, name, tex, nv, len(keys), ni, len(idx), ";".join("%d,%d,%.6f" % q for q in s)))
    pr.append(R); pw.append(w.astype(np.float32)); po.append((r[:, 6:9] * U).astype(np.float32)); pbi.append(i); pbw.append(x)
    pweld.append(np.unique(keys[:, 0], return_index=True)[1][np.unique(keys[:, 0], return_inverse=True)[1]].astype(np.uint32))  # first copy of the same point: normals are shared
    puv.append(vt[keys[:, 1]]); ptri.append(np.array(idx, np.uint32))
    nv += len(keys); ni += len(idx)


def texture(path, name):
    if not os.path.exists(os.path.join(OUT, name)) and os.path.exists(path):
        shutil.copyfile(path, os.path.join(OUT, name))
    return name


def pngs(folder):
    return [p for p in glob.glob(os.path.join(SYS, folder, "*.png")) if "normal" not in p]


fitted("eyes", "eyes/high-poly", "eye")
fitted("teeth", "teeth/teeth_base", texture(os.path.join(SYS, "teeth/teeth_base/teeth.png"), "teeth.png"))
fitted("tongue", "tongue/tongue01", texture(os.path.join(SYS, "tongue/tongue01/tongue01_diffuse.png"), "tongue.png"))
for kind in ("eyelashes", "eyebrows", "hair"):
    for d in sorted(os.listdir(os.path.join(SYS, kind))):
        p = pngs(kind + "/" + d)
        if p:
            fitted(kind, kind + "/" + d, texture(p[0], d + ".png"))
put("fit", "\n".join(pl))
for n, a in (("fit_ref", pr), ("fit_w", pw), ("fit_off", po), ("fit_bi", pbi), ("fit_bw", pbw), ("fit_uv", puv), ("fit_tri", ptri), ("fit_weld", pweld)):
    put(n, np.concatenate(a))
for p in glob.glob(os.path.join(SYS, "eyes/materials/*_eye.png")):
    texture(p, "eye_" + os.path.basename(p).replace("_eye.png", ".png"))
def plain(path, name):
    """The skin without intimate detail: those places get the colour of the skin round them and the grain of the upper chest."""
    from PIL import Image, ImageFilter
    im = Image.open(path).convert("RGB")
    n = im.size[0]
    a = np.asarray(im, np.float32)
    grain = a - np.asarray(im.filter(ImageFilter.GaussianBlur(n / 170)), np.float32)
    # middle, half size, where the grain is taken from (all as parts of the picture)
    for cx, cy, rx, ry, dy in ((0.325, 0.300, 0.045, 0.042, -0.10), (0.437, 0.300, 0.045, 0.042, -0.10), (0.381, 0.548, 0.062, 0.085, -0.33),
                               (0.135, 0.505, 0.038, 0.060, None), (0.630, 0.505, 0.038, 0.060, None)):
        x0, x1, y0, y1 = [int(q * n) for q in (cx - rx * 1.1, cx + rx * 1.1, cy - ry * 1.1, cy + ry * 1.1)]
        y, x = np.mgrid[y0:y1, x0:x1]
        d = np.hypot((x / n - cx) / rx, (y / n - cy) / ry)
        box = a[y0:y1, x0:x1]
        small = np.asarray(Image.fromarray(box.astype(np.uint8)).resize((64, 64), Image.BOX), np.float32).copy()
        gy, gx = np.mgrid[0:64, 0:64]
        hole = np.hypot((gx + 0.5) / 32 - 1, (gy + 0.5) / 32 - 1) * 1.1 < 1.0
        small[hole] = np.median(small[~hole], 0)
        for _ in range(4000):
            s = (np.roll(small, 1, 0) + np.roll(small, -1, 0) + np.roll(small, 1, 1) + np.roll(small, -1, 1)) / 4
            small[hole] = s[hole]
        fill = np.asarray(Image.fromarray(small.clip(0, 255).astype(np.uint8)).resize((x1 - x0, y1 - y0), Image.BICUBIC), np.float32)
        if dy is not None:
            o = int(dy * n)
            fill = fill + grain[y0 + o:y1 + o, x0:x1]
        t = np.clip((1.0 - d) / 0.25, 0, 1)[..., None]
        t = t * t * (3 - 2 * t)
        a[y0:y1, x0:x1] = box * (1 - t) + fill * t
    Image.fromarray(a.clip(0, 255).astype(np.uint8)).save(os.path.join(OUT, name))
    return name


skins = []
for d in sorted(os.listdir(os.path.join(SYS, "skins"))):
    p = pngs("skins/" + d)
    if p:
        skins.append(plain(p[0], "skin_" + d + ".png"))

# ---------------------------------------------------------------- write
head = 8 + 32 * len(sec)
blob = bytearray(struct.pack("<4sI", b"HUMN", len(sec)))
off = head
for n, b in sec:
    blob += struct.pack("<24sII", n.encode(), off, len(b))
    off += (len(b) + 15) & ~15
blob += b"\0" * (head - len(blob))
for n, b in sec:
    blob += b + b"\0" * (-len(b) % 16)
# sections start at `head`, which need not be a multiple of 16: the reader copies, so no alignment is needed
open(os.path.join(OUT, "body.bin"), "wb").write(blob)
print("body.bin %.1f MB, %d targets, %d sliders, %d bones, %d fitted parts, %d skins" % (len(blob) / 1e6, len(names), len(lines), len(order), len(pl), len(skins)))
print("\n".join(pl))
print(skins)
