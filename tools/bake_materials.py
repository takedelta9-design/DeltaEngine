# Packs the ground materials into three block-compressed texture-array files with full mip chains (layer by layer, mip by mip).
#   assets/mat/alb.bc3 : 2048, BC3  rgb = albedo (sRGB), a = height
#   assets/mat/nrm.bc5 : 2048, BC5  normal x,y (OpenGL), z is rebuilt in the shader
#   assets/mat/sur.bc5 : 1024, BC5  roughness, ambient occlusion
#   assets/mat/table.bin : f32, per layer (mean linear albedo rgb, tile width in metres), then per layer (relief in metres, 0, 0, 0)
# Run:  python tools/fetch_materials.py      (once: downloads the CC0 scans to assets/cc0)
#       python tools/bake_materials.py       (about a minute)
import glob, json, os, numpy as np
from multiprocessing import Pool
from PIL import Image
HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, '..', 'assets', 'cc0')
OUT = os.path.join(HERE, '..', 'assets', 'mat')
SIZE = 2048
_J = os.path.join(HERE, '..', 'assets', 'materials.json')
# bake_walls.py imports the functions below, also where the ground scans were never fetched
TABLE = json.load(open(_J)) if __name__ == '__main__' or os.path.exists(_J) else []
LAYERS = [t['scan'] for t in TABLE]
def load(name, kind, mode):
    p = glob.glob(os.path.join(SRC, name, kind + '.*'))
    if not p:
        return None
    im = Image.open(p[0])
    if im.mode.startswith('I'):      # 16-bit height
        a = np.asarray(im, dtype=np.float32) / 65535.0
        return np.asarray(Image.fromarray(a, 'F').resize((SIZE, SIZE), Image.LANCZOS)) if a.shape != (SIZE, SIZE) else a
    return np.asarray(im.convert(mode).resize((SIZE, SIZE), Image.LANCZOS), dtype=np.float32) / 255.0
def to_lin(a):
    return np.where(a <= 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4).astype(np.float32)
def to_srgb(a):
    a = np.clip(a, 0, 1)
    return np.where(a <= 0.0031308, a * 12.92, 1.055 * a ** (1 / 2.4) - 0.055)
def down(a):   # 2x2 box
    return (a[0::2, 0::2] + a[1::2, 0::2] + a[0::2, 1::2] + a[1::2, 1::2]) * 0.25
def blocks(a):   # h,w[,c] -> n,16[,c]; mips smaller than a block are repeated to fill it
    a = a.reshape(a.shape[0], a.shape[1], -1)
    if a.shape[0] < 4:
        k = 4 // a.shape[0]
        a = np.tile(a, (k, k, 1))
    h, w, c = a.shape
    return a.reshape(h // 4, 4, w // 4, 4, c).transpose(0, 2, 1, 3, 4).reshape(-1, 16, c)
def bc4(v):   # n,16 in 0..1 -> n,8 bytes
    v = np.clip(v * 255.0, 0, 255)
    hi = np.clip(np.ceil(v.max(1)), 1, 255)
    lo = np.minimum(np.floor(v.min(1)), hi - 1)      # hi > lo selects the 8-level mode
    k = np.rint((hi[:, None] - v) / (hi - lo)[:, None] * 7).clip(0, 7).astype(np.uint64)
    code = np.where(k == 0, 0, np.where(k == 7, 1, k + 1)).astype(np.uint64)
    bits = hi.astype(np.uint64) | (lo.astype(np.uint64) << np.uint64(8))
    for i in range(16):
        bits |= code[:, i] << np.uint64(16 + 3 * i)
    return bits.astype('<u8').view(np.uint8).reshape(-1, 8)
def q565(c):
    r = np.rint(c * np.array([31, 63, 31], np.float32)).clip(0, [31, 63, 31]).astype(np.uint32)
    return (r[:, 0] << 11) | (r[:, 1] << 5) | r[:, 2], r / np.array([31, 63, 31], np.float32)
def bc1(v):   # n,16,3 in 0..1 -> n,8 bytes (four-colour mode, as BC3 always reads it)
    m = v.mean(1, keepdims=True)
    d = v - m
    cov = np.einsum('nij,nik->njk', d, d)
    ax = np.ones((len(v), 3), np.float32)
    for _ in range(6):
        ax = np.einsum('njk,nk->nj', cov, ax)
        ax /= np.maximum(np.linalg.norm(ax, axis=1, keepdims=True), 1e-9)
    t = np.einsum('nij,nj->ni', d, ax)
    a = m[:, 0] + ax * t.max(1, keepdims=True)
    b = m[:, 0] + ax * t.min(1, keepdims=True)
    wt = np.array([1, 0, 2 / 3, 1 / 3], np.float32)
    best = None
    for it in range(3):
        ca, fa = q565(np.clip(a, 0, 1))
        cb, fb = q565(np.clip(b, 0, 1))
        pal = fa[:, None] * wt[None, :, None] + fb[:, None] * (1 - wt)[None, :, None]
        e = ((v[:, :, None] - pal[:, None]) ** 2).sum(3)
        idx = e.argmin(2)
        err = e.min(2).sum(1)
        if best is None:
            best = [ca, cb, idx, err]
        else:
            k = err < best[3]
            best = [np.where(k, ca, best[0]), np.where(k, cb, best[1]), np.where(k[:, None], idx, best[2]), np.where(k, err, best[3])]
        # least-squares endpoints for the chosen indices
        w = wt[idx]
        aa, bb, ab = (w * w).sum(1), ((1 - w) ** 2).sum(1), (w * (1 - w)).sum(1)
        x, y = np.einsum('ni,nij->nj', w, v), np.einsum('ni,nij->nj', 1 - w, v)
        det = aa * bb - ab * ab
        ok = (np.abs(det) > 1e-4)[:, None]
        dd = np.where(np.abs(det) > 1e-4, det, 1)[:, None]
        a = np.where(ok, (x * bb[:, None] - y * ab[:, None]) / dd, a)
        b = np.where(ok, (y * aa[:, None] - x * ab[:, None]) / dd, b)
    ca, cb, idx, _ = best
    bits = ca.astype(np.uint64) | (cb.astype(np.uint64) << np.uint64(16))
    for i in range(16):
        bits |= idx[:, i].astype(np.uint64) << np.uint64(32 + 2 * i)
    return bits.astype('<u8').view(np.uint8).reshape(-1, 8)
def layer(li):
    name = LAYERS[li]
    col = to_lin(load(name, 'diff', 'RGB'))
    hgt = load(name, 'disp', 'L')
    # stretch the height to the full range so height blending behaves the same for every material
    lo, hi = np.percentile(hgt, 0.3), np.percentile(hgt, 99.7)
    hgt = np.clip((hgt - lo) / max(hi - lo, 1e-3), 0, 1)
    nrm = load(name, 'nor', 'RGB')[:, :, :2]
    rgh = load(name, 'rough', 'L')
    ao = load(name, 'ao', 'L')
    if ao is None:   # no AO map: the hollows of the height map stand in for it
        ao = np.clip(0.55 + 0.9 * hgt, 0, 1)
    mean = col.mean(axis=(0, 1))
    txt = (mean, nrm.mean(axis=(0, 1)) * 2 - 1)
    out = [b'', b'', b'']
    a, n, s = np.dstack([col, hgt]), nrm, np.dstack([rgh, ao])
    while True:
        ab = blocks(a)
        out[0] += np.concatenate([bc4(ab[:, :, 3]), bc1(to_srgb(ab[:, :, :3]).astype(np.float32))], 1).tobytes()
        nb = blocks(n)
        out[1] += np.concatenate([bc4(nb[:, :, 0]), bc4(nb[:, :, 1])], 1).tobytes()
        if a.shape[0] < SIZE:
            sb = blocks(s)
            out[2] += np.concatenate([bc4(sb[:, :, 0]), bc4(sb[:, :, 1])], 1).tobytes()
        if a.shape[0] == 1:
            break
        a, n, s = down(a), down(n), down(s)
    return out, txt
if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    fs = [open(os.path.join(OUT, f), 'wb') for f in ('alb.bc3', 'nrm.bc5', 'sur.bc5')]
    means, tilts = [], []
    with Pool(6) as pool:
        for li, (out, mean) in enumerate(pool.imap(layer, range(len(LAYERS)))):
            for f, b in zip(fs, out):
                f.write(b)
            means.append(mean[0])
            tilts.append(mean[1])
            print(li, LAYERS[li], mean[0].round(3), flush=True)
    tab = [[*m, t['metres']] for m, t in zip(means, TABLE)] + [[t['relief'], *n, 0] for n, t in zip(tilts, TABLE)]
    np.array(tab, dtype='<f4').tofile(os.path.join(OUT, 'table.bin'))
