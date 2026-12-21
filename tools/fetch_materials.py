# Downloads the CC0 ground scans from Poly Haven (https://polyhaven.com/license) that tools/bake_materials.py packs for the engine.
# Every file is checked against the md5 the site publishes; files already here are kept. Also writes assets/materials.json: per layer
# the scan, its real width in metres (as photographed, so the engine can show it at life size) and its authors.
# Run:  python tools/fetch_materials.py
import hashlib, json, os, urllib.request
from concurrent.futures import ThreadPoolExecutor
HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', 'assets', 'cc0')
# layer order = the M_ constants in src/ground.wgsl. (scan, relief in metres from its lowest to its highest point)
LAYERS = [
    ('forest_ground_04', 0.07),            # 0  LOAM    forest floor, soil and twigs
    ('forrest_ground_03', 0.04),           # 1  SOIL    bare brown soil
    ('forest_leaves_03', 0.06),            # 2  HUMUS   old leaf litter
    ('forest_leaves_04', 0.05),            # 3  NEEDLE  conifer litter
    ('leafy_grass', 0.07),                 # 4  GRASS   green turf
    ('dry_ground_rocks', 0.06),            # 5  YELLOW  dry ground with stones
    ('rocks_ground_08', 0.10),             # 6  ERODED  washed-out stony soil
    ('rocky_trail', 0.07),                 # 7  TRAIL
    ('rocks_ground_09', 0.06),             # 8  GRAVEL  grey stony ground
    ('gray_rocks', 0.12),                  # 9  SCREE   angular broken rock
    ('red_mud_stones', 0.05),              # 10 RUBBLE  red earth with stones
    ('dense_sand', 0.04),                  # 11 DUNE
    ('sand_01', 0.03),                     # 12 BEACH
    ('ganges_river_pebbles', 0.09),        # 13 PEBBLE
    ('brown_mud_02', 0.05),                # 14 MUD
    ('red_dirt_mud_01', 0.03),             # 15 CLAY
    ('brown_mud_03', 0.07),                # 16 BOG
    ('gravel_stones', 0.04),               # 17 ASH     black stones
    ('mud_cracked_dry_riverbed_002', 0.07),  # 18 CRACK
    ('sandy_gravel_02', 0.02),             # 19 SAND
    ('terrain_red_01', 0.04),              # 20 CLAY2
    ('damp_sand', 0.05),                   # 21 DUNE2
    ('dry_ground_01', 0.03),               # 22 DRIED
    ('dirt_floor', 0.05),                  # 23 HARD
    ('withered_grass', 0.06),              # 24 STRAW   dead, sun-bleached grass
    ('dry_river_pebbles', 0.10),           # 25 WASH
    ('rocks_ground_03', 0.08),             # 26 FROCK
    ('gravelly_sand', 0.03),               # 27 DSAND
    ('leaves_forest_ground', 0.05),        # 28 PATH    autumn leaves
    ('pebble_ground_01', 0.03),            # 29 DUSTY
    ('sandy_gravel', 0.02),                # 30 RIPPLE
    ('park_sand', 0.05),                   # 31 FOOT    trampled sand
    ('rocks_ground_01', 0.10),             # 32 LOOSE
    ('river_small_rocks', 0.10),           # 33 PUDDLE  stream bed
    ('forrest_sand_01', 0.05),             # 34 PACKED
    ('coast_sand_03', 0.04),               # 35 PITTED
    ('brown_mud_leaves_01', 0.05),         # 36 FDIRT   leaves, moss and mud
    ('dry_mud_field_001', 0.09),           # 37 RUT     clods
    ('coast_sand_04', 0.04),               # 38 WAVY
    ('floor_pebbles_01', 0.04),            # 39 YSAND
    # not chosen by weight: cliffs, snow, and two aerial scans that carry the variation between 5 and 100 m
    ('rock_face_03', 0.18),                # 40 CLIFF
    ('rock_face', 0.16),                   # 41 CLIFF_RED
    ('snow_02', 0.06),                     # 42 SNOW
    ('aerial_rocks_02', 0.0),              # 43 MACRO_ROCK
    ('aerial_grass_rock', 0.0),            # 44 MACRO_GRASS
]
MAPS = {'Diffuse': ('diff', 'jpg'), 'nor_gl': ('nor', 'jpg'), 'Rough': ('rough', 'jpg'), 'AO': ('ao', 'jpg'), 'Displacement': ('disp', 'png')}
def get(url):
    # no identifying details: a generic client name only
    return urllib.request.urlopen(urllib.request.Request(url, headers={'User-Agent': 'texture-fetch/1.0'}), timeout=180).read()
def fetch(job):
    url, md5, path = job
    if os.path.exists(path) and hashlib.md5(open(path, 'rb').read()).hexdigest() == md5:
        return 0
    assert url.startswith('https://dl.polyhaven.org/'), url
    data = get(url)
    assert hashlib.md5(data).hexdigest() == md5, 'bad checksum: ' + url
    open(path, 'wb').write(data)
    return len(data)
if __name__ == '__main__':
    info = json.loads(get('https://api.polyhaven.com/assets?type=textures'))
    with ThreadPoolExecutor(8) as pool:
        files = list(pool.map(lambda l: json.loads(get('https://api.polyhaven.com/files/' + l[0])), LAYERS))
        jobs, table = [], []
        for i, ((name, relief), f) in enumerate(zip(LAYERS, files)):
            os.makedirs(os.path.join(OUT, name), exist_ok=True)
            for key, (short, ext) in MAPS.items():
                if key not in f:
                    print('no', key, 'map:', name)
                    continue
                e = f[key]['2k'].get(ext) or f[key]['2k']['jpg']
                jobs.append((e['url'], e['md5'], os.path.join(OUT, name, short + os.path.splitext(e['url'])[1])))
            table.append({'layer': i, 'scan': name, 'metres': round(info[name]['dimensions'][0] / 1000, 2), 'relief': relief,
                          'authors': sorted(info[name]['authors']), 'licence': 'CC0', 'page': 'https://polyhaven.com/a/' + name})
        n = sum(pool.map(fetch, jobs))
    json.dump(table, open(os.path.join(HERE, '..', 'assets', 'materials.json'), 'w', newline='\n'), indent=1)
    print(len(jobs), 'files,', n // 1000000, 'MB downloaded')
