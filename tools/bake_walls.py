# Packs the wall and roof materials into three block-compressed texture-array files with full mip chains (layer by layer, mip by
# mip), laid out as tools/bake_materials.py lays out the ground. The top of every image is up (towards the ridge on a roof).
#   assets/walls/alb.bc3 : 1024, BC3  rgb = albedo (sRGB), a = height
#   assets/walls/nrm.bc5 : 1024, BC5  normal x,y (OpenGL), z is rebuilt in the shader
#   assets/walls/sur.bc5 : 512,  BC5  roughness, ambient occlusion
#   assets/walls/table.bin : f32, per layer (mean linear albedo rgb, tile width in metres), then per layer (relief in metres, 0, 0, 0)
# Run:  python tools/fetch_walls.py      (once: downloads the CC0 scans to assets/cc0)
#       python tools/bake_walls.py
import json, os, numpy as np
from multiprocessing import Pool
import bake_materials as bm
from bake_materials import to_lin, to_srgb, down, blocks, bc4, bc1
HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', 'assets', 'walls')
JSON = os.path.join(HERE, '..', 'assets', 'walls.json')
NAMES = ['BRICK', 'PLASTER', 'BOARDS', 'STONE', 'SLATE', 'TILE', 'THATCH', 'TIN']
SIZE = 1024
bm.SIZE = SIZE      # bm.load resizes to this; set on import so that the worker processes have it too
def load(t, kind, mode):
    a = bm.load(t['scan'], kind, mode)
    return None if a is None else np.rot90(a, t['turns']).copy()
def layer(t):
    col, hgt, nrm, rgh = [load(t, k, m) for k, m in (('diff', 'RGB'), ('disp', 'L'), ('nor', 'RGB'), ('rough', 'L'))]
    assert not any(a is None for a in (col, hgt, nrm, rgh)), '%s: maps of %s missing, run tools/fetch_walls.py' % (t['name'], t['scan'])
    col = to_lin(col)
    lo, hi = np.percentile(hgt, 0.3), np.percentile(hgt, 99.7)
    hgt = np.clip((hgt - lo) / max(hi - lo, 1e-3), 0, 1)
    nrm = nrm[:, :, :2]
    for _ in range(t['turns'] % 4):   # the vectors turn with the picture: a quarter anticlockwise is (x, y) -> (-y, x)
        nrm = np.dstack([1 - nrm[:, :, 1], nrm[:, :, 0]])
    ao = load(t, 'ao', 'L')
    if ao is None:   # no AO map: the hollows of the height map stand in for it
        ao = np.clip(0.55 + 0.9 * hgt, 0, 1)
    mean = col.mean(axis=(0, 1))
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
    # boards and ribs standing upright tilt the normals sideways (x) more than up and down (y)
    lying = t['name'] in ('BOARDS', 'TIN') and nrm[:, :, 1].std() > nrm[:, :, 0].std()
    return out, mean, lying
if __name__ == '__main__':
    table = {t['name']: t for t in json.load(open(JSON))} if os.path.exists(JSON) else {}
    for name in NAMES:
        if name not in table:
            raise SystemExit('layer %d %s is missing from assets/walls.json, run tools/fetch_walls.py' % (NAMES.index(name), name))
    table = [table[name] for name in NAMES]
    for t in table:
        for k in ('diff', 'disp', 'nor', 'rough'):
            if not bm.glob.glob(os.path.join(bm.SRC, t['scan'], k + '.*')):
                raise SystemExit('layer %s is missing its %s map (%s), run tools/fetch_walls.py' % (t['name'], k, t['scan']))
    os.makedirs(OUT, exist_ok=True)
    fs = [open(os.path.join(OUT, f), 'wb') for f in ('alb.bc3', 'nrm.bc5', 'sur.bc5')]
    means = []
    with Pool(6) as pool:
        for t, (out, mean, lying) in zip(table, pool.imap(layer, table)):
            for f, b in zip(fs, out):
                f.write(b)
            means.append(mean)
            print(t['layer'], t['name'], t['scan'], mean.round(3), flush=True)
            if lying:
                print('  WARNING: %s seems to lie sideways, check its quarter turns in tools/fetch_walls.py' % t['name'])
    tab = [[*m, t['metres']] for m, t in zip(means, table)] + [[t['relief'], 0, 0, 0] for t in table]
    np.array(tab, dtype='<f4').tofile(os.path.join(OUT, 'table.bin'))
