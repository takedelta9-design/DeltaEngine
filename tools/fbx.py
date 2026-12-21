# Reads a binary FBX file: the tree of nodes, the skeleton, and the recorded curves. Nothing but the standard library and numpy.
import struct, zlib, math
import numpy as np

TICKS = 46186158000  # FBX time units per second


class Node:
    __slots__ = ("name", "p", "kids")

    def __init__(s, name, p, kids):
        s.name, s.p, s.kids = name, p, kids

    def get(s, n):
        return next((k for k in s.kids if k.name == n), None)

    def all(s, n):
        return [k for k in s.kids if k.name == n]


def read(path):
    b = open(path, "rb").read()
    assert b[:18] == b"Kaydara FBX Binary", "not a binary FBX file"
    ver = struct.unpack_from("<I", b, 23)[0]
    head, hs = ("<QQQB", 25) if ver >= 7500 else ("<IIIB", 13)
    one = {b"Y": "<h", b"C": "<?", b"I": "<i", b"F": "<f", b"D": "<d", b"L": "<q"}
    many = {b"f": "<f4", b"d": "<f8", b"l": "<i8", b"i": "<i4", b"b": "<u1", b"c": "<u1"}

    def node(at):
        end, np_, _, nl = struct.unpack_from(head, b, at)
        if end == 0:
            return None, at + hs
        at += hs
        name = b[at:at + nl].decode("ascii", "replace")
        at += nl
        p = []
        for _ in range(np_):
            t = b[at:at + 1]
            at += 1
            if t in one:
                p.append(struct.unpack_from(one[t], b, at)[0])
                at += struct.calcsize(one[t])
            elif t in many:
                n, enc, size = struct.unpack_from("<III", b, at)
                at += 12
                raw = b[at:at + size]
                at += size
                p.append(np.frombuffer(zlib.decompress(raw) if enc else raw, many[t], n))
            elif t in (b"S", b"R"):
                n = struct.unpack_from("<I", b, at)[0]
                at += 4
                p.append(b[at:at + n])
                at += n
            else:
                raise ValueError("unknown property %r" % t)
        kids = []
        while at < end:
            k, at = node(at)
            if k is None:
                break
            kids.append(k)
        return Node(name, p, kids), end

    at, top = 27, []
    while at < len(b) - 160:
        k, at = node(at)
        if k is None:
            break
        top.append(k)
    return Node("", [ver], top)


def text(v):
    return v.split(b"\x00\x01")[0].decode("utf8", "replace") if isinstance(v, bytes) else str(v)


def props(n):
    o = {}
    q = n.get("Properties70")
    for k in q.kids if q else []:
        o[text(k.p[0])] = k.p[4:]
    return o


def euler(v, order=0):
    # degrees -> matrices; order 0 is XYZ: x first, then y, then z
    v = np.radians(np.asarray(v, float))
    c, s = np.cos(v), np.sin(v)
    o, l = np.zeros(v.shape[:-1]), np.ones(v.shape[:-1])
    X = np.stack([l, o, o, o, c[..., 0], -s[..., 0], o, s[..., 0], c[..., 0]], -1).reshape(v.shape[:-1] + (3, 3))
    Y = np.stack([c[..., 1], o, s[..., 1], o, l, o, -s[..., 1], o, c[..., 1]], -1).reshape(v.shape[:-1] + (3, 3))
    Z = np.stack([c[..., 2], -s[..., 2], o, s[..., 2], c[..., 2], o, o, o, l], -1).reshape(v.shape[:-1] + (3, 3))
    a = [X, Y, Z]
    i, j, k = [(0, 1, 2), (0, 2, 1), (1, 2, 0), (1, 0, 2), (2, 0, 1), (2, 1, 0)][order]
    return a[k] @ a[j] @ a[i]


class Scene:
    # bones: name, parent, and for every frame the turn and the place against the parent
    def __init__(s, path):
        t = read(path)
        s.tree = t
        g = props(t.get("GlobalSettings")) if t.get("GlobalSettings") else {}
        s.settings = {k: (v[0] if v else None) for k, v in g.items()}
        ob = t.get("Objects")
        s.models = {n.p[0]: n for n in ob.all("Model")}
        par, curves_of, node_of = {}, {}, {}
        s.links = []
        for c in t.get("Connections").kids:
            kind, a, b = c.p[0], c.p[1], c.p[2]
            s.links.append((kind, a, b, c.p[3] if len(c.p) > 3 else b""))
            if kind == b"OO" and a in s.models and b in s.models:
                par[a] = b
            elif kind == b"OP":
                curves_of.setdefault(b, []).append((a, c.p[3]))
        s.curves = {n.p[0]: n for n in ob.all("AnimationCurve")}
        s.nodes = {n.p[0]: n for n in ob.all("AnimationCurveNode")}
        s.par, s.by = par, curves_of
        s.name = {i: text(n.p[1]) for i, n in s.models.items()}
        s.kind = {i: text(n.p[2]) for i, n in s.models.items()}

    def span(s):
        lo, hi, n = None, None, 0
        for c in s.curves.values():
            t = c.get("KeyTime").p[0]
            if len(t) > 1:
                lo = t[0] if lo is None else min(lo, t[0])
                hi = t[-1] if hi is None else max(hi, t[-1])
                n = max(n, len(t))
        return lo, hi, n

    # turn and place of one bone against its parent at the given times
    def local(s, m, times):
        pr = props(s.models[m])
        v = lambda k, d: np.array([float(x) for x in pr[k][:3]]) if k in pr else np.array(d, float)
        val = {"T": np.tile(v("Lcl Translation", [0, 0, 0]), (len(times), 1)), "R": np.tile(v("Lcl Rotation", [0, 0, 0]), (len(times), 1))}
        for node, what in s.by.get(m, []):
            if node not in s.nodes or what not in (b"Lcl Translation", b"Lcl Rotation"):
                continue
            q = val["T" if what == b"Lcl Translation" else "R"]
            for cur, axis in s.by.get(node, []):
                if cur in s.curves:
                    c = s.curves[cur]
                    q[:, b"XYZ".index(axis[-1:])] = np.interp(times, c.get("KeyTime").p[0].astype(float), c.get("KeyValueFloat").p[0].astype(float))
        order = int(pr["RotationOrder"][0]) if "RotationOrder" in pr else 0
        pre, post = euler(v("PreRotation", [0, 0, 0])), euler(v("PostRotation", [0, 0, 0]))
        off, piv = v("RotationOffset", [0, 0, 0]), v("RotationPivot", [0, 0, 0])
        r = pre @ euler(val["R"], order) @ post.T
        return r, val["T"] + off + piv - np.einsum("nij,j->ni", r, piv)
