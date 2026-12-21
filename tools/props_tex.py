# Packs the textures of the debris, rocks and plants into block-compressed arrays, one layer per scan, in the order of tools/props_mesh.py.
#   python tools/props_tex.py      -> assets/props/alb.bc3 (albedo; cut-out of plants, height of the rest), nrm.bc5 (normal xy), sur.bc5 (roughness, occlusion), all 2048
import glob, os, re, sys
import numpy as np
from multiprocessing import Pool
from PIL import Image
from scipy import ndimage as nd
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from bake_materials import bc1, bc4, blocks, down, to_lin, to_srgb
SRC, OUT = os.path.join(HERE, '..', 'assets', 'cc0', 'props'), os.path.join(HERE, '..', 'assets', 'props')
SCANS = re.findall(r"\('(\w+)', \d+,", open(os.path.join(HERE, 'props_mesh.py')).read())
N = 2048
def load(s, kind, mode):
    p = glob.glob(os.path.join(SRC, s, 'textures', '*_%s_2k.*' % kind))
    return np.asarray(Image.open(p[0]).convert(mode).resize((N, N)), np.float32) / 255 if p else None
# a height map from the normal map: the surface whose slopes fit it best (least squares, in frequency space). Wide shapes are left out,
# the mesh has those. 0 to 1 spans 24 texels, crests at 1 (PREL_UV in props.wgsl)
def height(n):
    x, y = n[..., 0] * 2 - 1, n[..., 1] * 2 - 1; z = np.sqrt(np.clip(1 - x * x - y * y, 0.09, 1))
    gx, gy = np.fft.rfft2(-x / z), np.fft.rfft2(y / z)          # the green channel points up the picture, rows run down
    fx, fy = np.fft.rfftfreq(N)[None] * 2 * np.pi, np.fft.fftfreq(N)[:, None] * 2 * np.pi
    f2 = fx * fx + fy * fy; f2[0, 0] = 1; low = 2 * np.pi / 160
    h = np.fft.irfft2(-1j * (fx * gx + fy * gy) / f2 * (1 - np.exp(-f2 / (low * low))), (N, N))
    return (0.5 + 0.5 * np.tanh((h - np.median(h)) / 9.0)).astype(np.float32)
def layer(s):
    c, al, n, arm = to_lin(load(s, 'diff', 'RGB')), load(s, 'alpha', 'L'), load(s, 'nor_gl', 'RGB')[..., :2], load(s, 'arm', 'RGB')
    ro = arm[..., 1] if arm is not None else load(s, 'rough', 'L'); ao = arm[..., 0] if arm is not None else np.ones((N, N), np.float32)
    solid = al is None
    if solid: al = 0.5 + 0.5 * height(n)
    else:      # the colour of the leaf runs on past its edge
        ix = nd.distance_transform_edt(al < 0.85, return_distances=False, return_indices=True); c, n, ro, ao = c[tuple(ix)], n[tuple(ix)], ro[tuple(ix)], ao[tuple(ix)]
    out = [b'', b'', b'']; mean = c.mean((0, 1)) if solid else (c * al[..., None]).sum((0, 1)) / al.sum()
    a, m, r = np.dstack([c, al]), n, np.dstack([ro, ao]); cover = (al > 0.5).mean()
    while True:
        ab = a
        if not solid and a.shape[0] >= 8:       # small mips would thin the leaves out: alpha is lifted until as much passes the cut as at full size
            t = np.quantile(a[..., 3], 1 - cover); k = np.clip(0.5 / max(t, 0.05), 1, 2.5); ab = np.dstack([a[..., :3], np.clip(a[..., 3] * k, 0, 1)])
        b = blocks(ab); out[0] += np.concatenate([bc4(b[:, :, 3]), bc1(to_srgb(b[:, :, :3]).astype(np.float32))], 1).tobytes()
        for i, x in ((1, m), (2, r)): b = blocks(x); out[i] += np.concatenate([bc4(b[:, :, 0]), bc4(b[:, :, 1])], 1).tobytes()
        if a.shape[0] == 1: break
        a, m, r = down(a), down(m), down(r)
    return out, (s, mean.round(3), 'cover %.2f' % cover)
if __name__ == '__main__':
    fs = [open(os.path.join(OUT, f), 'wb') for f in ('alb.bc3', 'nrm.bc5', 'sur.bc5')]
    with Pool(5) as p:
        for o, info in p.imap(layer, SCANS):
            print(*info, flush=True)
            for f, b in zip(fs, o): f.write(b)
