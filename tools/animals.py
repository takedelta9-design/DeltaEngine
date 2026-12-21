# brings the animals of three-assets (library_animals, FORMAT.md there) into library/animals, their sheets half as wide.   python tools/animals.py [name ...]
import numpy as np, shutil, sys
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
A = Path('D:/Dev/three-assets/library_animals'); B = Path(__file__).resolve().parent.parent / 'library/animals'
def half(p, light):
    a = np.fromfile(p, np.uint8); s = int((a.size // 4) ** 0.5); a = a.reshape(s, s, 4)
    while s > 1024:
        f = a.astype(np.float32) / 255
        if light: f[..., :3] = f[..., :3] ** 2.2
        w = f[..., 3:4] + 1e-3 if light else np.ones_like(f[..., 3:4])
        q = lambda x: x[::2, ::2] + x[1::2, ::2] + x[::2, 1::2] + x[1::2, 1::2]
        c = q(f[..., :3] * w) / q(w); al = q(f[..., 3:4]) / 4
        if light: c = c ** (1 / 2.2)
        a = (np.concatenate([c, al], 2) * 255 + 0.5).clip(0, 255).astype(np.uint8); s //= 2
    return a
def one(d):
    o = B / d.name; o.mkdir(parents=True, exist_ok=True)
    for f in ['animal.json', 'bones.bin', 'clips.bin', 'lod0.bin', 'lod1.bin', 'lod2.bin', 'far.rgba', 'far_normal.rgba']: shutil.copyfile(d / f, o / f)
    half(d / 'albedo.rgba', True).tofile(o / 'albedo.rgba'); half(d / 'normal.rgba', False).tofile(o / 'normal.rgba')
    return d.name
if __name__ == '__main__':
    L = [d for d in sorted(A.iterdir()) if (d / 'animal.json').exists() and (len(sys.argv) < 2 or d.name in sys.argv[1:])]
    B.mkdir(parents=True, exist_ok=True); shutil.copyfile(A / 'FORMAT.md', B / 'FORMAT.md')
    with ThreadPoolExecutor(3) as e: print(len(list(e.map(one, L))), 'animals')
