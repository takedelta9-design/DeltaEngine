// The engine's bones out of Humanoit's 342 joints, and its body turned into the pose the engine's people are modelled in.
export const FINGERS = {thumb: 1, index: 2, middle: 3, ring: 4, pinky: 5}, TOES = {bigtoe: 1, indextoe: 2, middletoe: 3, ringtoe: 4, littletoe: 5}
// name, what it hangs on, part (0 head, 1 torso, 2 arms, 3 hands, 4 legs, 5 feet), Humanoit's joint, or how far it lies between two
export const BONES = [
  ['root', '', 1, 'pelvis'], ['spine05', 'root', 1, 'spine_01'], ['spine04', 'spine05', 1, 'spine_02'], ['spine03', 'spine04', 1, 'spine_03'], ['spine02', 'spine03', 1, 'spine_04'], ['spine01', 'spine02', 1, 'spine_05'],
  ['neck01', 'spine01', 1, 'neck_01'], ['neck02', 'neck01', 0, 'neck_02'], ['neck03', 'neck02', 0, ['neck_02', 'head', 0.46]], ['head', 'neck03', 0, 'head'], ['jaw', 'head', 0, 'jaw'],
]
for (const [e, l] of [['.L', '_l'], ['.R', '_r']]) {
  const b = (n, on, part, at) => BONES.push([n + e, on, part, Array.isArray(at) ? [at[0] + (at[0] === 'pelvis' ? '' : l), at[1] + l, at[2]] : at + l])
  b('pelvis', 'root', 1, ['pelvis', 'thigh', 0.4])
  b('breast', 'spine02', 1, 'breast')
  b('eye', 'head', 0, 'eye')
  b('clavicle', 'spine01', 1, 'clavicle')
  b('shoulder01', 'clavicle' + e, 1, ['clavicle', 'upperarm', 0.62])
  b('upperarm01', 'shoulder01' + e, 2, 'upperarm')
  b('upperarm02', 'upperarm01' + e, 2, ['upperarm', 'lowerarm', 0.32])
  b('lowerarm01', 'upperarm02' + e, 2, 'lowerarm')
  b('lowerarm02', 'lowerarm01' + e, 2, ['lowerarm', 'hand', 0.5])
  b('wrist', 'lowerarm02' + e, 3, 'hand')
  for (const [f, k] of Object.entries(FINGERS)) {
    if (k > 1) b('metacarpal' + (k - 1), 'wrist' + e, 3, f + '_metacarpal')
    for (const j of [1, 2, 3]) b(`finger${k}-${j}`, j > 1 ? `finger${k}-${j - 1}${e}` : k > 1 ? `metacarpal${k - 1}${e}` : 'wrist' + e, 3, `${f}_0${j}`)
  }
  b('upperleg01', 'pelvis' + e, 4, 'thigh')
  b('upperleg02', 'upperleg01' + e, 4, ['thigh', 'calf', 0.24])
  b('lowerleg01', 'upperleg02' + e, 4, 'calf')
  b('lowerleg02', 'lowerleg01' + e, 4, ['calf', 'foot', 0.49])
  b('foot', 'lowerleg02' + e, 5, 'foot')
  for (const [t, k] of Object.entries(TOES)) for (const j of [1, 2]) b(`toe${k}-${j}`, j > 1 ? `toe${k}-1${e}` : 'foot' + e, 5, `${t}_0${j}`)
}
// a limb of two bones: which joint begins it, which ends it, its second bone and where that takes over
const HALF = {upperarm: ['lowerarm', 'upperarm01', 'upperarm02', 0.32], lowerarm: ['hand', 'lowerarm01', 'lowerarm02', 0.5], thigh: ['calf', 'upperleg01', 'upperleg02', 0.24], calf: ['foot', 'lowerleg01', 'lowerleg02', 0.49]}

const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]], dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2], len = a => Math.hypot(...a)
const unit = a => a.map(x => x / len(a)), cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
const mul = (m, v) => [dot(m[0], v), dot(m[1], v), dot(m[2], v)], mm = (a, b) => a.map(r => [0, 1, 2].map(c => r[0] * b[0][c] + r[1] * b[1][c] + r[2] * b[2][c])), tr = m => [0, 1, 2].map(r => [m[0][r], m[1][r], m[2][r]])
const ONE = [[1, 0, 0], [0, 1, 0], [0, 0, 1]]
function arc(a, b) {
  a = unit(a); b = unit(b)
  const v = cross(a, b), c = dot(a, b), K = [[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]], K2 = mm(K, K)
  return ONE.map((r, i) => r.map((x, j) => x + K[i][j] + K2[i][j] / (1 + c)))
}
const frame = (a, b) => { const x = unit(a), y = unit(sub(b, x.map(q => q * dot(b, x)))); return tr([x, y, cross(x, y)]) }

export function skeleton(h, mesh, fine, joints, measure) {
  const names = h.body.jointNames, id = new Map(names.map((n, i) => [n, i])), parents = h.body.parents
  const at = n => [...joints.subarray(3 * id.get(n), 3 * id.get(n) + 3)]
  const old = n => { const l = n.endsWith('_r'), v = measure.joints[l ? n.slice(0, -2) + '_l' : n]; return [l ? -v[0] / 1000 : v[0] / 1000, v[1] / 1000, v[2] / 1000] }
  const main = names.filter(n => measure.joints[n] || measure.joints[n.replace(/_r$/, '_l')]), spot = new Map(main.map((n, i) => [n, i]))
  const up = j => { while (!spot.has(names[j])) j = parents[j]; return spot.get(names[j]) }
  const own = names.map((_, j) => j === 0 ? spot.get('pelvis') : up(j))
  const parent = main.map(n => n === 'pelvis' ? -1 : up(parents[id.get(n)]))
  const split = n => /_[lr]$/.test(n) ? [n.slice(0, -2), n.slice(-2)] : [n, '']
  // how each main bone is turned, and how it is stretched to measure places on the measuring body
  const turn = [], long = []
  const trunk = (old('neck_01')[1] - old('thigh_l')[1]) / (at('neck_01')[1] - at('thigh_l')[1])
  main.forEach((n, i) => {
    const [b, e] = split(n), to = (f, x, y) => sub(f(y), f(x))
    turn[i] = ONE; long[i] = 1
    if (HALF[b]) {
      const end = HALF[b][0] + e
      turn[i] = arc(to(at, n, end), to(old, n, end)); long[i] = len(to(old, n, end)) / len(to(at, n, end))
    } else if (b === 'hand' || FINGERS[b.split('_')[0]]) {
      const q = f => [to(f, 'hand' + e, 'middle_01' + e), to(f, 'pinky_01' + e, 'index_01' + e)], [a, c] = [q(at), q(old)]
      turn[i] = mm(frame(...c), tr(frame(...a))); long[i] = len(c[0]) / len(a[0])
    } else if (b === 'foot' || b === 'ball' || b.includes('toe')) {
      const q = f => to(f, 'foot' + e, 'ball' + e), flat = v => [v[0], 0, v[2]]
      turn[i] = arc(flat(q(at)), flat(q(old))); long[i] = len(q(old)) / len(q(at))
    } else if (n !== 'head' && !n.startsWith('neck')) long[i] = trunk
  })
  // weights: every one of its joints goes to the main bone above it; for the engine the limbs are cut in two and the ball of the foot goes to the toes
  const bone = new Map(BONES.map((b, i) => [b[0], i])), {offsets, jointIds, weights} = h.body
  const mainW = [], boneW = []
  const E = e => e === '_l' ? '.L' : '.R', smooth = t => { t = Math.min(1, Math.max(0, t)); return t * t * (3 - 2 * t) }
  const plain = new Map(BONES.filter(b => typeof b[3] === 'string').map(b => [b[3], bone.get(b[0])]))
  for (const v of mesh.corner) {
    const m = new Map(), o = new Map(), p = [fine[3 * v], fine[3 * v + 1], fine[3 * v + 2]]
    let all = 0
    for (let k = offsets[v]; k < offsets[v + 1]; k++) { const b = own[jointIds[k]]; m.set(b, (m.get(b) ?? 0) + weights[k]); all += weights[k] }
    const put = (b, w) => { if (w > 0) o.set(b, (o.get(b) ?? 0) + w) }
    for (const [b, w0] of m) {
      const w = w0 / all, n = main[b], [s, e] = split(n)
      m.set(b, w)
      if (HALF[s]) {
        const [end, first, second, cut] = HALF[s], a = at(n), d = sub(at(end + e), a), t = dot(sub(p, a), d) / dot(d, d), k = smooth((t - cut + 0.2) / 0.45)
        put(bone.get(first + E(e)), w * (1 - k)); put(bone.get(second + E(e)), w * k)
      } else if (s === 'ball') {
        // the two toes this point lies between
        const l = Object.keys(TOES).map(t => [Math.abs(p[0] - at(t + '_01' + e)[0]), bone.get(`toe${TOES[t]}-1${E(e)}`)]).sort((x, y) => x[0] - y[0]), k = l[1][0] / (l[0][0] + l[1][0] + 1e-9)
        put(l[0][1], w * k); put(l[1][1], w * (1 - k))
      } else put(plain.get(n), w)
    }
    mainW.push([...m]); boneW.push([...o])
  }
  // the engine's pose: every main joint is carried by the bone it hangs on, the hips stay in one place. This is linear, so it holds for differences too
  const HIP = [0, 0.049, 0.012]
  function pose(corner, joint, parts, shift) {
    const A = main.map(n => { const j = 3 * id.get(n); return [joint[j], joint[j + 1], joint[j + 2]] }), B = []
    main.forEach((n, i) => { B[i] = parent[i] < 0 ? A[i] : mul(turn[parent[i]], sub(A[i], A[parent[i]])).map((x, c) => x + B[parent[i]][c]) })
    const l = B[spot.get('thigh_l')], r = B[spot.get('thigh_r')], by = [0, 1, 2].map(c => (shift ? HIP[c] : 0) - (l[c] + r[c]) / 2)
    const M = main.map((_, i) => { const q = mul(turn[i], A[i]); return [0, 1, 2].map(c => B[i][c] - q[c] + by[c]) })
    const P = new Float64Array(corner.length)
    for (let v = 0; v < mainW.length; v++) {
      const p = [corner[3 * v], corner[3 * v + 1], corner[3 * v + 2]]
      for (const [b, w] of mainW[v]) { const q = mul(turn[b], p); for (let c = 0; c < 3; c++) P[3 * v + c] += w * (q[c] + M[b][c]) }
    }
    const H = M[spot.get('head')], D = parts.map((x, i) => x + H[i % 3])
    return {corner: P, parts: D, main: B.map(b => b.map((x, c) => x + by[c]))}
  }
  // places on the measuring body: carried and stretched by the bones, then the rest of the way by the steering points
  const hip = [0, 1, 2].map(c => (at('thigh_l')[c] + at('thigh_r')[c]) / 2), hipOld = [0, 1, 2].map(c => (old('thigh_l')[c] + old('thigh_r')[c]) / 2)
  const goal = main.map(n => {
    const [b, e] = split(n)
    return (e && b !== 'clavicle') || n === 'head' ? old(n) : at(n).map((x, c) => hipOld[c] + (x - hip[c]) * trunk)
  })
  const carried = (p, w) => {
    const o = [0, 0, 0]
    for (const [b, k] of w) { const q = mul(turn[b], sub(p, at(main[b]))); for (let c = 0; c < 3; c++) o[c] += k * (q[c] * long[b] + goal[b][c]) }
    return o
  }
  function measured(corner, parts) {
    const pts = [], off = []
    for (const [v, x, y, z] of measure.steer) {
      const c = mesh.at[v], p = [corner[3 * c], corner[3 * c + 1], corner[3 * c + 2]], q = carried(p, mainW[c]), d = [x / 1000 - q[0], y / 1000 - q[1], z / 1000 - q[2]]
      pts.push(p); off.push(d)
      if (p[0] > 1e-5) { pts.push([-p[0], p[1], p[2]]); off.push([-d[0], d[1], d[2]]) }
    }
    const n = pts.length, N = n + 4, G = Array.from({length: N}, (_, i) => Float64Array.from({length: N + 3}, (_, j) => {
      if (j >= N) return i < n ? off[i][j - N] : 0
      if (i < n && j < n) return i === j ? 1e-5 : len(sub(pts[i], pts[j]))
      if (i >= n && j >= n) return 0
      const [p, k] = i < n ? [pts[i], j - n] : [pts[j], i - n]
      return k ? p[k - 1] : 1
    }))
    for (let c = 0; c < N; c++) {
      let b = c
      for (let r = c + 1; r < N; r++) if (Math.abs(G[r][c]) > Math.abs(G[b][c])) b = r
      ;[G[c], G[b]] = [G[b], G[c]]
      for (let r = c + 1; r < N; r++) { const k = G[r][c] / G[c][c]; if (k) for (let j = c; j < N + 3; j++) G[r][j] -= k * G[c][j] }
    }
    const S = Array.from({length: N}, () => [0, 0, 0])
    for (let r = N - 1; r >= 0; r--) for (let a = 0; a < 3; a++) { let x = G[r][N + a]; for (let j = r + 1; j < N; j++) x -= G[r][j] * S[j][a]; S[r][a] = x / G[r][r] }
    const place = (p, w) => {
      const o = carried(p, w)
      for (let i = 0; i < N; i++) { const k = i < n ? len(sub(p, pts[i])) : i === n ? 1 : p[i - n - 1]; for (let a = 0; a < 3; a++) o[a] += k * S[i][a] }
      return o
    }
    const out = []
    for (let c = 0; c < mainW.length; c++) out.push(...place([corner[3 * c], corner[3 * c + 1], corner[3 * c + 2]], mainW[c]))
    const head = [[spot.get('head'), 1]]
    for (let i = 0; i < parts.length; i += 3) out.push(...place([parts[i], parts[i + 1], parts[i + 2]], head))
    return out
  }
  return {main, spot, pose, measured, boneW, turn}
}
