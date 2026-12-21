# Reads the tables of LIVING_WORLD.md and says where a cycle has a gap. Changes nothing.   python docs/living_world_check.py
import re, os, sys
sys.stdout.reconfigure(encoding='utf-8')
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
text = open(os.path.join(root, 'docs', 'LIVING_WORLD.md'), encoding='utf-8').read()
bad = []
def wrong(s): bad.append(s)
tables, title, rows = {}, '', None
for l in text.splitlines() + ['']:
    if l.startswith('#'): title = l.lstrip('# ').split(' (')[0]
    if l.startswith('|'):
        c = [x.strip() for x in l.strip().strip('|').split('|')]
        if rows is None: rows, head = [], c
        elif not set(l) <= set('|- '):
            if len(c) != len(head): wrong(f'{title}: {c[0]} has {len(c)} columns instead of {len(head)}'); c += [''] * len(head)
            rows.append(dict(zip(head, c)))
    elif rows is not None: tables[title] = rows; rows = None
split = lambda s: [x.strip() for x in s.split(',') if x.strip()]
num = lambda s: float(s)

ITEMS = ['Raw materials', 'Worked materials', 'What is left over', 'Food', 'Tools', 'Weapons', 'Clothes and bags', 'In the house', 'On the road and on the water', 'Medicine']
items = {}
for t in ITEMS:
    for r in tables[t]:
        if r['item'] in items: wrong(f"{r['item']} stands in the list twice")
        items[r['item']] = r | {'table': t}
        for k in ('kg', 'from year') + (('lasts',) if 'lasts' in r else ()):
            try: num(r[k])
            except ValueError: wrong(f"{r['item']}: no number for {k}")

# ---- everything that makes something: (who, from, takes, gives)
makes = [(r['done by'], num(r['from year']), split(r['takes']), split(r['gives']), r['what happens']) for r in tables['How materials and food are made']]
makes += [(r['made by'], num(r['from year']), split(r['made from']), [n], 'made: ' + n) for n, r in items.items() if 'made by' in r]
for t in ('Trees', 'Small plants', 'Crops'):
    for r in tables[t]: makes.append(('land', 1, [], split(r['gives']), r.get('plant') or r['crop']))
for who, y, a, b, what in makes:
    for x in a + b:
        if x not in items: wrong(f'{what}: "{x}" is in no table')

# ---- where each comes from, and whether it can be had in the year it is said to exist
had, again = {}, True
while again:
    again = False
    for who, y, a, b, what in makes:
        if all(x in had for x in a):
            at = max([y] + [had[x] for x in a])
            for x in b:
                if at < had.get(x, 1e9): had[x] = at; again = True
    for n in [n for n in had if n in items]:   # what is worn out leaves something behind
        for e in split(items[n]['ends as']):
            if e in items and had[n] < had.get(e, 1e9): had[e] = had[n]; again = True
for n, r in items.items():
    if n not in had: wrong(f'{n}: nothing makes it')
    elif had[n] > num(r['from year']):
        wrong(f"{n}: said to exist from year {r['from year']}, can only be made from year {had[n]:.0f} on")

# ---- where each ends
END = {'eaten', 'burnt', 'rots', 'spent', 'buried'}
taken = {x for _, _, a, _, _ in makes for x in a}
for n, r in items.items():
    l = split(r['ends as'])
    if not l: wrong(f'{n}: nothing happens to it in the end')
    for e in l:
        if e == 'made':
            if n not in taken: wrong(f'{n}: is said to go into something, but nothing takes it')
        elif e not in END and e not in items: wrong(f'{n}: ends as "{e}", which is in no table')
    if n in taken and 'made' not in l and r['table'] in ITEMS[:4]: wrong(f'{n}: is used for something, its end does not say so')
def ends(n, seen=()):
    l = split(items[n]['ends as'])
    return any(e in END for e in l) or any(e in items and e not in seen and ends(e, seen + (n,)) for e in l) or ('made' in l and any(n in a and (not b or any(x in items and x not in seen and x != n and ends(x, seen + (n,)) for x in b)) for _, _, a, b, _ in makes))
for n in items:
    if not ends(n): wrong(f'{n}: goes round for ever and never ends')

# ---- trades, wares, plants, birds and things of the game
src = open(os.path.join(root, 'worldsim/src/people/trades.rs'), encoding='utf-8').read()
wares = re.findall(r'^\s+ware\("([^"]+)"', src, re.M); trades = {a: int(b) for a, b in re.findall(r'Trade \{ name: \["([^"]+)".*?from: (\d+)', src)}
new = {r['trade'] for r in tables['New trades this needs']}
for n, r in items.items():
    if r['sold as'] not in wares: wrong(f"{n}: sold as {r['sold as']}, which is no ware")
for who, y, a, b, what in makes:
    if who not in trades and who not in new and who not in ('home', 'land'): wrong(f'{what}: no such trade: {who}')
    if y < trades.get(who, 0): wrong(f'{what}: from year {y:.0f}, but {who} opens in {trades[who]}')
done = {m[0] for m in makes}
for t in new - done - {'Vet'}: wrong(f'{t}: a new trade that does nothing')
for r in tables['New trades this needs']:
    first = min([m[1] for m in makes if m[0] == r['trade']] + [999])
    if first < num(r['from year']): wrong(f"{r['trade']}: works from year {first:.0f}, opens in {r['from year']}")
lib = lambda d: {x.replace('_', ' ') for x in os.listdir(os.path.join(root, 'library', d)) if os.path.isdir(os.path.join(root, 'library', d, x))}
def same(what, mine, theirs):
    for x in theirs - mine: wrong(f'{what}: {x} is in the game, not in the list')
    for x in mine - theirs: wrong(f'{what}: {x} is in the list, not in the game')
same('trees', {r['plant'] for r in tables['Trees']}, lib('trees'))
same('plants', {r['plant'] for r in tables['Small plants'] if '(new)' not in r['plant']}, lib('plants'))
same('birds', {r['animal'] for r in tables['Birds']}, lib('birds'))
for x in re.findall(r'^\s+"([A-Z][^"]+)" =>', open(os.path.join(root, 'src/goods.rs'), encoding='utf-8').read(), re.M):
    if x.lower() not in items: wrong(f'{x}: can be carried in the game, is not in the list')

# ---- who eats what
beasts = {r['animal']: r for t in ('Wild animals', 'Birds', 'Farm animals') for r in tables[t]}
grown = {x for t in ('Trees', 'Small plants') for r in tables[t] for x in split(r['eaten by animals'])}
PLAIN = {'grass', 'roots', 'leaves', 'bark', 'water plants', 'nectar', 'seeds', 'fruit', 'crops', 'acorns', 'deadwood', 'dead leaves', 'dung', 'stored food', 'carrion', 'dry grass', 'young trees', 'lichen', 'nuts', 'berries', 'mushrooms'}
OTHER = {'roots', 'crops', 'deadwood', 'dead leaves', 'dung', 'stored food', 'carrion'}
for n, r in beasts.items():
    for f in split(r['eats']):
        if f not in beasts and f not in items and f not in PLAIN: wrong(f'{n}: eats {f}, which is nowhere')
        if f in PLAIN and f not in grown | OTHER: wrong(f'{n}: eats {f}, which no plant grows')
for x in grown - {f for r in beasts.values() for f in split(r['eats'])}: wrong(f'{x}: no animal eats it')
slow = []
for n, r in beasts.items():
    life, first, y = num(r['gets old (years)']), num(r['first young (months)']) / 12, num(r['young at once']) * num(r['times a year'])
    born = (life - first) * y
    if born < 2.2: wrong(f'{n}: a pair has {born:.1f} young in its life, too few to go on')
    slow.append((born, n))
    if num(r['carries (days)']) * num(r['times a year']) > 400 and r['kept as'] == 'one': wrong(f'{n}: carries longer than a year between births')
for r in tables['Trees'] + tables['Small plants']:
    for s in split(r['seeds go by']):
        if s not in {'wind', 'water', 'eaten', 'hoarded', 'fur', 'falls'}: wrong(f"{r['plant']}: seeds go by {s}?")

kinds = {t: len(tables[t]) for t in ITEMS}
print(f"{len(items)} items, {len(makes)} ways to get something, {len(beasts)} kinds of animals ({len(tables['Wild animals'])} wild, {len(tables['Birds'])} birds, {len(tables['Farm animals'])} kept by people), {len(tables['Trees'])} trees, {len(tables['Small plants'])} small plants, {len(tables['Crops'])} crops, {len(new)} new trades")
print('  ' + ', '.join(f'{t.lower()} {n}' for t, n in kinds.items()))
print('die out most easily (young of a pair in a whole life): ' + ', '.join(f'{n} {b:.0f}' for b, n in sorted(slow)[:8]))
print(f'{len(bad)} gaps' + ''.join('\n  - ' + b for b in bad))
