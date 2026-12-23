// The teeth people see: 28 crowns and the gums, which Humanoit shapes from its teeth settings and sets on the jaws, and the tongue with the lining of
// the mouth. Humanoit's own have 81,000 points; here most are taken away where they change the shape least, the front teeth keeping the most.
// Only points that were there before are kept, so whatever a slider or a face does to the full teeth, it does to these.
import {deflateSync} from 'node:zlib'

const KEEP = 5200, SIDE = 256

export function teeth(h, m) {
  const shape = h.restDentition(m.head), L = m.head.layout, n = shape.positions.length / 3
  const {kept, tri} = thinner(shape.positions, shape.indices, weights(shape), KEEP)
  // the lining: triangles without a point on the jaws (they only show where the jaws are)
  const soft = new Map(), lining = []
  for (let i = 0; i < L.teeth.length; i += 3) {
    const t = [L.teeth[i], L.teeth[i + 1], L.teeth[i + 2]]
    if (t.some(v => L.toothUV[2 * v + 1] >= 0.6)) continue
    lining.push(...t.map(v => { if (!soft.has(v)) soft.set(v, soft.size); return kept.length + soft.get(v) }))
  }
  const arch = kept.map(v => shape.arches.findIndex(a => v >= a.start && v < a.end))
  // where they are in the head's own space
  function at({head}) {
    const s = h.restDentition(head), jaws = h.posedJaws(head, head.teeth, s), out = new Float32Array(3 * (kept.length + soft.size)), p = new h.Vector3()
    kept.forEach((v, i) => p.fromArray(s.positions, 3 * v).applyMatrix4(jaws[arch[i]]).toArray(out, 3 * i))
    const fit = h.tongueFit(head, head.teeth, jaws, s)
    for (const [v, k] of soft) fit(p, v).toArray(out, 3 * (kept.length + k))
    return out
  }
  // colours: Humanoit's colour of every point, in light. Teeth and gums each lie nearly on a plane of colours, so a picture of two such planes holds them
  const paint = new Float64Array(3 * n), one = [1, 1, 1, 1]
  h.dentalColors(shape, {setXYZ: (i, r, g, b) => paint.set([r, g, b], 3 * i)}, {TeethColor: one, GumColor: one, PlaqueColor: one, PlaqueAmount: 0})
  const colour = kept.map(v => [...paint.subarray(3 * v, 3 * v + 3)]), hard = kept.map(v => shape.tissue[4 * v] < 0.5)
  const step = (x, a, b) => { x = Math.min(1, Math.max(0, (x - a) / (b - a))); return x * x * (3 - 2 * x) }
  for (const v of soft.keys()) { const w = step(L.toothUV[2 * v + 1], 0.368, 0.42); colour.push([0.044 + 0.226 * w, 0.004 + 0.067 * w, 0.005 + 0.063 * w]); hard.push(false) }
  const uv = new Array(colour.length), image = Buffer.alloc(SIDE * SIDE * 3), off = []
  for (const side of [true, false]) {
    const ids = colour.map((_, i) => i).filter(i => hard[i] === side), {mid, a, b, left} = plane(ids.map(i => colour[i]))
    const say = i => [a, b].map(d => d.reduce((s, x, c) => s + x * (colour[i][c] - mid[c]), 0)), all = ids.map(say)
    const lo = [0, 1].map(k => all.reduce((s, x) => Math.min(s, x[k]), 0)), hi = [0, 1].map(k => all.reduce((s, x) => Math.max(s, x[k]), 0) + 1e-6)
    const x0 = side ? 0 : SIDE / 2, wide = SIDE / 2 - 9 // nothing of the other half comes in when the picture gets small
    ids.forEach((i, k) => { const [s, t] = [0, 1].map(j => (all[k][j] - lo[j]) / (hi[j] - lo[j])); uv[i] = [(x0 + 4.5 + s * wide) / SIDE, (4.5 + t * (SIDE - 9)) / SIDE] }) // rows count from the top
    for (let y = 0; y < SIDE; y++) for (let x = 0; x < SIDE / 2; x++) {
      const s = lo[0] + (hi[0] - lo[0]) * Math.min(1, Math.max(0, (x - 4) / wide)), t = lo[1] + (hi[1] - lo[1]) * Math.min(1, Math.max(0, (y - 4) / (SIDE - 9)))
      for (let c = 0; c < 3; c++) image[3 * (y * SIDE + x0 + x) + c] = srgb(mid[c] + s * a[c] + t * b[c])
    }
    off.push(left)
  }
  return {count: kept.length + soft.size, at, tri: Uint32Array.from([...tri, ...lining]), uv, picture: png(image, SIDE, SIDE), hard, off}
}

export const srgb = l => { l = Math.min(1, Math.max(0, l)); return Math.round(255 * (l <= 0.0031308 ? 12.92 * l : 1.055 * l ** (1 / 2.4) - 0.055)) }

// the front six of each jaw count most
function weights({crowns, arches, indices}) {
  const w = new Float64Array(indices.length / 3).fill(0.35)
  crowns.forEach(({first, last}, i) => w.fill([4, 5, 6, 7, 8, 9].includes(i % 14) ? 6 : 1, first / 3, last / 3))
  for (let t = 0; t < w.length; t++) if (indices[3 * t] >= arches[0].wall && indices[3 * t] < arches[0].end) w[t] = 0.02
  return w
}

// the two directions in which these colours differ most, and how far they are from that plane at worst
function plane(list) {
  const mid = [0, 1, 2].map(c => list.reduce((s, x) => s + x[c], 0) / list.length), M = [0, 1, 2].map(i => [0, 1, 2].map(j => list.reduce((s, x) => s + (x[i] - mid[i]) * (x[j] - mid[j]), 0)))
  const top = () => {
    let v = [1, 0.7, 0.4]
    for (let k = 0; k < 200; k++) { v = M.map(r => r.reduce((s, x, j) => s + x * v[j], 0)); const l = Math.hypot(...v) || 1; v = v.map(x => x / l) }
    const e = M.map(r => r.reduce((s, x, j) => s + x * v[j], 0)).reduce((s, x, i) => s + x * v[i], 0)
    for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) M[i][j] -= e * v[i] * v[j]
    return v
  }
  const a = top(), b = top(), n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
  return {mid, a, b, left: Math.max(...list.map(x => Math.abs(n.reduce((s, y, c) => s + y * (x[c] - mid[c]), 0))))}
}

// takes away points one by one, always the one whose going changes the surface least (Garland and Heckbert's measure), until `keep` are left
export function thinner(at, index, weight, keep) {
  const n = at.length / 3, P = Float64Array.from(at, x => x * 1000), Q = new Float64Array(10 * n), T = Uint32Array.from(index), nt = T.length / 3, dead = new Uint8Array(nt), of = Array.from({length: n}, () => [])
  const normal = (a, b, c) => {
    const [ux, uy, uz, vx, vy, vz] = [P[3 * b] - P[3 * a], P[3 * b + 1] - P[3 * a + 1], P[3 * b + 2] - P[3 * a + 2], P[3 * c] - P[3 * a], P[3 * c + 1] - P[3 * a + 1], P[3 * c + 2] - P[3 * a + 2]]
    return [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx]
  }
  const add = (v, [x, y, z], d, w) => { const o = 10 * v; [x * x, x * y, x * z, x * d, y * y, y * z, y * d, z * z, z * d, d * d].forEach((q, i) => Q[o + i] += w * q) }
  const rim = new Map()
  for (let t = 0; t < nt; t++) {
    const c = [T[3 * t], T[3 * t + 1], T[3 * t + 2]], f = normal(...c), l = Math.hypot(...f)
    if (l < 1e-12) { dead[t] = 1; continue }
    const u = f.map(x => x / l), d = -(u[0] * P[3 * c[0]] + u[1] * P[3 * c[0] + 1] + u[2] * P[3 * c[0] + 2])
    for (const v of c) { add(v, u, d, weight[t] * l); of[v].push(t) }
    for (let k = 0; k < 3; k++) { const a = c[k], b = c[(k + 1) % 3], key = Math.min(a, b) * n + Math.max(a, b); if (rim.has(key)) rim.set(key, null); else rim.set(key, [a, b, u, weight[t]]) }
  }
  // an open edge stays where it is
  for (const e of rim.values()) if (e) {
    const [a, b, u, w] = e, s = [0, 1, 2].map(c => P[3 * b + c] - P[3 * a + c]), q = [s[1] * u[2] - s[2] * u[1], s[2] * u[0] - s[0] * u[2], s[0] * u[1] - s[1] * u[0]], l = Math.hypot(...q)
    if (l < 1e-12) continue
    const r = q.map(x => x / l), d = -(r[0] * P[3 * a] + r[1] * P[3 * a + 1] + r[2] * P[3 * a + 2])
    add(a, r, d, 20 * w * l * l); add(b, r, d, 20 * w * l * l)
  }
  const cost = (u, v) => { // u goes to v
    const x = P[3 * v], y = P[3 * v + 1], z = P[3 * v + 2], o = 10 * u, r = 10 * v, q = i => Q[o + i] + Q[r + i]
    return q(0) * x * x + 2 * q(1) * x * y + 2 * q(2) * x * z + 2 * q(3) * x + q(4) * y * y + 2 * q(5) * y * z + 2 * q(6) * y + q(7) * z * z + 2 * q(8) * z + q(9) + 1e-7 * ((P[3 * u] - x) ** 2 + (P[3 * u + 1] - y) ** 2 + (P[3 * u + 2] - z) ** 2)
  }
  const gone = new Uint8Array(n), age = new Uint32Array(n), around = v => { const s = new Set(); for (const t of of[v]) if (!dead[t]) for (let k = 0; k < 3; k++) if (T[3 * t + k] !== v) s.add(T[3 * t + k]); return s }
  // a heap of [cost, from, to, age]
  const heap = [], push = e => { let i = heap.push(e) - 1; while (i) { const p = (i - 1) >> 1; if (heap[p][0] <= e[0]) break; heap[i] = heap[p]; i = p } heap[i] = e }
  const pop = () => { const r = heap[0], e = heap.pop(); if (heap.length) { let i = 0; for (;;) { let c = 2 * i + 1; if (c >= heap.length) break; if (c + 1 < heap.length && heap[c + 1][0] < heap[c][0]) c++; if (heap[c][0] >= e[0]) break; heap[i] = heap[c]; i = c } heap[i] = e } return r }
  const best = u => { let b = null; for (const v of around(u)) { const c = cost(u, v); if (!b || c < b[0]) b = [c, u, v, age[u]] } if (b) push(b) }
  let left = 0
  for (let v = 0; v < n; v++) if (of[v].length) { left++; best(v) } else gone[v] = 1
  const late = new Map()
  while (left > keep && heap.length) {
    const [, u, v, a] = pop()
    if (gone[u] || a !== age[u]) continue
    let to = gone[v] ? -1 : v
    const near = around(u), fits = v => {
      let both = 0
      for (const x of around(v)) if (near.has(x)) both++
      if (both > 2) return false
      for (const t of of[u]) {
        if (dead[t]) continue
        const c = [T[3 * t], T[3 * t + 1], T[3 * t + 2]]
        if (c.includes(v)) continue
        const f = normal(...c), g = normal(...c.map(x => x === u ? v : x)), l = Math.hypot(...f) * Math.hypot(...g)
        if (l < 1e-12 || (f[0] * g[0] + f[1] * g[1] + f[2] * g[2]) / l < 0.3) return false
      }
      return true
    }
    if (to < 0 || !fits(to)) { // the next best neighbour that keeps the surface whole
      to = -1
      for (const [, x] of [...near].map(x => [cost(u, x), x]).sort((p, q) => p[0] - q[0])) if (fits(x)) { to = x; break }
      if (to < 0) { late.set(u, 1); continue }
      const c = cost(u, to)
      if (heap.length && c > heap[0][0] && !late.has(u)) { late.set(u, 1); push([c, u, to, age[u]]); continue }
    }
    for (const t of of[u]) {
      if (dead[t]) continue
      if (T[3 * t] === to || T[3 * t + 1] === to || T[3 * t + 2] === to) { dead[t] = 1; continue }
      for (let k = 0; k < 3; k++) if (T[3 * t + k] === u) T[3 * t + k] = to
      of[to].push(t)
    }
    for (let i = 0; i < 10; i++) Q[10 * to + i] += Q[10 * u + i]
    of[to] = of[to].filter(t => !dead[t])
    gone[u] = 1; left--
    for (const x of [to, ...around(to)]) { age[x]++; best(x) }
  }
  const id = new Map(), kept = [], tri = []
  for (let t = 0; t < nt; t++) if (!dead[t]) for (let k = 0; k < 3; k++) { const v = T[3 * t + k]; if (!id.has(v)) { id.set(v, kept.length); kept.push(v) } tri.push(id.get(v)) }
  return {kept, tri}
}

const CRC = Array.from({length: 256}, (_, n) => { for (let k = 0; k < 8; k++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1; return n >>> 0 })
export function png(data, w, h, channels = 3) { // rows from the top
  const raw = Buffer.alloc((w * channels + 1) * h), part = (name, b) => {
    const o = Buffer.alloc(12 + b.length)
    o.writeUInt32BE(b.length); o.write(name, 4, 'latin1'); b.copy(o, 8)
    let c = 0xffffffff
    for (let i = 4; i < 8 + b.length; i++) c = CRC[(c ^ o[i]) & 255] ^ (c >>> 8)
    o.writeUInt32BE((c ^ 0xffffffff) >>> 0, 8 + b.length)
    return o
  }
  for (let y = 0; y < h; y++) Buffer.from(data.buffer, data.byteOffset + y * w * channels, w * channels).copy(raw, y * (w * channels + 1) + 1)
  const head = Buffer.alloc(13)
  head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head[8] = 8; head[9] = {1: 0, 3: 2, 4: 6}[channels]
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), part('IHDR', head), part('IDAT', deflateSync(raw, {level: 6})), part('IEND', Buffer.alloc(0))])
}
