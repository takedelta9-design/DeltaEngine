# Downloads the CC0 wall and roof scans from Poly Haven (https://polyhaven.com/license) that tools/bake_walls.py packs for the engine.
# Every file is checked against the md5 the site publishes; files already here are kept. Also writes assets/walls.json: per layer
# the scan, its width in metres on the wall or roof (as photographed) and its authors. A scan that cannot be had is reported and the
# layer's second one is tried; a layer with neither is left out, and bake_walls.py will name it.
# Run:  python tools/fetch_walls.py
import json, os
from concurrent.futures import ThreadPoolExecutor
from fetch_materials import MAPS, OUT, fetch, get
HERE = os.path.dirname(os.path.abspath(__file__))
# (layer, relief in metres from its lowest to its highest point, then the scan and its fallback as (scan, quarter turns))
# Turns are anticlockwise. The top of the baked image is up on the wall, towards the ridge on a roof: boards, straw and the ribs
# of the iron run vertically, courses of brick, stone, slate and tile horizontally. Give 1 to a scan that lies the other way.
LAYERS = [
    ('BRICK',   0.012, ('red_brick_03', 0), ('red_bricks_04', 0)),                   # 0
    ('PLASTER', 0.006, ('white_plaster_02', 0), ('plastered_wall_02', 0)),           # 1
    ('BOARDS',  0.015, ('old_planks_02', 0), ('weathered_planks', 0)),               # 2
    ('STONE',   0.05,  ('stone_brick_wall_001', 0), ('rustic_stone_wall_02', 0)),    # 3
    ('SLATE',   0.02,  ('roof_slates_02', 0), ('roof_slates_03', 0)),                # 4
    ('TILE',    0.05,  ('clay_roof_tiles_02', 0), ('clay_roof_tiles_03', 0)),        # 5
    ('THATCH',  0.06,  ('thatch_roof_angled', 0), ('reed_roof_04', 0)),              # 6
    ('TIN',     0.02,  ('corrugated_iron_02', 0), ('corrugated_iron_03', 0)),        # 7
]
def scan(name):   # the download jobs of one scan; raises if the id is wrong or a map the bake needs is missing
    f = json.loads(get('https://api.polyhaven.com/files/' + name))
    jobs = []
    for key, (short, ext) in MAPS.items():
        if key not in f:
            assert key == 'AO', 'no %s map' % key
            continue
        e = f[key]['2k'].get(ext) or f[key]['2k']['jpg']
        jobs.append((e['url'], e['md5'], os.path.join(OUT, name, short + os.path.splitext(e['url'])[1])))
    return jobs
if __name__ == '__main__':
    info = json.loads(get('https://api.polyhaven.com/assets?type=textures'))
    table, files, n = [], 0, 0
    with ThreadPoolExecutor(8) as pool:
        for i, (layer, relief, *scans) in enumerate(LAYERS):
            for name, turns in scans:
                try:
                    jobs = scan(name)
                    a = info[name]
                    metres = round(a['dimensions'][turns % 2] / 1000, 2)
                    os.makedirs(os.path.join(OUT, name), exist_ok=True)
                    n += sum(pool.map(fetch, jobs))
                except Exception as err:
                    print('%s: could not get %r: %r' % (layer, name, err))
                    continue
                files += len(jobs)
                table.append({'layer': i, 'name': layer, 'scan': name, 'turns': turns, 'metres': metres, 'relief': relief,
                              'authors': sorted(a['authors']), 'licence': 'CC0', 'page': 'https://polyhaven.com/a/' + name})
                break
            else:
                print('%s: NO SCAN, fix its ids in tools/fetch_walls.py' % layer)
    json.dump(table, open(os.path.join(HERE, '..', 'assets', 'walls.json'), 'w', newline='\n'), indent=1)
    print(files, 'files,', n // 1000000, 'MB downloaded')
    raise SystemExit(len(table) < len(LAYERS))
