# A folder in which the whole game can be drawn without the files that are not in the repository (README.md): plain trees, one plant, stones and branches,
# grounds of one colour each. For the software driver (Linux: mesa-vulkan-drivers): it shows whether a change to the renderer changes the picture.
#   python3 tools/dev/standin.py <folder> <world>     <folder>: an empty one; <world>: a finished one (worlds/<seed>); its trees and plants get their stand-ins
#   cd <folder>; WORLD=<world> treeworld still 10     (NO_PROPS, NO_FLORA and all other switches as ever)
# The driver as Mesa delivers it is not enough: it allows storage buffers of 128 MB (maxStorageBufferRange), the list of all trees has 144 MB, and the
# game ends while it loads. It takes a driver that reports at least 150994944 there; llvmpipe itself can do it.
import json, os, struct, sys
import numpy as np
OUT, WORLD = sys.argv[1], sys.argv[2]
# never over the real files: they are not in git and nobody could bring them back
MARK = os.path.join(OUT, '.standin')
if any(os.path.lexists(os.path.join(OUT, d)) for d in ('assets', 'library')) and not os.path.exists(MARK):
    sys.exit(f'{OUT} has an assets or a library that did not come from here: give an empty folder')
os.makedirs(OUT, exist_ok=True); open(MARK, 'w').close()
rng = np.random.default_rng(7)
def place(name):  # (nor through a link that leads out of the folder)
    p = os.path.join(OUT, name); d = os.path.realpath(os.path.dirname(p))
    if os.path.commonpath([d, os.path.realpath(OUT)]) != os.path.realpath(OUT): sys.exit(f'{p} leads out of {OUT}, to {d}: nothing is written there')
    os.makedirs(d, exist_ok=True); return p
def put(name, data):
    p = place(name)
    if os.path.islink(p): os.remove(p)
    with open(p, 'wb') as f: f.write(data if isinstance(data, bytes) else data.tobytes())
def same(a, b):  # a second name for the same bytes
    a, b = place(a), place(b)
    if os.path.lexists(b): os.remove(b)
    os.link(a, b)
def grain(n, k):  # noise that repeats, 0..1
    a = rng.random((k, k)); i = np.arange(n) * k / n; j = i.astype(int); f = i - j; f = f * f * (3 - 2 * f); g = (j + 1) % k
    r = a[j] * (1 - f)[:, None] + a[g] * f[:, None]
    return r[:, j] * (1 - f) + r[:, g] * f
def rgba(rgb, a=None, spread=0.5):
    n = rgb.shape[0] if isinstance(rgb, np.ndarray) else 1024
    t = 1 - spread / 2 + spread * (grain(n, 16) * .5 + grain(n, 64) * .5)
    o = np.empty((n, n, 4), np.uint8); o[..., :3] = np.clip(np.asarray(rgb)[None, None] * t[..., None], 0, 255); o[..., 3] = 255 if a is None else a
    return o

# ---- meshes: u32 points, u32 corners; points of 48 bytes (place, normal, tangent, uv, red = radius of the stem / leaf in alpha); corners
def mesh(high, wide, stem, cards, leaf):
    v, ix = [], []
    def point(p, n, t, uv, col): v.append(struct.pack('<11f4B', *p, *n, *t, *uv, *col))
    rows, sides = 9, 8
    for r in range(rows):
        y = high * .85 * r / (rows - 1); rad = stem * (1 - .8 * r / (rows - 1))
        for s in range(sides + 1):
            a = 2 * np.pi * s / sides; c = (np.cos(a), 0, np.sin(a))
            point((c[0] * rad, y, c[2] * rad), c, (0, 1, 0), (s / sides, y), (min(255, int(rad * 255)), 255, 255, 0))
    for r in range(rows - 1):
        for s in range(sides):
            a = r * (sides + 1) + s; b = a + sides + 1
            ix += [a, b, a + 1, a + 1, b, b + 1]
    dice = np.random.default_rng(int(high * 100) + cards)
    for _ in range(cards):
        d = dice.normal(size=3); d /= np.linalg.norm(d); r = dice.random() ** .4
        at = np.array([d[0] * wide * r, high * .62 + d[1] * high * .36 * r, d[2] * wide * r])
        n = d; t = np.cross(n, (0, 1, .01)); t /= np.linalg.norm(t); b = np.cross(t, n); k = len(v)
        for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1)): point(at + (t * x + b * y) * leaf, n, t, (x * .5 + .5, y * .5 + .5), (20, int(255 * r), 255, 255))
        ix += [k, k + 1, k + 2, k, k + 2, k + 3]
    return struct.pack('<2I', len(v), len(ix)) + b''.join(v) + np.array(ix, '<u4').tobytes()

w = json.load(open(os.path.join(WORLD, 'world.json')))
# ---- trees: five ages of one shape, 12 x 12 views of 192 texels each
N, F = 12, 192
y, x = np.mgrid[0:F, 0:F]; d = np.hypot(x - F / 2 + .5, y - F / 2 + .5) / (F * .42)
lumps = d + .25 * grain(F, 12)
for name, spread, rgb in (('albedo', .6, (92, 122, 50)), ('ndm', .2, (128, 235, 128))):
    tile = np.empty((F, F, 4), np.uint8); tile[..., :3] = np.clip(np.array(rgb) * (1 - spread / 2 + spread * grain(F, 24))[..., None], 0, 255)
    tile[..., 3] = np.where(lumps < 1, 255, 0) if name == 'albedo' else np.clip(128 + 90 * np.sqrt(np.maximum(1 - d * d, 0)), 0, 255)
    put(f'library/shape/{name}.rgba', np.tile(tile, (N, N, 1)))
ages = [(3.0, 1.2, .05), (8.0, 2.6, .14), (15.0, 4.6, .28), (19.0, 5.8, .36), (23.0, 7.0, .46)]
for k, (high, wide, stem) in enumerate(ages): put(f'library/shape/v{k}_mesh.bin', mesh(high, wide, stem, 260 + 90 * k, .22 + .05 * k))
put('library/shape/bark_albedo.rgba', rgba((104, 84, 66))); put('library/shape/bark_normal.rgba', rgba((128, 128, 255), spread=.05))
u, v = np.meshgrid(np.linspace(-1, 1, 1024), np.linspace(-1, 1, 1024)); leaf = np.where(np.hypot(u * 1.4, v) + .3 * grain(1024, 20) < .95, 255, 0).astype(np.uint8)
put('library/shape/leaf.rgba', rgba((96, 132, 48), leaf)); put('library/shape/leaf_n.rgba', rgba((128, 128, 255), spread=.05))
for n in w['trees']:
    for k in range(5):
        same(f'library/shape/v{k}_mesh.bin', f'library/trees/{n}/v{k}_mesh.bin')
        for f in ('albedo', 'ndm'): same(f'library/shape/{f}.rgba', f'library/trees/{n}/v{k}_{f}.rgba')
    for f in ('bark_albedo', 'bark_normal', 'leaf', 'leaf_n'): same(f'library/shape/{f}.rgba', f'library/trees/{n}/{f}.rgba')
    put(f'library/trees/{n}/species.json', json.dumps({'temp': [-5, 3, 22, 32], 'rain': [150, 350, 1500, 3500], 'height_max': 25, 'autumn': [.45, .2, .05], 'leaf_out': 100, 'leaf_fall': 290, 'bark_tint': [1, 1, 1], 'variants': [
        {'center': [0, h * .5, 0], 'radius': round(float(np.hypot(h * .5, q)), 3), 'leaf_mean': [.09, .16, .03], 'height': h} for h, q, _ in ages]}, separators=(',', ':')).encode())
# ---- plants
for n in w['plants']:
    d = f'library/plants/{n}/'
    put(d + 'mesh.bin', mesh(.35, .16, .004, 40, .05)); put(d + 'far.bin', mesh(.35, .16, .004, 6, .12))
    put(d + 'albedo.rgba', rgba((96, 132, 48), leaf)); put(d + 'normal.rgba', rgba((128, 128, 255), spread=.05))
    put(d + 'plant.json', b'{"temp": [-5, 3, 22, 32], "rain": [150, 350, 1500, 3500], "kind": "grass", "height": 0.35, "radius": 0.16, "per_m2": 0.5, "blossom": [120, 220], "autumn": [0.3, 0.22, 0.1]}')
# ---- pressed pictures: every block one colour, all levels, layer by layer
def bc4(v):  # two ends that are the same
    b = np.zeros(v.shape + (8,), np.uint8); b[..., 0] = b[..., 1] = v; return b
def levels(size, make):
    o = []; s = size
    while s >= 1: o.append(make(max(1, (s + 3) // 4))); s //= 2
    return b''.join(o)
def small(a, n): k = a.shape[0] // n; return a[:n * k, :n * k].reshape(n, k, n, k).mean((1, 3))
def bc3(rgb, a):
    def make(n):
        t = small(a, n); c = np.clip(np.array(rgb) * (.72 + .56 * t[..., None]), 0, 255).astype(np.uint16)
        w = ((c[..., 0] >> 3) << 11 | (c[..., 1] >> 2) << 5 | c[..., 2] >> 3).astype('<u2')
        b = np.zeros((n, n, 16), np.uint8); b[..., :8] = bc4((t * 255).astype(np.uint8)); b[..., 8:12] = np.stack([w, w], -1).view(np.uint8); return b.tobytes()
    return make
def bc5(x, y): return lambda n: np.concatenate([bc4(np.clip(small(x, n) * 255, 0, 255).astype(np.uint8)), bc4(np.clip(small(y, n) * 255, 0, 255).astype(np.uint8))], -1).tobytes()
def pictures(folder, colours, size, sur):
    out = {'alb.bc3': [], 'nrm.bc5': [], 'sur.bc5': []}
    for c in colours:
        h = grain(size // 4, 32) * .5 + grain(size // 4, 128) * .5
        out['alb.bc3'].append(levels(size, bc3(c, h))); out['nrm.bc5'].append(levels(size, bc5(np.clip(.5 + (np.roll(h, 1, 1) - h), 0, 1), np.clip(.5 + (np.roll(h, 1, 0) - h), 0, 1))))
        out['sur.bc5'].append(levels(sur, bc5(.62 + .37 * h, np.full_like(h, .86))))
    for f, l in out.items(): put(f'{folder}/{f}', b''.join(l))
GROUND = {4: (86, 104, 46), 42: (228, 232, 240), 44: (106, 112, 80)}
for k in (0, 1, 2, 36): GROUND[k] = (92, 74, 52)
for k in (3, 28): GROUND[k] = (104, 80, 52)
for k in (5, 22, 23, 24): GROUND[k] = (142, 124, 82)
for k in (11, 12, 21, 27, 35, 38, 39): GROUND[k] = (176, 158, 122)
for k in (14, 16, 33): GROUND[k] = (82, 66, 50)
for k in (7, 8, 19, 29, 30, 31, 34, 37): GROUND[k] = (128, 114, 94)
ground = [GROUND.get(k, (122, 118, 110)) for k in range(45)]
pictures('assets/mat', ground, 2048, 1024)
tab = np.zeros((90, 4), '<f4'); tab[:45, :3] = (np.array(ground) / 255) ** 2.2; tab[:45, 3] = 2; tab[45:, 0] = .03
put('assets/mat/table.bin', tab)
# ---- debris: lumps and sticks (tools/props_mesh.py has the form)
rows, pts, corners = [], [], []; nv = ni = 0
def lump(size, n):
    a = np.linspace(-1, 1, n + 1); p, ix = [], []
    for ax in range(3):
        for s in (-1, 1):
            k = len(p)
            for i in a:
                for j in a: q = np.zeros(3); q[ax] = s; q[(ax + 1) % 3] = i; q[(ax + 2) % 3] = j; p.append(q / np.linalg.norm(q))
            for i in range(n):
                for j in range(n):
                    c = [k + i * (n + 1) + j, k + (i + 1) * (n + 1) + j, k + (i + 1) * (n + 1) + j + 1, k + i * (n + 1) + j + 1]
                    if s < 0: c.reverse()
                    ix += [c[0], c[1], c[2], c[0], c[2], c[3]]
    p = np.array(p); return p * np.array(size) + (0, size[1] * .7, 0), p, np.array(ix, '<u4')
for layer, (kind, size) in enumerate([(0, (.12, .02, .06)), (1, (.55, .03, .03)), (2, (1.6, .2, .2)), (3, (.4, .4, .4)), (4, (.3, .3, .3)), (5, (.6, .4, .5)), (6, (.15, .1, .12)), (7, (.9, .7, .8)), (8, (.1, .4, .1)), (9, (.1, .1, .1)), (10, (.15, .1, .15))]):
    ext = []
    for n in (8, 2):
        p, q, ix = lump(size, n); r = np.zeros(len(p), np.dtype([('p', '<f4', 3), ('u', '<f4', 2), ('n', 'i1', 4), ('l', 'u1', 4)]))
        r['p'] = p; r['u'] = q[:, :2] * .5 + .5; r['n'][:, :3] = np.rint(q * 127); r['l'][:, 0] = layer
        pts.append(r.tobytes()); corners.append((ix + nv).astype('<u4').tobytes()); ext += [ni, len(ix)]; nv += len(p); ni += len(ix)
    rows.append(struct.pack('<2I2f4If3I', layer, kind, float(np.hypot(size[0], size[2])), size[1] * 1.7, *ext, -size[1] * .3, 0, 0, 0))
put('assets/props/props.bin', struct.pack('<3I', len(rows), nv, ni) + b''.join(rows) + b''.join(pts) + b''.join(corners))
pictures('assets/props', [(100, 80, 60)] * 4 + [(70, 110, 40)] + [(120, 116, 108)] * 3 + [(70, 110, 40)] * 3, 2048, 2048)
print('stand-ins in', OUT)
