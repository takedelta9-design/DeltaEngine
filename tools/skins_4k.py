"""The base skins of the game, made from "Skins Vol.0" and "Skins Vol.1" by Rashad Patterson (ZSTUDIOS), CC BY 4.0, https://rpatterson-zstudios.itch.io/
    python tools/skins_4k.py [folder with SkinsVol0.zip and SkinsVol1.zip]
Writes to assets/humans:
    skin4k_<age>_<origin>_<sex>_<person>.bc7   colour, 4096 x 4096 with all smaller sizes (BC7, mode 6)
    skinrelief_<person>.bc5                    the slope of the surface (BC5), shared by every colour of the same skin
The packs hold five people. Every one of them is also written in the colours of the other origins: the spread of colours over the body, as
optical density (that is how pigment and blood add up), is carried over to that of the other one. Details and relief stay their own.
File: "SK4K", number of levels, side of the first level, then the levels one after the other."""
import io, os, struct, sys, zipfile
import numpy as np
from PIL import Image, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "assets", "humans")
SRC = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "..", "..", "Skins")
OBJ = os.path.join(HERE, "..", "..", "humans_src", "mpfb", "src", "mpfb", "data", "3dobjs", "base.obj")
Image.MAX_IMAGE_PIXELS = None
# the pack, the name in its files, age, sex, origin
PEOPLE = {"hannah": (0, "Hannah", "young", "female", "caucasian"), "tinasia": (1, "tinasia", "young", "female", "african"),
          "hwang": (1, "Hwang", "young", "male", "asian"), "mike": (0, "Mike", "young", "male", "caucasian"), "dave": (1, "dave", "middleage", "male", "caucasian")}
COLOURS = {"caucasian": "hannah", "african": "tinasia", "asian": "hwang"}  # whose colours stand for an origin
# middle, half size, where the grain is taken from (as in humans.py: the places that get the skin round them)
COVER = ((0.325, 0.300, 0.045, 0.042, -0.10), (0.437, 0.300, 0.045, 0.042, -0.10), (0.381, 0.548, 0.062, 0.085, -0.33), (0.135, 0.505, 0.038, 0.060, None), (0.630, 0.505, 0.038, 0.060, None))


def patches(n):
    for cx, cy, rx, ry, dy in COVER:
        x0, x1, y0, y1 = [int(q * n) for q in (cx - rx * 1.1, cx + rx * 1.1, cy - ry * 1.1, cy + ry * 1.1)]
        y, x = np.mgrid[y0:y1, x0:x1]
        d = np.hypot((x / n - cx) / rx, (y / n - cy) / ry)
        t = np.clip((1.0 - d) / 0.25, 0, 1)[..., None].astype(np.float32)
        yield x0, x1, y0, y1, dy, t * t * (3 - 2 * t)


def plain(im):
    n = im.size[0]
    a = np.asarray(im, np.float32).copy()
    grain = a - np.asarray(im.filter(ImageFilter.GaussianBlur(n / 170)), np.float32)
    for x0, x1, y0, y1, dy, t in patches(n):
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
        a[y0:y1, x0:x1] = box * (1 - t) + fill * t
    return a.clip(0, 255).astype(np.uint8)


LIN = (lambda c: np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4))(np.arange(256) / 255.0).astype(np.float32)
DENS = -np.log(np.maximum(LIN, 0.0015))


def srgb(l):
    l = np.clip(l, 0, 1)
    return np.where(l <= 0.0031308, l * 12.92, 1.055 * np.power(np.maximum(l, 1e-8), 1 / 2.4) - 0.055)


def body_uv():
    vt, use, body = [], set(), False
    for l in open(OBJ):
        s = l.split()
        if not s:
            continue
        if s[0] == "vt":
            vt.append((float(s[1]), float(s[2])))
        elif s[0] == "g":
            body = s[1] == "body"
        elif s[0] == "f" and body:
            use |= {int(c.split("/")[1]) - 1 for c in s[1:]}
    return np.array(vt)[sorted(use)]


def spread(a, uv):
    """mean and covariance of the density over the body, without the darkest and lightest twentieth"""
    n = 1024
    q = np.asarray(Image.fromarray(a).resize((n, n), Image.BOX))
    d = DENS[q[np.clip(((1 - uv[:, 1]) * n).astype(int), 0, n - 1), np.clip((uv[:, 0] * n).astype(int), 0, n - 1)]]
    l = d.sum(1)
    d = d[(l > np.percentile(l, 5)) & (l < np.percentile(l, 95))]
    return d.mean(0), np.cov(d.T)


def root(m, p=0.5):
    w, v = np.linalg.eigh(m)
    return (v * np.maximum(w, 1e-9) ** p) @ v.T


def recolour(a, frm, to):
    (ms, cs), (mt, ct) = frm, to
    r = root(cs)
    t = root(cs, -0.5) @ root(r @ ct @ r) @ root(cs, -0.5)
    w, v = np.linalg.eigh(t)
    t = (v * w.clip(0.5, 2.0)) @ v.T  # no noise blown up, no detail wiped out
    out = np.empty_like(a)
    for y in range(0, a.shape[0], 256):
        d = (DENS[a[y:y + 256]] - ms) @ t.T.astype(np.float32) + mt
        out[y:y + 256] = (srgb(np.exp(-d)) * 255 + 0.5).clip(0, 255).astype(np.uint8)
    return out


def blocks(a):
    h, w, c = a.shape
    return a.reshape(h // 4, 4, w // 4, 4, c).transpose(0, 2, 1, 3, 4).reshape(-1, 16, c)


W16 = np.array([0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64], np.int32)


def bc7(a):
    """mode 6: two end colours of 7 bits and a shared lowest one, sixteen steps between them; opaque, so that lowest bit is always set"""
    out = []
    B = blocks(a).astype(np.float32)
    for s in range(0, len(B), 1 << 16):
        b = B[s:s + (1 << 16)]
        m = b.mean(1, keepdims=True)
        d = b - m
        cov = np.einsum("nic,nid->ncd", d, d)
        v = cov.sum(2) + 1e-3
        for _ in range(6):
            v = np.einsum("ncd,nd->nc", cov, v)
            v /= np.linalg.norm(v, axis=1, keepdims=True) + 1e-9
        t = np.einsum("nic,nc->ni", d, v)
        e0, e1 = m[:, 0] + v * t.min(1, keepdims=True), m[:, 0] + v * t.max(1, keepdims=True)
        best = None
        for step in range(3):
            q0, q1 = [((e - 1) / 2 + 0.5).clip(0, 127).astype(np.int32) for e in (e0, e1)]
            c0, c1 = (q0 * 2 + 1)[:, None], (q1 * 2 + 1)[:, None]
            pal = ((64 - W16)[None, :, None] * c0 + W16[None, :, None] * c1 + 32) >> 6
            err = ((b[:, :, None] - pal[:, None].astype(np.float32)) ** 2).sum(3)
            ix = err.argmin(2)
            tot = np.take_along_axis(err, ix[..., None], 2)[..., 0].sum(1)
            if best is None:
                best = [q0, q1, ix, tot]
            else:
                k = tot < best[3]
                for i, x in enumerate((q0, q1, ix, tot)):
                    best[i][k] = x[k]
            # the two ends that fit these steps best
            w = W16[ix] / 64.0
            aa, ab, bb = ((1 - w) ** 2).sum(1), (w * (1 - w)).sum(1), (w ** 2).sum(1)
            x0, x1 = np.einsum("ni,nic->nc", 1 - w, b), np.einsum("ni,nic->nc", w, b)
            det = aa * bb - ab * ab
            ok = det > 1e-4
            k = np.where(ok, det, 1)[:, None]
            e0 = np.where(ok[:, None], (bb[:, None] * x0 - ab[:, None] * x1) / k, e0)
            e1 = np.where(ok[:, None], (aa[:, None] * x1 - ab[:, None] * x0) / k, e1)
        q0, q1, ix, _ = best
        flip = ix[:, 0] > 7  # the first step has one bit less
        q0[flip], q1[flip] = q1[flip].copy(), q0[flip].copy()
        ix[flip] = 15 - ix[flip]
        lo, hi = np.full(len(b), 1 << 6, np.uint64), np.zeros(len(b), np.uint64)
        at = 7

        def put(x, n):
            nonlocal at, lo, hi
            x = x.astype(np.uint64)
            if at < 64:
                lo |= x << np.uint64(at)
                if at + n > 64:
                    hi |= x >> np.uint64(64 - at)
            else:
                hi |= x << np.uint64(at - 64)
            at += n
        for c in range(3):
            put(q0[:, c], 7)
            put(q1[:, c], 7)
        full = np.full(len(b), 127)
        put(full, 7); put(full, 7)
        one = np.ones(len(b), np.int64)
        put(one, 1); put(one, 1)
        put(ix[:, 0], 3)
        for i in range(1, 16):
            put(ix[:, i], 4)
        assert at == 128
        out.append(np.stack([lo, hi], 1).astype("<u8").tobytes())
    return b"".join(out)


def bc4(x):
    """eight steps between the highest and the lowest value"""
    x = x.astype(np.int32)
    hi, lo = x.max(1), x.min(1)
    same = hi == lo
    hi = np.where(same & (hi < 255), hi + 1, hi)
    lo = np.where(same & (x.min(1) == 255), 254, lo)
    t = ((x - lo[:, None]) * 14 + (hi - lo)[:, None]) // (2 * (hi - lo)[:, None])  # 0 lowest .. 7 highest
    code = np.where(t == 7, 0, np.where(t == 0, 1, 8 - t)).astype(np.uint64)
    v = hi.astype(np.uint64) | (lo.astype(np.uint64) << np.uint64(8))
    for i in range(16):
        v |= code[:, i] << np.uint64(16 + 3 * i)
    return v


def bc5(a):
    b = blocks(a)
    return np.stack([bc4(b[:, :, 0]), bc4(b[:, :, 1])], 1).astype("<u8").tobytes()


def save(name, a, pack, light):
    lv, n = [], a.shape[0]
    f = LIN[a] if light else a.astype(np.float32) / 255
    side = n
    while side >= 4:
        u = srgb(f) if light else f
        lv.append(pack((u * 255 + 0.5).clip(0, 255).astype(np.uint8)))
        f = f.reshape(side // 2, 2, side // 2, 2, -1).mean((1, 3))
        side //= 2
    p = os.path.join(OUT, name)
    with open(p + ".part", "wb") as o:
        o.write(b"SK4K" + struct.pack("<II", len(lv), n) + b"".join(lv))
    os.replace(p + ".part", p)
    print("%s  %.1f MB, %d sizes" % (name, os.path.getsize(p) / 1e6, len(lv)), flush=True)


def main():
    z = [zipfile.ZipFile(os.path.join(SRC, "SkinsVol%d.zip" % i)) for i in (0, 1)]
    pic = lambda p, what: Image.open(io.BytesIO(z[p[0]].read([n for n in z[p[0]].namelist() if "/PNG/" in n and p[1] in n and what in n][0]))).convert("RGB")
    uv = body_uv()
    look = {o: spread(plain(pic(PEOPLE[p], "BaseColor")), uv) for o, p in COLOURS.items()}
    for o, (m, c) in look.items():
        print("%-10s middle colour %s, spread %s" % (o, (srgb(np.exp(-m)) * 255).astype(int).tolist(), np.sqrt(np.diag(c)).round(3).tolist()), flush=True)
    for who, p in PEOPLE.items():
        nm = np.asarray(pic(p, "Normal"), np.float32)[..., :2].copy()
        # A slope that comes from a height has no swirl. That tells which way green points: up the picture, or down
        f = nm - 127.5
        ry, gx = (f[2:, 1:-1, 0] - f[:-2, 1:-1, 0]).ravel(), (f[1:-1, 2:, 1] - f[1:-1, :-2, 1]).ravel()
        fit = float((ry * gx).sum() / np.sqrt((ry * ry).sum() * (gx * gx).sum() + 1e-9))
        print("%s: across against along %.3f: green points %s the picture" % (who, fit, "down" if fit > 0 else "up"), flush=True)
        if fit < 0:
            nm[..., 1] = 255 - nm[..., 1]  # in the files it always points down, as the rows run
        for x0, x1, y0, y1, dy, t in patches(nm.shape[0]):
            nm[y0:y1, x0:x1] = nm[y0:y1, x0:x1] * (1 - t) + 127.5 * t
        save("skinrelief_%s.bc5" % who, nm.round().astype(np.uint8), bc5, False)
        own = plain(pic(p, "BaseColor"))
        mine = spread(own, uv)
        for to in look:
            a = own if to == p[4] else recolour(own, mine, look[to])
            m, _ = spread(a, uv)
            print("  %s as %s: middle colour %s" % (who, to, (srgb(np.exp(-m)) * 255).astype(int).tolist()), flush=True)
            save("skin4k_%s_%s_%s_%s.bc7" % (p[2], to, p[3], who), a, bc7, True)
    with open(os.path.join(OUT, "LICENSE-SKINS.txt"), "w", newline="\n") as f:
        f.write("skin4k_*.bc7 and skinrelief_*.bc5 are based on the texture packs \"Skins Vol.0\" and \"Skins Vol.1\" by Rashad Patterson (\"ZSTUDIOS\"),\n"
                "https://rpatterson-zstudios.itch.io/ , licensed under CC BY 4.0, https://creativecommons.org/licenses/by/4.0/ .\n"
                "Changed: compressed, parts covered, and each skin also recoloured to the skin colours of other origins (tools/skins_4k.py).\n")


if __name__ == "__main__":
    main()
