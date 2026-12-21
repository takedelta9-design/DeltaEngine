# Reads the movements in a binary glTF file (.glb): the skeleton, and every clip as turns and places of its joints.
# python -I tools/glb.py file.glb          lists skeleton and clips
import json, struct, sys, site
sys.path.append(site.getusersitepackages())
import numpy as np

KIND = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDE = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}

class Glb:
    def __init__(self, path):
        d = open(path, 'rb').read()
        magic, _, size = struct.unpack_from('<4sII', d, 0)
        assert magic == b'glTF' and size <= len(d), 'not a glb file'
        at, self.g, self.b = 12, None, b''
        while at + 8 <= size:
            n, kind = struct.unpack_from('<II', d, at)
            part = d[at + 8:at + 8 + n]
            if kind == 0x4E4F534A: self.g = json.loads(part)
            elif kind == 0x004E4942: self.b = part
            at += 8 + n
        g = self.g
        self.nodes = g['nodes']
        self.name = [n.get('name', str(i)) for i, n in enumerate(self.nodes)]
        self.up = [-1] * len(self.nodes)
        for i, n in enumerate(self.nodes):
            for c in n.get('children', []): self.up[c] = i
    def data(self, i):
        a = self.g['accessors'][i]
        assert 'sparse' not in a, 'sparse data not read'
        v, t, w = self.g['bufferViews'][a['bufferView']], KIND[a['componentType']], WIDE[a['type']]
        at, step = v.get('byteOffset', 0) + a.get('byteOffset', 0), v.get('byteStride', 0)
        one = np.dtype(t).itemsize * w
        if step in (0, one): x = np.frombuffer(self.b, t, a['count'] * w, at).reshape(-1, w)
        else: x = np.stack([np.frombuffer(self.b, t, w, at + k * step) for k in range(a['count'])])
        x = x.astype(np.float64)
        if a.get('normalized'): x = np.maximum(x / np.iinfo(t).max, -1.0)
        return x
    def rest(self, i):
        n = self.nodes[i]
        assert 'matrix' not in n
        return np.array(n.get('translation', [0, 0, 0]), float), np.array(n.get('rotation', [0, 0, 0, 1]), float)
    def clips(self):
        return [(a['name'], max(self.g['accessors'][s['input']]['max'][0] for s in a['samplers'])) for a in self.g['animations']]
    # every joint's own turn (x y z w) and place at these moments: {node: (turns, places)}
    def play(self, k, times):
        a, out = self.g['animations'][k], {}
        for i in range(len(self.nodes)):
            t, q = self.rest(i)
            out[i] = [np.tile(q, (len(times), 1)), np.tile(t, (len(times), 1))]
        for c in a['channels']:
            i, what = c['target'].get('node'), c['target']['path']
            if i is None or what not in ('rotation', 'translation'): continue
            s = a['samplers'][c['sampler']]
            x, y = self.data(s['input'])[:, 0], self.data(s['output'])
            way = s.get('interpolation', 'LINEAR')
            if way == 'CUBICSPLINE': y = y.reshape(len(x), 3, -1)[:, 1]
            j = np.clip(np.searchsorted(x, times, 'right') - 1, 0, max(len(x) - 2, 0))
            e = np.minimum(j + 1, len(x) - 1)
            u = np.clip((times - x[j]) / np.maximum(x[e] - x[j], 1e-9), 0, 1)[:, None]
            if way == 'STEP': u = (u >= 1.0).astype(float)
            p, q = y[j], y[e]
            if what == 'rotation':
                q = np.where((p * q).sum(1, keepdims=True) < 0, -q, q)
                r = p + (q - p) * u
                out[i][0] = r / np.linalg.norm(r, axis=1, keepdims=True)
            else: out[i][1] = p + (q - p) * u
        return out
    # turns and places in the room, from the joints' own ones
    def room(self, own):
        done = {}
        def get(i):
            if i in done: return done[i]
            q, t = own[i]
            if self.up[i] >= 0:
                a, b = get(self.up[i])
                q, t = mul(a, q), b + turn(a, t)
            done[i] = (q, t)
            return done[i]
        for i in own: get(i)
        return done

def mul(a, b):
    ax, ay, az, aw = np.moveaxis(a, -1, 0); bx, by, bz, bw = np.moveaxis(b, -1, 0)
    return np.stack([aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz], -1)
def turn(q, v):
    u, w = q[..., :3], q[..., 3:]
    c = 2 * np.cross(u, v)
    return v + w * c + np.cross(u, c)

if __name__ == '__main__':
    f = Glb(sys.argv[1])
    skin = f.g['skins'][0]['joints']
    rest = f.room({i: [np.array([f.rest(i)[1]]), np.array([f.rest(i)[0]])] for i in range(len(f.nodes))})
    print(len(skin), 'joints')
    if '--joints' in sys.argv:
        for i in skin: print('  %-16s < %-16s %s' % (f.name[i], f.name[f.up[i]] if f.up[i] >= 0 else '-', np.round(rest[i][1][0], 3)))
    print(len(f.g['animations']), 'clips')
    for k, (n, long) in enumerate(f.clips()):
        t = np.linspace(0, long, 60)
        r = f.room(f.play(k, t))
        at = {f.name[i].lower(): r[i][1] for i in skin}
        root, hips = at.get('root', r[skin[0]][1]), at.get('pelvis', at.get('hips', r[skin[0]][1]))
        d = root[-1] - root[0]
        print('  %-28s %5.2f s   root goes %5.2f %5.2f %5.2f   pelvis %4.2f..%4.2f high' % (n, long, *d, hips[:, 1].min(), hips[:, 1].max()))
