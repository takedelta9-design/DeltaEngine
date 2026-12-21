# Packs the folders that are not in the repository (assets, library) into zips for the people who work on the game.
#   python tools/pack_assets.py [folder]        default: ../DeltaEngine-assets
# Each zip stands alone and stays under 2 GB. All of them are unpacked into the folder of the repository, so that assets/ and library/ lie beside src/.
# Left out: what no program reads any more (backups, preview sheets), the packs of recorded movements the game's own moves.bin was made of (no licence
# file beside them), and fsr/ (AMD's licence text has to go with it, and it is not here; the game runs without).
import hashlib, os, re, sys, zipfile
from multiprocessing import Pool
from pathlib import Path
ROOT = Path(__file__).resolve().parent.parent
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT.parent / 'DeltaEngine-assets'
SKIP = re.compile(r'(\.bak|\.part|\.tmp|/sheet[^/]*\.png|/people\.html|/motion_[^/]*|/downloads\.csv|/AGENT_RULES\.md)$')
MOST = 1_900_000_000        # of a zip
def group(f):
    if f.startswith('assets/cc0/'): return 'sources'      # the untouched scans: only the baking tools read them
    if f.startswith('assets/'): return 'assets'
    # apart from each other, so that only what changed has to be uploaded again
    return 'library-' + (f.split('/')[1] if f.startswith(('library/trees/', 'library/things/')) else 'plants-birds-animals')
def pack(job):
    name, files = job
    to = OUT / name; part = to.with_suffix('.part'); lines = []
    with zipfile.ZipFile(part, 'w', zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        for f in files:
            data = (ROOT / f).read_bytes()
            lines.append(hashlib.sha256(data).hexdigest() + '  ' + f)
            z.writestr(zipfile.ZipInfo(f, (2026, 12, 21, 0, 0, 0)), data, zipfile.ZIP_STORED if f.endswith(('.png', '.jpg')) else zipfile.ZIP_DEFLATED)
    os.replace(part, to)
    return name, len(files), to.stat().st_size, lines
if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    G = {}
    for top in ('assets', 'library'):
        for d, _, fs in os.walk(ROOT / top):
            for n in fs:
                f = (Path(d) / n).relative_to(ROOT).as_posix()
                if not SKIP.search('/' + f): G.setdefault(group(f), []).append(f)
    # by size on the disk, with a guess of how much smaller it gets, so that no zip grows past the limit
    jobs = []
    for g, fs in sorted(G.items()):
        fs.sort(); cur, size = [], 0; parts = [cur]
        for f in fs:
            s = (ROOT / f).stat().st_size
            s = int(s * (0.62 if f.endswith('.rgba') else 1.0))
            if cur and size + s > MOST: cur, size = [], 0; parts.append(cur)
            cur.append(f); size += s
        for i, p in enumerate(parts): jobs.append((f'DeltaEngine-{g}' + (f'-{i + 1}' if len(parts) > 1 else '') + '.zip', p))
    with Pool(5) as p: done = p.map(pack, jobs, 1)
    with open(OUT / 'files.sha256', 'w', encoding='utf8', newline='\n') as f:
        for *_, l in done: f.write('\n'.join(l) + '\n')
    for n, k, s, _ in done: print(f'{n}: {k} files, {s / 1e6:.0f} MB', '' if s < 2 ** 31 else '  OVER 2 GB')
