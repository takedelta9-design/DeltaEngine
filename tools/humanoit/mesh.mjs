// From Humanoit's mesh to the engine's: the engine keeps a coarse mesh and refines it twice itself (Catmull-Clark). Humanoit's 54,412 points are one
// such refinement of 13,575 corners; here the corners are placed so that the engine's first refinement lands on Humanoit's skin.
export function coarse(faces, count) {
  const corner = [...new Set(faces.flatMap(f => [...f.corners]))].sort((a, b) => a - b)
  const at = new Int32Array(count).fill(-1)
  corner.forEach((v, i) => { at[v] = i })
  const face = faces.map(f => [...f.corners].map(v => at[v]))
  // the rows of the first refinement, in Humanoit's own order of points
  const row = Array.from({length: count}, () => new Map())
  const add = (v, i, w) => row[v].set(i, (row[v].get(i) ?? 0) + w)
  const edges = new Map()
  const key = (a, b) => a < b ? a * 65536 + b : b * 65536 + a
  faces.forEach((f, k) => {
    const c = face[k], n = c.length
    for (const i of c) add(f.center, i, 1 / n)
    for (let j = 0; j < n; j++) {
      const id = key(c[j], c[(j + 1) % n])
      if (!edges.has(id)) edges.set(id, {a: c[j], b: c[(j + 1) % n], mid: f.mids[j], faces: []})
      const e = edges.get(id)
      if (e.mid !== f.mids[j]) throw Error('an edge has two middles')
      e.faces.push(k)
    }
  })
  const many = new Uint8Array(corner.length)
  for (const e of edges.values()) {
    if (e.faces.length !== 2) throw Error('the mesh is not closed')
    many[e.a]++
    many[e.b]++
    add(e.mid, e.a, 0.25)
    add(e.mid, e.b, 0.25)
    for (const k of e.faces) for (const i of face[k]) add(e.mid, i, 0.25 / face[k].length)
  }
  corner.forEach((v, i) => add(v, i, (many[i] - 3) / many[i]))
  for (const e of edges.values()) for (const [p, q] of [[e.a, e.b], [e.b, e.a]]) {
    add(corner[p], p, 1 / many[p] ** 2)
    add(corner[p], q, 1 / many[p] ** 2)
  }
  for (const c of face) for (const p of c) for (const q of c) add(corner[p], q, 1 / (c.length * many[p] ** 2))
  const start = new Uint32Array(count + 1), ids = [], w = []
  row.forEach((r, v) => {
    if (!r.size) throw Error('a point without a rule: ' + v)
    for (const [i, x] of r) { ids.push(i); w.push(x) }
    start[v + 1] = ids.length
  })
  const S = {start, ids: Uint32Array.from(ids), w: Float64Array.from(w)}
  const ring = corner.map(() => [])
  for (const e of edges.values()) { ring[e.a].push(e.b); ring[e.b].push(e.a) }
  return {corner, at, face, edges: [...edges.values()], ring, S, n: corner.length, fine: count}
}
export function refined(m, x) {
  const {start, ids, w} = m.S, o = new Float64Array(m.fine * 3)
  for (let v = 0; v < m.fine; v++) for (let k = start[v]; k < start[v + 1]; k++) for (let c = 0; c < 3; c++) o[3 * v + c] += w[k] * x[3 * ids[k] + c]
  return o
}
function back(m, y) {
  const {start, ids, w} = m.S, o = new Float64Array(m.n * 3)
  for (let v = 0; v < m.fine; v++) for (let k = start[v]; k < start[v + 1]; k++) for (let c = 0; c < 3; c++) o[3 * ids[k] + c] += w[k] * y[3 * v + c]
  return o
}
// least squares by conjugate gradients, all three axes at once
export function corners(m, y, rounds = 22) {
  if (!m.diag) {
    m.diag = new Float64Array(m.n)
    for (let k = 0; k < m.S.ids.length; k++) m.diag[m.S.ids[k]] += m.S.w[k] ** 2
  }
  const x = new Float64Array(m.n * 3)
  for (let i = 0; i < m.n; i++) for (let c = 0; c < 3; c++) x[3 * i + c] = y[3 * m.corner[i] + c]
  const now = refined(m, x)
  const r = back(m, y.map((v, i) => v - now[i])), z = r.map((v, i) => v / m.diag[(i / 3) | 0]), p = z.slice()
  let rz = r.reduce((a, v, i) => a + v * z[i], 0)
  const first = rz
  for (let k = 0; k < rounds && rz > first * 1e-7 && rz > 1e-18; k++) {
    const q = back(m, refined(m, p))
    const a = rz / p.reduce((s, v, i) => s + v * q[i], 0)
    for (let i = 0; i < x.length; i++) { x[i] += a * p[i]; r[i] -= a * q[i]; z[i] = r[i] / m.diag[(i / 3) | 0] }
    const next = r.reduce((s, v, i) => s + v * z[i], 0)
    for (let i = 0; i < p.length; i++) p[i] = z[i] + next / rz * p[i]
    rz = next
  }
  return x
}
