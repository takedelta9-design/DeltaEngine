# Packs the furniture and the items of three-assets (library_things/<id>/) into library/things: one table, one file of meshes, three of textures.
#   python tools/things.py
#   things.txt    a line for each: id|name|kind|size|kg|litres|kcal|solid|opens|stands|handle|grip|item|slots|lod0 first point, points, first index, indices|lod1 ...
#   mesh.bin      u32 points, u32 indices; points of 28 bytes (place 3 x f32, normal and tangent 4 x i8 each, uv 2 x f32), then the indices as u32
#   alb.bc7, nrm.bc5, sur.bc5   512 x 512, layer by layer, mip by mip: colour, normal, roughness and metalness
# What has not changed since the last time is taken from cache/things.
import hashlib, json, struct, sys
import numpy as np
from multiprocessing import Pool
from pathlib import Path
ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / 'tools'))
A = Path('D:/Dev/three-assets/library_things'); B = ROOT / 'library/things'; C = ROOT / 'cache/things'
N = 512

def mips(a, light):
    f = a.astype(np.float32) / 255
    if light: f = f ** 2.2
    l, n = [], a.shape[0]
    while n >= 4:
        l.append(((f ** (1 / 2.2) if light else f) * 255 + 0.5).clip(0, 255).astype(np.uint8))
        f = f.reshape(n // 2, 2, n // 2, 2, -1).mean((1, 3)); n //= 2
    return l
def pack(d):
    from skins_4k import bc5, bc7
    raw = [(d / f).read_bytes() for f in ('albedo.rgba', 'normal.rgba')]
    k = C / (d.name + '-' + hashlib.md5(raw[0] + raw[1]).hexdigest()[:12] + '.npz')
    if k.exists():
        return d.name, str(k)
    alb, nrm = [np.frombuffer(r, np.uint8).reshape(N, N, 4) for r in raw]
    out = [b''.join(bc7(m) for m in mips(alb[..., :3], True)), b''.join(bc5(m) for m in mips(nrm[..., :2], False)), b''.join(bc5(m) for m in mips(nrm[..., 2:], False))]
    np.savez(k, *[np.frombuffer(o, np.uint8) for o in out])
    return d.name, str(k)
def mesh(p):
    b = p.read_bytes(); assert b[:4] == b'BMH1', p
    nv, ni, np_ = struct.unpack('<3I', b[4:16]); at = 16 + np_ * 32
    v = np.frombuffer(b, np.uint8, nv * 40, at).reshape(nv, 40); i = np.frombuffer(b, np.uint32, ni, at + nv * 40)
    o = np.zeros((nv, 28), np.uint8); o[:, :20] = v[:, :20]
    o[:, 20:28] = (v[:, 20:24].copy().view(np.uint16).astype(np.float32) / 65535).astype(np.float32).view(np.uint8)
    return o, i
if __name__ == '__main__':
    B.mkdir(parents=True, exist_ok=True); C.mkdir(parents=True, exist_ok=True)
    need = ['thing.json', 'lod0.bin', 'lod1.bin', 'albedo.rgba', 'normal.rgba']
    L = [d for d in sorted(A.iterdir()) if all((d / f).exists() for f in need) and (d / 'albedo.rgba').stat().st_size == N * N * 4]
    with Pool(6) as p: tex = dict(p.map(pack, L, 2))
    V, I, rows, nv, ni = [], [], [], 0, 0
    for d in L:
        j = json.loads((d / 'thing.json').read_text('utf8'))
        part = []
        for f in ('lod0.bin', 'lod1.bin'):
            v, i = mesh(d / f); V.append(v); I.append(i)
            part.append('%d %d %d %d' % (nv, len(v), ni, len(i))); nv += len(v); ni += len(i)
        g = j.get('grip') or {}
        grip = ' '.join('%.4f' % x for x in (*g['at'], *g['along'], g['radius'])) if g else ''
        n = lambda k: '%g' % (j.get(k) or 0)
        flag = lambda k: '1' if j.get(k) else '0'
        slots = ' '.join('%.3f' % x for s in j.get('slots', []) for x in s)
        rows.append('|'.join([d.name, j['common'], j['kind'], ' '.join('%.4f' % x for x in j['size']), n('kg'), n('litres'), n('kcal'), flag('solid'), flag('opens'), j.get('stands', ''), flag('handle'), grip, j.get('item', ''), slots, *part, n('high')]))
    (B / 'things.txt').write_text('\n'.join(rows) + '\n', 'utf8', newline='\n')
    with open(B / 'mesh.bin', 'wb') as f:
        f.write(struct.pack('<2I', nv, ni)); [f.write(v.tobytes()) for v in V]; [f.write(i.astype(np.uint32).tobytes()) for i in I]
    for k, name in enumerate(['alb.bc7', 'nrm.bc5', 'sur.bc5']):
        with open(B / name, 'wb') as f:
            for d in L: f.write(np.load(tex[d.name])['arr_%d' % k].tobytes())
    print(len(L), 'things,', nv, 'points,', ni // 3, 'triangles,', sum((B / n).stat().st_size for n in ['alb.bc7', 'nrm.bc5', 'sur.bc5']) >> 20, 'MB of textures')
