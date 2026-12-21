# Downloads the CC0 scans used for leaves (ambientcg.com) and for the things on the forest floor (polyhaven.com).
#   python -I tools/fetch_scans.py        leaves -> ../treegen/assets/leaf/<set>/   props -> assets/cc0/props/<name>/
# Files that are already there with the right size are skipped. Nothing that is downloaded is run; zips are read member by member.
import hashlib, io, json, os, sys, urllib.request, zipfile
from concurrent.futures import ThreadPoolExecutor
ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
LEAF = os.path.join(ROOT, '..', 'treegen', 'assets', 'leaf')
PROP = os.path.join(ROOT, 'assets', 'cc0', 'props')
LEAVES = ['LeafSet002', 'LeafSet005', 'LeafSet010', 'LeafSet014', 'LeafSet016', 'LeafSet018', 'LeafSet019', 'LeafSet024']
PROPS = ['bark_debris_01', 'dry_branches_medium_01', 'dead_tree_trunk', 'dead_tree_trunk_02', 'tree_stump_01', 'tree_stump_02', 'fern_02',
         'rock_moss_set_01', 'rock_moss_set_02', 'boulder_01', 'nettle_plant', 'dandelion_01', 'weed_plant_02', 'shrub_04']
TWIGS = ['pine_sapling_small', 'fir_sapling']      # source of the needle sprays (tools/conifer_sprigs.py)
def get(u):
    with urllib.request.urlopen(urllib.request.Request(u, headers={'User-Agent': 'texture-fetch/1.0'}), timeout=180) as r:
        return r.read()
def leaf(s):
    d = os.path.join(LEAF, s)
    if os.path.isdir(d) and len(os.listdir(d)) >= 3:
        return s + ' there'
    z = zipfile.ZipFile(io.BytesIO(get(f'https://ambientcg.com/get?file={s}_2K-JPG.zip')))
    os.makedirs(d, exist_ok=True)
    for m in z.namelist():
        b = os.path.basename(m)
        kind = os.path.splitext(b)[0].split('_')[-1]
        if b.lower().endswith('.jpg') and kind in ('Color', 'Opacity', 'NormalGL', 'Roughness', 'Displacement'):
            open(os.path.join(d, kind + '.jpg'), 'wb').write(z.read(m))
    return s + ' ' + ' '.join(os.listdir(d))
def prop(n):
    j = json.loads(get(f'https://api.polyhaven.com/files/{n}'))
    g = j['gltf']['2k']['gltf']
    todo = [(f'{n}.gltf', g)] + list(g['include'].items())
    for k in j:         # the cut-out masks of plants are not part of the glTF
        if k.lower().endswith('alpha'):
            f = j[k]['2k']['png']
            todo.append(('textures/' + f['url'].rsplit('/', 1)[1], f))
    d, total = os.path.join(PROP, n), 0
    for rel, f in todo:
        p = os.path.normpath(os.path.join(d, rel))
        if not p.startswith(d + os.sep):
            raise ValueError('path outside the folder: ' + rel)
        total += f['size']
        if os.path.exists(p) and os.path.getsize(p) == f['size']:
            continue
        b = get(f['url'])
        if hashlib.md5(b).hexdigest() != f['md5']:
            raise ValueError('checksum differs: ' + rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        open(p, 'wb').write(b)
    return f'{n} {total / 1e6:.1f} MB: ' + ' '.join(r for r, _ in todo)
if __name__ == '__main__':
    with ThreadPoolExecutor(4) as ex:
        jobs = [ex.submit(leaf, s) for s in LEAVES] + [ex.submit(prop, n) for n in PROPS] + [ex.submit(prop, n) for n in TWIGS]
        for j in jobs:
            try:
                print(j.result(), flush=True)
            except Exception as e:
                print('FAILED', e, flush=True)
