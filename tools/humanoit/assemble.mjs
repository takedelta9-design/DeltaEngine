// Puts everything into one file for src/human.rs: magic "HUMN", how many sections, then for each its name (24 bytes), where it is and how long.
import {BONES} from './skeleton.mjs'
import {SPREAD} from './people.mjs'
import {finer, layout} from './layout.mjs'

const smooth = t => { t = Math.min(1, Math.max(0, t)); return t * t * (3 - 2 * t) }, DEG = 180 / Math.PI

export async function assemble(w, shape, {refined}) {
  const {h, mesh, average, bones, base, count, first, list, knobs} = w, nb = mesh.n, nj = BONES.length, all = base.length / 3, sec = []
  if (all > 65535) throw Error('too many points')
  const put = (n, v) => sec.push([n, typeof v === 'string' ? Buffer.from(v, 'utf8') : Buffer.from(v.buffer, v.byteOffset, v.byteLength)])
  const index = new Map(list.map((l, i) => [l.name, i]))
  // where each point is on the measuring body, where hair, marks and seams are looked up, and the shape itself
  const place = bones.measured(w.start, average.parts), old = new Float32Array(3 * all)
  old.set(place.slice(0, 3 * nb))
  old.set(place.slice(3 * nb), 3 * (nb + nj))
  for (let j = nb; j < nb + nj; j++) for (let c = 0; c < 3; c++) old[3 * j + c] = base[3 * j + c]
  put('pos', old)
  put('base', Float32Array.from(base))
  put('face', Uint32Array.from(mesh.face.flatMap(f => f.length === 3 ? [...f, f[2]] : f)))
  // the picture on the skin: our own layout
  const inner = new Set(); if (h.body.lining) h.body.lining.forEach((x, i) => { if (x) inner.add(h.body.baseIndex[i]) })
  const lay = layout(mesh, w.start, bones.boneW, BONES.map(b => b[0]), h.coarse.map(f => inner.has(f.center)))
  for (const r of lay.report) if (r.flips || r.rims < 1) throw Error(`the picture is folded at ${r.name}`)
  put('face_uv', Uint32Array.from(lay.corner.flatMap(q => q.length === 3 ? [...q, q[2]] : q)))
  put('uv', lay.uv)
  w.layout = painted(h, mesh, lay)

  // shapes
  const names = [], tab = [], idx = [], by = []
  let n = 0
  async function target(name) {
    if (names.includes(name)) return names.indexOf(name)
    const t = await shape(index.get(name))
    names.push(name)
    tab.push(n, t.id.length, new Uint32Array(new Float32Array([t.scale]).buffer)[0])
    idx.push(t.id); by.push(t.by)
    n += t.id.length
    return names.length - 1
  }
  for (const l of list) if (!/^(slider|real-)/.test(l.name)) await target(l.name)
  const lines = [], line = (group, name, neg, pos, unit = '', lo = -1, mid = 0, hi = 1) => lines.push([group, name, neg.join(','), pos.join(','), unit, ...[lo, mid, hi].map(x => +x.toFixed(2))].join('|'))
  for (const [i, s] of knobs.entries()) {
    const end = async x => index.has('slider' + x + i) ? [await target('slider' + x + i)] : []
    line(s.group, s.name, await end('-'), await end('+'), s.unit, s.lo, s.mid, s.hi)
  }
  for (const e of h.catalog.expressions) line('expression', e.label ?? e.id, [], [await target('expr-' + e.id)], '%', 0, 0, 100)
  // measured ways: the same shape forwards and backwards, a slider's end is SPREAD times the usual difference
  for (const [group, name, what] of w.real) {
    const t = await shape(index.get(what)), a = []
    for (const s of [1, -1]) {
      a.push(names.length)
      names.push(what + (s > 0 ? '+' : '-'))
      tab.push(n, t.id.length, new Uint32Array(new Float32Array([t.scale * SPREAD]).buffer)[0])
      idx.push(t.id); by.push(s > 0 ? t.by : t.by.map(x => -x))
      n += t.id.length
    }
    line(group, name, [a[1]], [a[0]])
  }
  put('tgt_names', names.join('\n'))
  put('tgt_tab', Uint32Array.from(tab))
  const I = new Uint16Array(n), D = new Int16Array(3 * n)
  let o = 0
  idx.forEach((a, k) => { I.set(a, o); D.set(by[k], 3 * o); o += a.length })
  put('tgt_idx', I); put('tgt_d', D)
  put('sliders', lines.join('\n'))

  // bones and what hangs on them
  const id = new Map(BONES.map((b, i) => [b[0], i]))
  put('bones', BONES.map(([name, on, part], i) => [name, on ? id.get(on) : -1, part, nb + i].join('|')).join('\n'))
  const four = l => { const q = [...l].sort((a, b) => b[1] - a[1]).slice(0, 4), s = q.reduce((x, y) => x + y[1], 0); while (q.length < 4) q.push([0, 0]); return [q.map(x => x[0]), q.map(x => x[1] / s)] }
  const head = id.get('head'), rigid = i => { const k = i - nb - nj; return k < 0 ? i - nb : k < count[0] ? id.get('eye.L') : k < count[0] + count[1] ? id.get('eye.R') : head }
  const bi = new Uint8Array(4 * all), bw = new Float32Array(4 * all)
  for (let i = 0; i < all; i++) { const [a, b] = four(i < nb ? bones.boneW[i] : [[rigid(i), 1]]); bi.set(a, 4 * i); bw.set(b, 4 * i) }
  put('bone_i', bi); put('bone_w', bw)
  function soften(a, k, m) {
    for (let r = 0; r < m; r++) {
      const s = a.slice()
      for (let v = 0; v < nb; v++) for (let c = 0; c < k; c++) { let x = 0; for (const u of mesh.ring[v]) x += a[u * k + c]; s[v * k + c] = 0.5 * a[v * k + c] + 0.5 * x / mesh.ring[v].length }
      a = s
    }
    return a
  }
  let part = new Float32Array(6 * all)
  for (let i = 0; i < all; i++) for (let k = 0; k < 4; k++) part[6 * i + BONES[bi[4 * i + k]][2]] += bw[4 * i + k]
  part = soften(part, 6, 6)
  for (let i = 0; i < all; i++) { let s = 0; for (let c = 0; c < 6; c++) s += part[6 * i + c]; for (let c = 0; c < 6; c++) part[6 * i + c] /= s }
  put('part_w', part)
  // where the body is soft: the shapes themselves say where fat sits
  const knob = (g, s) => { const i = knobs.findIndex(k => k.group === g && k.name === s); if (i < 0) throw Error(`no slider ${g} ${s}`); return 'slider+' + i }
  async function reach(name) {
    const t = await shape(index.get(name)), a = new Float32Array(nb)
    t.id.forEach((v, k) => { if (v < nb) a[v] = Math.hypot(t.by[3 * k], t.by[3 * k + 1], t.by[3 * k + 2]) * t.scale })
    const top = Math.max(...a), l = [...a].filter(x => x > top * 0.2).sort((x, y) => x - y), full = l[Math.floor(l.length * 0.8)]
    return a.map(x => Math.min(1, x / full))
  }
  const share = (v, ...n) => { let s = 0; for (let k = 0; k < 4; k++) if (n.some(b => BONES[bi[4 * v + k]][0].startsWith(b))) s += bw[4 * v + k]; return s }
  const R = {belly: await reach(knob('Sculpt', 'Abdomen')), seat: await reach(knob('Glutes', 'Size')), chest: await reach(knob('Chest shape', 'Size')), thigh: await reach(knob('Proportions', 'Thigh width')), arm: await reach(knob('Proportions', 'Upper arm width')), calf: await reach(knob('Proportions', 'Calf width'))}
  let soft = new Float32Array(6 * all)
  for (let v = 0; v < nb; v++) {
    const [x, y, z] = old.subarray(3 * v, 3 * v + 3), limb = Math.min(1, Math.max(0, 1 - 1.5 * share(v, 'upperarm', 'lowerarm', 'wrist', 'upperleg')))
    const belly = smooth(y / 0.08) * smooth((0.30 - y) / 0.10) * smooth((z + 0.05) / 0.08) * smooth((0.20 - Math.abs(x)) / 0.05) * limb
    const back = Math.min(1, Math.max(0, (0.02 - z) / 0.08))
    soft.set([Math.max(R.belly[v] * limb, belly * 0.9), R.seat[v], R.chest[v], R.thigh[v] * Math.min(1, 1.3 * share(v, 'upperleg')), R.arm[v] * Math.min(1, 1.3 * share(v, 'upperarm')), R.calf[v] * back * Math.min(1, 1.3 * share(v, 'lowerleg'))], 6 * v)
  }
  soft = soften(soft, 6, 3)
  soft.fill(0, 6 * nb)
  put('soft', soft)

  // eyes, teeth, lashes and brows
  const fit = [], F = {ref: [], w: [], off: [], bi: [], bw: [], uv: [], tri: [], weld: []}
  function fitted(kind, name, tex, pts, tris) { // pts: {ref: [i, j, k], w, off, uv, hang: [[bone, weight]]}
    fit.push([kind, name, tex, F.ref.length / 3, pts.length, F.tri.length, tris.length, '0,0,0;0,0,0;0,0,0'].join('|'))
    pts.forEach((p, i) => { const [a, b] = four(p.hang); F.ref.push(...p.ref); F.w.push(...p.w); F.off.push(...p.off); F.bi.push(...a); F.bw.push(...b); F.uv.push(...p.uv); F.weld.push(p.weld ?? i) })
    for (const t of tris) F.tri.push(t)
  }
  const O = nb + nj, L = average.m.head.layout, P = average.parts, own = (i, bone, uv, off = [0, 0, 0]) => ({ref: [i, i, i], w: [1, 0, 0], off, uv, hang: [[id.get(bone), 1]]})
  // the eyeball: Humanoit's is the outside, white and clear front in one. The engine draws the front apart, over a flat iris 5.9 mm wide
  const balls = [], ballT = [], fronts = [], frontT = []
  for (const s of [0, 1]) {
    const bone = ['eye.L', 'eye.R'][s], p0 = first[s], m = count[s], pt = i => [0, 1, 2].map(c => P[3 * (p0 + i) + c]), tri = L[['eyeLeft', 'eyeRight'][s]]
    let lo = [9, 9, 9], hi = [-9, -9, -9]
    for (let i = 0; i < m; i++) pt(i).forEach((x, c) => { lo[c] = Math.min(lo[c], x); hi[c] = Math.max(hi[c], x) })
    const mid = [(lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, hi[2] - 0.0144], mark = [[0.2936, 0.7016], [0.7064, 0.2984]][s], b0 = balls.length, f0 = fronts.length, LIMB = 26.2 / DEG, angle = [], slot = new Map()
    for (let i = 0; i < m; i++) {
      const d = pt(i).map((x, c) => x - mid[c]), r = Math.hypot(...d), a = Math.acos(d[2] / r), side = Math.hypot(d[0], d[1]) || 1, px = a < LIMB ? 113 * Math.sin(a) / Math.sin(LIMB) : 113 + 177 * (a - LIMB) / (Math.PI - LIMB)
      angle[i] = a
      const in1 = smooth((29 / DEG - a) / (4 / DEG)), R2 = 0.01345, flat = [d[0] / side * R2 * Math.sin(Math.min(a, 1.2)), d[1] / side * R2 * Math.sin(Math.min(a, 1.2)), R2 * Math.cos(LIMB) - 0.0004 * smooth((LIMB - a) * DEG / 5)]
      balls.push(own(O + p0 + i, bone, [mark[0] + d[0] / side * px / 1024, mark[1] - d[1] / side * px / 1024], d.map((x, c) => (flat[c] - x) * in1)))
    }
    for (let k = 0; k < tri.length; k += 3) {
      const t = [tri[k], tri[k + 1], tri[k + 2]]
      ballT.push(...t.map(i => b0 + i))
      if (t.every(i => angle[i] < 36 / DEG)) frontT.push(...t.map(i => {
        if (!slot.has(i)) { const d = pt(i).map((x, c) => x - mid[c]), r = Math.hypot(...d); slot.set(i, fronts.length); fronts.push(own(O + p0 + i, bone, [0.94 + d[0] * 2, 0.94 + d[1] * 2], d.map(x => x / r * 0.00003))) }
        return slot.get(i)
      }))
    }
  }
  fitted('eyes', 'eyes', 'eye', [...balls, ...fronts], [...ballT, ...frontT.map(i => i + balls.length)])
  fitted('teeth', 'teeth', 'teeth.png', Array.from({length: count[2]}, (_, i) => own(O + first[2] + i, 'head', w.teeth.uv[i])), [...w.teeth.tri])
  // every lash is a strip of pairs from the lid outwards
  for (const [name, off] of w.lashes) {
    const l = [], t = []
    let i = 0
    for (const n of L.stripCounts) {
      const a = l.length
      for (let k = 0; k < 2 * n; k++) { const v = L.strips[i + k]; l.push(own(O + first[3] + v, 'head', [k % 2, (k >> 1) / (n - 1)], off ? [off[3 * v], off[3 * v + 1], off[3 * v + 2]] : undefined)) }
      for (let k = 0; k + 1 < n; k++) t.push(a + 2 * k, a + 2 * k + 1, a + 2 * k + 2, a + 2 * k + 1, a + 2 * k + 3, a + 2 * k + 2)
      i += 2 * n
    }
    fitted('eyelashes', name, 'lashes.png', l, t)
  }
  for (const b of w.brows(base, old)) fitted('eyebrows', b.name, b.tex, b.pts.map(p => ({...p, hang: [[head, 1]]})), b.tris)
  put('fit', fit.join('\n'))
  put('fit_ref', Uint32Array.from(F.ref)); put('fit_w', Float32Array.from(F.w)); put('fit_off', Float32Array.from(F.off)); put('fit_bi', Uint8Array.from(F.bi)); put('fit_bw', Float32Array.from(F.bw))
  put('fit_uv', Float32Array.from(F.uv)); put('fit_tri', Uint32Array.from(F.tri)); put('fit_weld', Uint32Array.from(F.weld))

  // how well it came out
  const back = refined(mesh, w.start), far = []
  for (let v = 0; v < mesh.fine; v++) far.push(1000 * Math.hypot(...[0, 1, 2].map(c => back[3 * v + c] - average.fine[3 * v + c])))
  far.sort((a, b) => a - b)
  console.log(`${nb} corners, ${mesh.face.length} faces, ${nj} bones, ${names.length} shapes, ${lines.length} sliders, ${fit.length} fitted parts; the skin after one refinement is ${far[far.length >> 1].toFixed(3)} mm off Humanoit's in the middle, ${far[Math.floor(far.length * 0.99)].toFixed(3)} at 99 %, ${far.at(-1).toFixed(2)} at most`)
  let off = 8 + 32 * sec.length
  const table = Buffer.alloc(off), body = []
  table.write('HUMN', 0, 'latin1'); table.writeUInt32LE(sec.length, 4)
  sec.forEach(([n, b], i) => {
    const pad = (16 - off % 16) % 16
    body.push(Buffer.alloc(pad)); off += pad
    table.write(n, 8 + 32 * i, 24, 'latin1'); table.writeUInt32LE(off, 32 + 32 * i); table.writeUInt32LE(b.length, 36 + 32 * i)
    body.push(b); off += b.length
  })
  return Buffer.concat([table, ...body])
}

// the same layout on Humanoit's own fine mesh, for pictures.mjs: every point with the row of Humanoit's it comes from and its place in the picture, then the
// triangles in Humanoit's order. "LAY1", how many points, how many indices
export function painted(h, mesh, lay) {
  const {baseIndex, indices} = h.body, small = finer(lay.corner, lay.uv), centre = new Map(h.coarse.map((f, i) => [f.center, i])), rows = [], place = [], ids = new Map(), index = new Uint32Array(indices.length)
  for (let q = 0; q < indices.length; q += 6) {
    const six = indices.slice(q, q + 6), f = centre.get(baseIndex[six.find(i => centre.has(baseIndex[i]))])
    if (f === undefined) throw Error('a small face without a middle')
    six.forEach((row, k) => {
      const v = baseIndex[row], c = h.coarse[f], a = v === c.center ? small[f].middle : [...c.corners].includes(v) ? small[f].corner[[...c.corners].indexOf(v)] : small[f].edge[[...c.mids].indexOf(v)]
      if (!a) throw Error('a small face has a point of another')
      const id = row + '|' + a[0].toFixed(7) + '|' + a[1].toFixed(7)
      if (!ids.has(id)) { ids.set(id, rows.length); rows.push(row); place.push(...a) }
      index[q + k] = ids.get(id)
    })
  }
  const r = Uint32Array.from(rows), u = Float32Array.from(place)
  return Buffer.concat([Buffer.from('LAY1'), Buffer.from(Uint32Array.of(r.length, index.length).buffer), Buffer.from(r.buffer), Buffer.from(u.buffer), Buffer.from(index.buffer)])
}
