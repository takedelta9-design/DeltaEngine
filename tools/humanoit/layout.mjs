// How the picture lies on the skin. Humanoit's own layout is 861 scraps whose edges run through the middle of our faces; the engine refines the layout
// together with the mesh, so here every edge of a piece is an edge of the coarse mesh. Head and neck are one piece, cut open at the back under the hair, in
// the upper half of the picture (the face gets most of it). The body lies in the lower half: front and back of trunk, arms and legs, palms and backs of the
// hands with the fingers, soles and tops of the feet. The inside of the mouth and the lids is laid in small pieces beside it.
const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]], dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2], len = a => Math.hypot(...a)
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], unit = a => { const l = len(a) || 1; return a.map(x => x / l) }
const REGION = [[/^(neck|head|jaw|eye)/, 'head'], [/^(upperarm|lowerarm)/, 'arm'], [/^(wrist|metacarpal|finger)/, 'hand'], [/^(upperleg|lowerleg)/, 'leg'], [/^(foot|toe)/, 'foot'], [/./, 'trunk']]
const DENSE = {trunk: 1, arm: 1, leg: 1, hand: 1.6, foot: 1.1, inside: 0.6}
const MARGIN = 6 / 1024 // free round every piece, of the whole picture

// mesh: {face, n}; P: where its corners are, standing; hang: [[bone, weight]] of every corner; names of the bones; inside: faces of mouth and lids
export function layout({face, n}, P, hang, names, inside) {
  const at = v => [P[3 * v], P[3 * v + 1], P[3 * v + 2]], F = face.length
  const mid = face.map(f => [0, 1, 2].map(c => f.reduce((s, v) => s + P[3 * v + c], 0) / f.length))
  const normal = face.map(f => unit(cross(sub(at(f[2]), at(f[0])), sub(at(f[3] ?? f[0]), at(f[1])).some(x => x) && f.length === 4 ? sub(at(f[3]), at(f[1])) : sub(at(f[2]), at(f[1])))))
  const area = face.map(f => { let s = 0; for (let k = 2; k < f.length; k++) s += len(cross(sub(at(f[k - 1]), at(f[0])), sub(at(f[k]), at(f[0])))) / 2; return s })
  const key = (a, b) => a < b ? a * 65536 + b : b * 65536 + a, edge = new Map()
  face.forEach((f, i) => f.forEach((v, k) => { const id = key(v, f[(k + 1) % f.length]); if (!edge.has(id)) edge.set(id, []); edge.get(id).push([i, k]) }))
  const next = face.map((f, i) => f.map((v, k) => edge.get(key(v, f[(k + 1) % f.length])).find(e => e[0] !== i)[0]))

  // ---- which piece a face belongs to
  const region = names.map(b => { const r = REGION.find(r => r[0].test(b))[1]; return r === 'arm' || r === 'hand' || r === 'leg' || r === 'foot' ? r + b.slice(-2) : r })
  let label = face.map(f => { const s = {}; for (const v of f) for (const [b, w] of hang[v]) s[region[b]] = (s[region[b]] ?? 0) + w; return Object.entries(s).sort((a, b) => b[1] - a[1])[0][0] })
  // ragged edges are smoothed: a face goes along with most of its neighbours; what is cut off from its piece goes to the piece round it
  const steady = keep => {
    for (let round = 0; round < 12; round++) {
      let moved = 0
      label = label.map((l, i) => { if (keep?.(i)) return l; const s = {}; for (const j of next[i]) if (!keep?.(j)) s[label[j]] = (s[label[j]] ?? 0) + 1; const [b] = Object.entries(s).sort((a, b) => b[1] - a[1]); if (b && b[0] !== l && b[1] > (s[l] ?? 0) + 1) { moved++; return b[0] } return l })
      if (!moved) break
    }
    for (let round = 0; round < 8; round++) {
      const parts = pieces(), most = {}
      for (const p of parts) if (!most[p.label] || p.list.length > most[p.label]) most[p.label] = p.list.length
      let moved = 0
      for (const p of parts) if (p.list.length < most[p.label] && !keep?.(p.list[0])) {
        const s = {}; for (const i of p.list) for (const j of next[i]) if (label[j] !== p.label && !keep?.(j)) s[label[j]] = (s[label[j]] ?? 0) + 1
        const [b] = Object.entries(s).sort((a, b) => b[1] - a[1]); if (b) { for (const i of p.list) label[i] = b[0]; moved++ }
      }
      if (!moved) break
    }
  }
  const pieces = () => {
    const seen = new Uint8Array(F), o = []
    for (let i = 0; i < F; i++) if (!seen[i]) { const list = [i]; seen[i] = 1; for (let k = 0; k < list.length; k++) for (const j of next[list[k]]) if (!seen[j] && label[j] === label[i]) { seen[j] = 1; list.push(j) } o.push({label: label[i], list}) }
    return o
  }
  steady()
  const across = {} // the thin way through a hand: where the palm looks, roughly
  for (const s of ['.L', '.R']) {
    const l = mid.filter((_, i) => label[i] === 'hand' + s), c = [0, 1, 2].map(k => l.reduce((a, p) => a + p[k], 0) / l.length), M = [0, 1, 2].map(a => [0, 1, 2].map(b => l.reduce((t, p) => t + (p[a] - c[a]) * (p[b] - c[b]), 0)))
    // the smallest axis: the largest of what is left when the matrix is taken from its trace
    const T = M[0][0] + M[1][1] + M[2][2], N = M.map((r, a) => r.map((x, b) => (a === b ? T : 0) - x)); let v = [1, 0.3, 0.2]
    for (let k = 0; k < 400; k++) v = unit(N.map(r => dot(r, v)))
    across['hand' + s] = v
  }
  const towards = l => l.startsWith('foot') ? [0, 1, 0] : across[l] ?? [0, 0, 1]
  // normals smoothed a little, so that knuckles and the navel do not tear holes
  let smooth = normal
  for (let k = 0; k < 4; k++) smooth = smooth.map((v, i) => unit([0, 1, 2].map(c => 2 * v[c] + next[i].reduce((s, j) => s + (label[j] === label[i] ? smooth[j][c] : 0), 0))))
  label = label.map((l, i) => l === 'head' ? l : l + (dot(smooth[i], towards(l)) > 0 ? ' +' : ' -'))
  steady(i => label[i] === 'head')
  inside.forEach((x, i) => { if (x) label[i] = 'inside' })

  // ---- each piece flat
  const uv = [], corner = face.map(f => f.map(() => -1)), report = []
  const all = pieces().map(p => ({...p, kind: p.label.split(/[ .]/)[0]}))
  const cut = seam(all.find(p => p.label === 'head' && p.list.length > 2000).list)
  for (const p of all) {
    // points of the piece: the corners round a point that hang together inside it
    const mine = new Set(p.list), up = new Map(), find = a => { while (up.get(a) !== a) a = up.get(a); return a }
    for (const i of p.list) face[i].forEach((_, k) => up.set(4 * i + k, 4 * i + k))
    for (const i of p.list) face[i].forEach((v, k) => {
      const w = face[i][(k + 1) % face[i].length], id = key(v, w); if (p.label === 'head' && cut.has(id)) return
      const e = edge.get(id).find(e => e[0] !== i); if (!mine.has(e[0])) return
      const j = e[0], g = face[j]; up.set(find(4 * i + k), find(4 * j + g.indexOf(v))); up.set(find(4 * i + (k + 1) % face[i].length), find(4 * j + g.indexOf(w)))
    })
    const id = new Map(), X = [], poly = p.list.map(i => face[i].map((v, k) => { const r = find(4 * i + k); if (!id.has(r)) { id.set(r, id.size); X.push(at(v)) } return id.get(r) }))
    p.poly = poly; p.X = X
    const loops = rims(poly)
    p.open = loops.length
    const dir = p.kind === 'inside' ? null : towards(p.label.split(' ')[0])
    if (p.label === 'head') p.flat = p.list.length > 2000 ? unroll(p, loops) : round(p, loops)
    else if (p.kind === 'inside') p.flat = round(p, loops)
    else p.flat = relax(p, project(X, p.label.endsWith('-') ? dir.map(x => -x) : dir))
    p.flips = turned(p)
  }
  // ---- all pieces into the picture
  const head = all.find(p => p.label === 'head' && p.list.length > 2000), rest = all.filter(p => p !== head)
  put(head, MARGIN, MARGIN, 1 - 2 * MARGIN, 0.5 - 2 * MARGIN)
  for (const p of rest) { upright(p); p.wide *= DENSE[p.kind] ?? 1; p.high *= DENSE[p.kind] ?? 1 }
  let lo = 0, hi = 10
  for (let k = 0; k < 40; k++) { const s = (lo + hi) / 2; if (shelve(rest, s)) lo = s; else hi = s }
  shelve(rest, lo)
  for (const p of rest) put(p, p.x, 0.5 + p.y, p.turn ? p.high * lo : p.wide * lo, p.turn ? p.wide * lo : p.high * lo)
  for (const p of all) {
    const first = uv.length / 2
    for (const q of p.place) uv.push(q[0], q[1])
    p.list.forEach((i, k) => { corner[i] = p.poly[k].map(v => v + first) })
    const flatArea = p.poly.reduce((s, f) => s + Math.abs(shoelace(f.map(v => p.place[v]))), 0), skin = p.list.reduce((s, i) => s + area[i], 0)
    report.push({name: p.label, faces: p.list.length, cm2: 1e4 * skin, share: flatArea, rims: p.open, flips: p.flips, dots: Math.sqrt(flatArea * 4096 ** 2 / (1e4 * skin))})
  }
  return {uv: Float32Array.from(uv), corner, report}

  // where the head is opened: from the back of the neck up over the crown, stopping well behind the hairline
  function seam(list) {
    const mine = new Set(list), near = new Map(), rim = new Set()
    const link = (a, b) => { if (!near.has(a)) near.set(a, []); near.get(a).push(b) }
    for (const i of list) face[i].forEach((v, k) => { const w = face[i][(k + 1) % face[i].length], j = next[i][k]; if (mine.has(j)) { link(v, w) } else if (!inside[j]) { rim.add(v); rim.add(w) } })
    const pts = [...near.keys()], top = Math.max(...pts.map(v => P[3 * v + 1])), low = Math.min(...pts.map(v => P[3 * v + 2]))
    const start = [...rim].filter(v => near.has(v) && P[3 * v + 2] < low + 0.06).sort((a, b) => Math.abs(P[3 * a]) - Math.abs(P[3 * b]))[0]
    const crown = pts.filter(v => P[3 * v + 1] > top - 0.03 && Math.abs(P[3 * v]) < 0.012), end = crown.sort((a, b) => P[3 * b + 2] - P[3 * a + 2])[0]
    const far = new Map([[start, 0]]), from = new Map(), open = new Set([start])
    while (open.size) {
      let v, d = Infinity; for (const q of open) if (far.get(q) < d) { d = far.get(q); v = q }
      open.delete(v); if (v === end) break
      for (const w of near.get(v)) { if (rim.has(w) && w !== start) continue; const x = d + len(sub(at(v), at(w))) * (1 + 150 * Math.abs(P[3 * w])); if (x < (far.get(w) ?? Infinity)) { far.set(w, x); from.set(w, v); open.add(w) } }
    }
    const o = new Set(); for (let v = end; v !== start; v = from.get(v)) { if (v === undefined) throw Error('no way up the back of the head'); o.add(key(v, from.get(v))) }
    return o
  }
}

// the open edges of a piece, as closed ways round, the longest first
function rims(poly) {
  const to = new Map(), has = new Set()
  for (const f of poly) f.forEach((v, k) => has.add(v * 65536 + f[(k + 1) % f.length]))
  for (const f of poly) f.forEach((v, k) => { const w = f[(k + 1) % f.length]; if (!has.has(w * 65536 + v)) { if (!to.has(v)) to.set(v, []); to.get(v).push(w) } })
  const o = []
  while (to.size) { const s = to.keys().next().value, l = []; let v = s; do { l.push(v); const q = to.get(v), w = q.pop(); if (!q.length) to.delete(v); v = w } while (v !== s && to.has(v)); o.push(l) }
  return o.sort((a, b) => b.length - a.length)
}
const tris = poly => poly.flatMap(f => f.length === 3 ? [f] : [[f[0], f[1], f[2]], [f[0], f[2], f[3]], [f[1], f[2], f[3]], [f[1], f[3], f[0]]]) // both ways of halving a face
const shoelace = q => { let s = 0; q.forEach((a, k) => { const b = q[(k + 1) % q.length]; s += a[0] * b[1] - b[0] * a[1] }); return s / 2 }
const turned = p => { const s = p.poly.map(f => shoelace(f.map(v => p.flat[v]))), way = Math.sign(s.reduce((a, b) => a + b, 0)); return s.filter(x => x * way <= 0).length }
const project = (X, d) => { const e = unit(Math.abs(d[1]) > 0.7 ? cross([1, 0, 0], d) : cross([0, 1, 0], d)), g = cross(d, e); return X.map(p => [dot(p, e), dot(p, g)]) }

// every point in the middle of its neighbours, with weights that are changed until all of the skin gets the room it should (Yoshizawa, Belyaev, Seidel 2004:
// "A fast and simple stretch-minimizing mesh parameterization"). As the rim is convex and the weights positive, nothing can ever lie on top of another
function spread({X, poly}, loops, rim, room) {
  const n = X.length, flat = X.map(() => [0, 0]), fixed = new Uint8Array(n), T = tris(poly)
  for (const [v, q] of rim) { flat[v] = [...q]; fixed[v] = 1 }
  const near = Array.from({length: n + loops.length - 1}, () => new Map()), link = (a, b) => { near[a].set(b, 1); near[b].set(a, 1) }
  for (const f of poly) f.forEach((v, k) => link(v, f[(k + 1) % f.length]))
  for (const f of poly) if (f.length === 4) { link(f[0], f[2]); link(f[1], f[3]) }
  loops.slice(1).forEach((l, h) => { flat.push([0, 0]); for (const v of l) link(v, n + h) }) // an opening is held by a point in its middle
  const all = near.map((m, v) => ({v, to: [...m.keys()], w: [...m.values()]})), free = all.filter(q => !fixed[q.v])
  const size = T.map(t => len(cross(sub(X[t[1]], X[t[0]]), sub(X[t[2]], X[t[0]]))) / 2), wish = T.map(t => { const c = [0, 1, 2].map(k => (X[t[0]][k] + X[t[1]][k] + X[t[2]][k]) / 3); return room(c) })
  const settle = (rounds, still) => { for (let k = 0; k < rounds; k++) { let far = 0; for (const {v, to, w} of (k % 2 ? free.toReversed() : free)) { let x = 0, y = 0, s = 0; for (let i = 0; i < to.length; i++) { const q = flat[to[i]]; x += w[i] * q[0]; y += w[i] * q[1]; s += w[i] } x = x / s - flat[v][0]; y = y / s - flat[v][1]; flat[v][0] += 1.7 * x; flat[v][1] += 1.7 * y; far = Math.max(far, Math.abs(x), Math.abs(y)) } if (far < still) break } for (let k = 0; k < 6; k++) for (const {v, to, w} of free) { let x = 0, y = 0, s = 0; for (let i = 0; i < to.length; i++) { const q = flat[to[i]]; x += w[i] * q[0]; y += w[i] * q[1]; s += w[i] } flat[v] = [x / s, y / s] } }
  settle(4000, 1e-6)
  let best = Infinity, kept
  for (let round = 0; round < 40; round++) {
    const sum = new Float64Array(near.length), of = new Float64Array(near.length); let total = 0, a2 = 0, a3 = 0
    T.forEach((t, k) => {
      const [p, q, r] = t.map(v => flat[v]), A = ((q[0] - p[0]) * (r[1] - p[1]) - (r[0] - p[0]) * (q[1] - p[1])) / 2, B = Math.max(Math.abs(A), 1e-12), s = [0, 1, 2].map(c => (X[t[0]][c] * (q[1] - r[1]) + X[t[1]][c] * (r[1] - p[1]) + X[t[2]][c] * (p[1] - q[1])) / (2 * B)), u = [0, 1, 2].map(c => (X[t[0]][c] * (r[0] - q[0]) + X[t[1]][c] * (p[0] - r[0]) + X[t[2]][c] * (q[0] - p[0])) / (2 * B))
      const g = (dot(s, s) + dot(u, u)) / 2 * wish[k] ** 2, a = size[k] * wish[k] ** 2 // how far the picture is pulled here, against how far it may be
      for (const v of t) { sum[v] += a * g; of[v] += a }
      total += a * g; a2 += B; a3 += a
    })
    const pulled = Math.sqrt(total / a3) * Math.sqrt(a2 / a3)
    if (pulled < best * 0.9995) { best = pulled; kept = flat.map(q => [...q]) } else if (round > 6) break
    for (const q of free) q.to.forEach((j, i) => { const s = of[j] ? Math.sqrt(sum[j] / of[j]) : 0; if (s) q.w[i] /= Math.sqrt(s) })
    for (const q of free) { const s = q.w.reduce((a, b) => a + b, 0) / q.w.length; q.w = q.w.map(x => x / s) }
    settle(700, 1e-6)
  }
  return kept.slice(0, n)
}
// head and neck: the neck below, the cut on both sides and above, the face in the middle
function unroll(p, loops) {
  const {X} = p, l = loops.slice().sort((a, b) => way(b) - way(a)), out = l[0], R = out.length
  function way(q) { return q.reduce((s, v, k) => s + len(sub(X[v], X[q[(k + 1) % q.length]])), 0) }
  // the rim is neck + cut + cut back: where the two sides of the cut meet are the ends of the neck's ring. The turning point is the highest and foremost
  const same = new Map(); out.forEach((v, k) => { const id = X[v].map(x => x.toFixed(7)).join(); if (!same.has(id)) same.set(id, []); same.get(id).push(k) })
  const twice = k => same.get(X[out[k]].map(x => x.toFixed(7)).join()).length > 1
  const ends = [...Array(R).keys()].filter(k => twice(k) && (!twice((k + 1) % R) || !twice((k + R - 1) % R)))
  // three such places: both ends of the neck and the tip, which is there once
  const tip = [...Array(R).keys()].filter(k => !twice(k) && twice((k + 1) % R) && twice((k + R - 1) % R))[0]
  if (tip === undefined) throw Error('the cut in the head has no end')
  let a = tip, b = tip; while (twice((a + 1) % R)) a = (a + 1) % R; while (twice((b + R - 1) % R)) b = (b + R - 1) % R
  if (!ends.length) throw Error('the neck is not a ring')
  const path = (i, j) => { const o = [i]; while (i !== j) { i = (i + 1) % R; o.push(i) } return o.map(k => out[k]) }
  const along = (l, q) => { const s = [0]; for (let k = 1; k < l.length; k++) s.push(s[k - 1] + len(sub(X[l[k]], X[l[k - 1]]))); return l.map((v, k) => [v, q(s[k] / s.at(-1))]) }
  const W = 2, H = 1, UP = 0.62 // so much of the cut is the side, the rest lies along the upper edge
  const side = (t, x) => t < UP ? [x, H * (1 - t / UP)] : [x + (W / 2 - x) * (t - UP) / (1 - UP), 0]
  const neck = along(path(a, b), t => [W * t, H]), right = along(path(b, tip), t => side(t, W)), left = along(path(tip, a), t => side(1 - t, 0))
  const face = c => { const [x, y, z] = c, top = p.top ??= Math.max(...X.map(q => q[1])), front = Math.min(1, Math.max(0, (z - 0.02) / 0.05)), d = top - y, on = Math.min(1, Math.max(0, (d - 0.035) / 0.03)) * Math.min(1, Math.max(0, (0.255 - d) / 0.03)), ear = Math.min(1, Math.max(0, (Math.abs(x) - 0.068) / 0.006)); return 0.55 + 1.25 * front * on * (1 - ear) + 0.35 * on * (1 - front) }
  return spread(p, [out, ...loops.filter(q => q !== out)], new Map([...neck, ...right, ...left]), face)
}
// a pocket: its rim as a circle, the bottom in the middle
function round(p, loops) {
  const {X} = p; if (!loops.length) throw Error('a piece without an edge'); const l = loops[0], s = [0]; l.forEach((v, k) => s.push(s[k] + len(sub(X[l[(k + 1) % l.length]], X[v]))))
  const skin = Math.sqrt(p.poly.reduce((a, f) => a + len(cross(sub(X[f[1]], X[f[0]]), sub(X[f[2]], X[f[0]]))), 0) / 2 / Math.PI)
  return spread(p, loops, new Map(l.map((v, k) => [v, [skin * (1 + Math.cos(s[k] / s.at(-1) * 2 * Math.PI)), skin * (1 + Math.sin(s[k] / s.at(-1) * 2 * Math.PI))]])), () => 1)
}
// a shell that is almost flat: every face as stiff as possible (Liu and others 2008, "A local/global approach to mesh parameterization"), from its shadow on a wall
function relax({X, poly}, flat) {
  const T = tris(poly), n = X.length, plain = T.map(t => { const a = sub(X[t[1]], X[t[0]]), b = sub(X[t[2]], X[t[0]]), e = unit(a), m = cross(a, b), g = unit(cross(m, e)); return [[0, 0], [dot(a, e), 0], [dot(b, e), dot(b, g)]] })
  const cot = plain.map(q => [0, 1, 2].map(k => { const o = q[k], a = q[(k + 1) % 3], b = q[(k + 2) % 3], u = [a[0] - o[0], a[1] - o[1]], v = [b[0] - o[0], b[1] - o[1]]; return Math.min(5, Math.max(0.05, (u[0] * v[0] + u[1] * v[1]) / Math.max(1e-12, Math.abs(u[0] * v[1] - u[1] * v[0])))) }))
  const near = Array.from({length: n}, () => new Map())
  T.forEach((t, k) => { for (let c = 0; c < 3; c++) { const a = t[(c + 1) % 3], b = t[(c + 2) % 3], w = cot[k][c]; near[a].set(b, (near[a].get(b) ?? 0) + w); near[b].set(a, (near[b].get(a) ?? 0) + w) } })
  const all = near.map(m => ({to: [...m.keys()], w: [...m.values()], s: [...m.values()].reduce((a, b) => a + b, 0)})), way = Math.sign(T.reduce((s, t) => s + shoelace(t.map(v => flat[v])), 0))
  for (let round = 0; round < 120; round++) {
    const goal = Array.from({length: n}, () => [0, 0])
    T.forEach((t, k) => {
      // the turn that fits best between the face as it is and as it lies
      let a = 0, b = 0; const q = plain[k]
      for (let c = 0; c < 3; c++) { const i = (c + 1) % 3, j = (c + 2) % 3, w = cot[k][c], u = [q[i][0] - q[j][0], way * (q[i][1] - q[j][1])], v = [flat[t[i]][0] - flat[t[j]][0], flat[t[i]][1] - flat[t[j]][1]]; a += w * (u[0] * v[0] + u[1] * v[1]); b += w * (u[0] * v[1] - u[1] * v[0]) }
      const l = Math.hypot(a, b) || 1; a /= l; b /= l
      for (let c = 0; c < 3; c++) { const i = (c + 1) % 3, j = (c + 2) % 3, w = cot[k][c], u = [q[i][0] - q[j][0], way * (q[i][1] - q[j][1])], x = w * (a * u[0] - b * u[1]), y = w * (b * u[0] + a * u[1]); goal[t[i]][0] += x; goal[t[i]][1] += y; goal[t[j]][0] -= x; goal[t[j]][1] -= y }
    })
    // conjugate gradients for both axes, from where they are
    for (let c = 0; c < 2; c++) {
      const A = x => all.map((q, i) => { let s = q.s * x[i]; for (let k = 0; k < q.to.length; k++) s -= q.w[k] * x[q.to[k]]; return s + (i ? 0 : x[0]) }), x = flat.map(q => q[c]), Ax = A(x), r = x.map((_, i) => goal[i][c] + (i ? 0 : x[0]) - Ax[i]), z = r.map((v, i) => v / all[i].s), d = z.slice()
      let rz = r.reduce((s, v, i) => s + v * z[i], 0); const first = rz
      for (let k = 0; k < 60 && rz > 1e-10 * first && rz > 1e-24; k++) { const q = A(d), a = rz / d.reduce((s, v, i) => s + v * q[i], 0); for (let i = 0; i < n; i++) { x[i] += a * d[i]; r[i] -= a * q[i]; z[i] = r[i] / all[i].s } const m = r.reduce((s, v, i) => s + v * z[i], 0); for (let i = 0; i < n; i++) d[i] = z[i] + m / rz * d[i]; rz = m }
      x.forEach((v, i) => { flat[i][c] = v })
    }
  }
  return flat
}
// turned so that it needs the smallest box
function upright(p) {
  let best = Infinity, way = 0
  const box = a => { const c = Math.cos(a), s = Math.sin(a); let b = [9e9, 9e9, -9e9, -9e9]; for (const q of p.flat) { const x = c * q[0] - s * q[1], y = s * q[0] + c * q[1]; b = [Math.min(b[0], x), Math.min(b[1], y), Math.max(b[2], x), Math.max(b[3], y)] } return b }
  for (let k = 0; k < 90; k++) { const b = box(k * Math.PI / 180), s = (b[2] - b[0]) * (b[3] - b[1]); if (s < best) { best = s; way = k * Math.PI / 180 } }
  const c = Math.cos(way), s = Math.sin(way); p.flat = p.flat.map(q => [c * q[0] - s * q[1], s * q[0] + c * q[1]]); const b = box(0); p.wide = b[2] - b[0]; p.high = b[3] - b[1]
}
// boxes into a field 1 wide and 0.5 high: the longest first, each as low as it goes
function shelve(list, s) {
  let sky = [[0, 0, 1]] // from, height, width
  for (const p of list.slice().sort((a, b) => Math.max(b.wide, b.high) - Math.max(a.wide, a.high))) {
    let best
    for (const turn of [false, true]) {
      const w = (turn ? p.high : p.wide) * s + 2 * MARGIN, h = (turn ? p.wide : p.high) * s + 2 * MARGIN
      for (let i = 0; i < sky.length; i++) { const x = sky[i][0]; if (x + w > 1) break; let y = 0; for (let j = i; j < sky.length && sky[j][0] < x + w; j++) y = Math.max(y, sky[j][1]); if (y + h <= 0.5 && (!best || y + h < best.y + best.h - 1e-9)) best = {x, y, w, h, turn} }
    }
    if (!best) return false
    p.x = best.x + MARGIN; p.y = best.y + MARGIN; p.turn = best.turn
    const o = [], a = best.x, b = best.x + best.w
    for (const [x, y, w] of sky) { if (x + w <= a || x >= b) o.push([x, y, w]); else { if (x < a) o.push([x, y, a - x]); if (x + w > b) o.push([b, y, x + w - b]) } }
    o.push([a, best.y + best.h, best.w]); sky = o.sort((p, q) => p[0] - q[0])
  }
  return true
}
function put(p, x, y, w, h) {
  let b = [9e9, 9e9, -9e9, -9e9]; const f = p.turn ? p.flat.map(q => [q[1], -q[0]]) : p.flat
  for (const q of f) b = [Math.min(b[0], q[0]), Math.min(b[1], q[1]), Math.max(b[2], q[0]), Math.max(b[3], q[1])]
  p.place = f.map(q => [x + (q[0] - b[0]) / (b[2] - b[0]) * w, y + (q[1] - b[1]) / (b[3] - b[1]) * h])
}

// the layout after the engine's first refinement: where the middle of a face, the middles of its edges and its corners lie (the rules of human::refine, whose
// edges stay edges). [middle, corner k, middle of the edge from k to the next]
export function finer(corner, uv) {
  const n = uv.length / 2, edge = new Map(), key = (a, b) => Math.min(a, b) * 262144 + Math.max(a, b), at = v => [uv[2 * v], uv[2 * v + 1]], mean = l => [0, 1].map(c => l.reduce((s, q) => s + q[c], 0) / l.length)
  corner.forEach((f, i) => f.forEach((v, k) => { const id = key(v, f[(k + 1) % f.length]); if (!edge.has(id)) edge.set(id, {a: v, b: f[(k + 1) % f.length], of: []}); edge.get(id).of.push(i) }))
  const middle = corner.map(f => mean(f.map(at))), round = Array.from({length: n}, () => ({edges: [], faces: [], rim: []}))
  corner.forEach((f, i) => f.forEach(v => round[v].faces.push(i)))
  for (const e of edge.values()) {
    const m = mean([at(e.a), at(e.b)])
    e.at = e.of.length === 1 ? m : mean([m, mean(e.of.map(i => middle[i]))])
    round[e.a].edges.push(m); round[e.b].edges.push(m)
    if (e.of.length === 1) { round[e.a].rim.push(e.b); round[e.b].rim.push(e.a) }
  }
  const moved = round.map(({edges, faces, rim}, v) => {
    const p = at(v), m = edges.length
    if (rim.length) return rim.length === 2 && m > 2 ? [0, 1].map(c => 0.75 * p[c] + 0.125 * (at(rim[0])[c] + at(rim[1])[c])) : p
    const F = mean(faces.map(i => middle[i])), R = mean(edges); return [0, 1].map(c => (F[c] + 2 * R[c] + (m - 3) * p[c]) / m)
  })
  return corner.map((f, i) => ({middle: middle[i], corner: f.map(v => moved[v]), edge: f.map((v, k) => edge.get(key(v, f[(k + 1) % f.length])).at)}))
}
