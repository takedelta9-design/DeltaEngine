# Turns the scanned debris, rocks and plants (tools/fetch_scans.py) into two levels of detail each, all in one vertex and index buffer.
#   blender -b --factory-startup --disable-autoexec --python tools/props_mesh.py       -> assets/props/props.bin
# props.bin: u32 meshes, u32 vertices, u32 indices; per mesh 12 x 4 bytes: u32 texture layer, u32 kind, f32 radius, f32 top, u32 first and count of
# level 0, the same of level 1, f32 bottom, 3 x 0; then vertices of 28 bytes (pos 3 f32, uv 2 f32, normal snorm8x4, layer u8 + 3 free); then u32 indices
import bpy, bmesh, mathutils, os, struct
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, '..', 'assets', 'cc0', 'props')
OUT = os.path.join(HERE, '..', 'assets', 'props')
# the kinds of props.wgsl: 0 bark, 1 branch, 2 log, 3 stump, 4 fern, 5 big rock, 6 rock, 7 boulder, 8 nettle, 9 dandelion, 10 dock.   scan, kind, size, triangles near and far
SET = [('bark_debris_01', 0, 1.3, 700, 60), ('dry_branches_medium_01', 1, 1.25, 1600, 140), ('dead_tree_trunk', 2, 1.3, 9000, 700), ('dead_tree_trunk_02', 2, 1.2, 11000, 900),
       ('tree_stump_01', 3, 1.0, 10000, 900), ('tree_stump_02', 3, 1.0, 10000, 900), ('fern_02', 4, 1.0, 2400, 700), ('rock_moss_set_01', 5, 0.8, 5000, 400),
       ('rock_moss_set_02', 6, 1.0, 3500, 260), ('boulder_01', 7, 1.0, 9000, 700), ('nettle_plant', 8, 3.8, 2600, 700), ('dandelion_01', 9, 1.2, 2200, 450), ('weed_plant_02', 10, 1.7, 1500, 400)]
verts, index, table = [], [], []
nv = ni = 0
def level(ob, M, tris, layer):
    global nv, ni
    me = ob.data.copy(); o = bpy.data.objects.new('t', me); bpy.context.scene.collection.objects.link(o)
    bm = bmesh.new(); bm.from_mesh(me); bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6); bmesh.ops.triangulate(bm, faces=bm.faces); bm.to_mesh(me); n0 = len(bm.faces); bm.free()
    if n0 > tris:
        m = o.modifiers.new('d', 'DECIMATE'); m.ratio = tris / n0; m.use_collapse_triangulate = True
    ev = o.evaluated_get(bpy.context.evaluated_depsgraph_get()); r = ev.to_mesh()
    r.shade_smooth(); r.calc_loop_triangles()
    nl = len(r.loops)
    vi = np.empty(nl, np.int32); r.loops.foreach_get('vertex_index', vi)
    co = np.empty(len(r.vertices) * 3, np.float32); r.vertices.foreach_get('co', co); co = co.reshape(-1, 3)
    no = np.empty(nl * 3, np.float32); r.corner_normals.foreach_get('vector', no); no = no.reshape(-1, 3)
    uv = np.empty(nl * 2, np.float32); r.uv_layers.active.data.foreach_get('uv', uv); uv = uv.reshape(-1, 2)
    t = np.empty(len(r.loop_triangles) * 3, np.int32); r.loop_triangles.foreach_get('loops', t)
    R = np.array(M.to_3x3()); T = np.array(M.translation)
    p = co[vi] @ R.T + T; n = no @ R.T; n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-9
    p, n = p[:, [0, 2, 1]] * [1, 1, -1], n[:, [0, 2, 1]] * [1, 1, -1]        # Blender is z up, the game y up
    rec = np.zeros(nl, np.dtype([('p', '<f4', 3), ('u', '<f4', 2), ('n', 'i1', 4), ('l', 'u1', 4)]))
    rec['p'] = p; rec['u'] = np.c_[uv[:, 0], 1 - uv[:, 1]]; rec['n'][:, :3] = np.rint(n * 127); rec['l'][:, 0] = layer
    u, inv = np.unique(rec.view('V28').reshape(-1), return_inverse=True)
    ix = inv.reshape(-1)[t].astype(np.uint32)
    ev.to_mesh_clear(); bpy.data.objects.remove(o)
    return u.view(rec.dtype), ix
for layer, (scan, kind, size, t0, t1) in enumerate(SET):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(SRC, scan, scan + '.gltf'))
    for ob in sorted([o for o in bpy.data.objects if o.type == 'MESH'], key=lambda o: o.name):
        M = ob.matrix_world.copy(); lv = [level(ob, M, t, layer) for t in (t0, t1)]
        p = lv[0][0]['p']; lo, hi = p.min(0), p.max(0); c = (lo + hi) / 2; c[1] = 0
        row = [layer, kind]; ext = []
        for v, ix in lv:
            v = v.copy(); v['p'] = (v['p'] - c) * size
            verts.append(v.tobytes()); index.append((ix + nv).astype('<u4').tobytes())
            ext += [ni, len(ix)]; nv += len(v); ni += len(ix)
        q = (p - c) * size
        table.append(struct.pack('<2I2f4If3I', *row, float(np.linalg.norm(q, axis=1).max()), float(hi[1] * size), *ext, float(lo[1] * size), 0, 0, 0))
        print('PROP', len(table) - 1, ob.name, 'kind', kind, 'size', ((hi - lo) * size).round(2), 'y %.2f..%.2f' % (lo[1] * size, hi[1] * size), 'tris', len(lv[0][1]) // 3, len(lv[1][1]) // 3, flush=True)
os.makedirs(OUT, exist_ok=True)
open(os.path.join(OUT, 'props.bin'), 'wb').write(struct.pack('<3I', len(table), nv, ni) + b''.join(table) + b''.join(verts) + b''.join(index))
print('PROP total', len(table), 'meshes', nv, 'vertices', ni // 3, 'triangles')
