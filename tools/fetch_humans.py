# Fetches the CC0 human data into ../humans_src (outside the game's folder):
#   mpfb/    base mesh, morph targets, rig and skin weights, from the MPFB2 repository (only its data folder, which is CC0; none of its GPL code)
#   system/  skins, eyes, teeth, tongue, brows, lashes and hair, from "MakeHuman system assets" (CC0), single files picked out of the zip
# Run: python -I tools/fetch_humans.py
import io, os, struct, sys, tarfile, urllib.request, zlib

UA = {"User-Agent": "Mozilla/5.0 (compatible; generic-client)"}
ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "humans_src"))
REPO = "https://codeload.github.com/makehumancommunity/mpfb2/tar.gz/refs/heads/master"
PACK = "https://files.makehumancommunity.org/asset_packs/makehuman_system_assets/makehuman_system_assets_cc0.zip"


def get(url, rng=None):
    h = dict(UA)
    if rng:
        h["Range"] = "bytes=%d-%d" % rng
    with urllib.request.urlopen(urllib.request.Request(url, headers=h), timeout=120) as r:
        return r.read(), r.headers


def repo():
    if os.path.exists(os.path.join(ROOT, "mpfb/src/mpfb/data/3dobjs/base.obj")):
        return
    data, _ = get(REPO)
    t = tarfile.open(fileobj=io.BytesIO(data))
    for m in t:
        p = m.name.split("/", 1)[-1]
        if m.isfile() and ".." not in p and (p.startswith("src/mpfb/data/") or p.startswith("LICENSE")) and "_images" not in p:
            out = os.path.join(ROOT, "mpfb", p)
            os.makedirs(os.path.dirname(out), exist_ok=True)
            open(out, "wb").write(t.extractfile(m).read())


def wanted(n):
    if n.endswith(".thumb") or "special_suit" in n or "toon" in n or ".." in n:
        return False
    if n.startswith(("eyelashes/", "eyebrows/", "eyes/", "tongue/", "teeth/teeth_base/", "hair/")):
        return True
    return n.startswith("skins/")


def pack():
    _, h = get(PACK, (0, 0))
    size = int(h["Content-Range"].split("/")[1])
    tail, _ = get(PACK, (size - 400000, size - 1))
    i = tail.rfind(b"PK\5\6")
    n, _, off = struct.unpack("<HII", tail[i + 10:i + 20])
    p = off - (size - 400000)
    todo = []
    for _ in range(n):
        c, u = struct.unpack("<II", tail[p + 20:p + 28])
        a, e, k = struct.unpack("<HHH", tail[p + 28:p + 34])
        o = struct.unpack("<I", tail[p + 42:p + 46])[0]
        meth = struct.unpack("<H", tail[p + 10:p + 12])[0]
        crc = struct.unpack("<I", tail[p + 16:p + 20])[0]
        name = tail[p + 46:p + 46 + a].decode()
        p += 46 + a + e + k
        if u and wanted(name):
            todo.append((name, c, u, o, meth, crc))
    todo.sort(key=lambda q: (q[0].startswith("skins/") and "young" not in q[0], q[0].startswith("hair/"), q[0]))
    for name, c, u, o, meth, crc in todo:
        out = os.path.join(ROOT, "system", name)
        if os.path.exists(out) and os.path.getsize(out) == u:
            continue
        raw, _ = get(PACK, (o, o + 30 + 600 + c))
        a, e = struct.unpack("<HH", raw[26:30])
        body = raw[30 + a + e:30 + a + e + c]
        data = zlib.decompress(body, -15) if meth == 8 else body
        assert zlib.crc32(data) == crc, name
        os.makedirs(os.path.dirname(out), exist_ok=True)
        open(out, "wb").write(data)
        print(len(data) // 1024, "KB", name, flush=True)


repo()
pack()
print("done")
