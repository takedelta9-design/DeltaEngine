// Brows: a thin shell over the skin along Humanoit's three brow marks (inner end, arch, tail). The engine grows single hairs on it, as many as the
// picture allows. name, thickness, how much higher the arch, how far inwards it begins and outwards it ends (metres), picture
const STYLES = [
  ['natural', 1.0, 0, 0.0100, 0.0025, 'brow_full.png'], ['soft', 0.9, 0.0003, 0.0110, 0.002, 'brow_thin.png'], ['full', 1.28, 0.0002, 0.0090, 0.003, 'brow_full.png'],
  ['straight', 1.05, -0.0016, 0.0098, 0.002, 'brow_full.png'], ['arched', 0.85, 0.0018, 0.0112, 0.0035, 'brow_full.png'], ['thin', 0.6, 0.0008, 0.0115, 0.003, 'brow_full.png'],
  ['short', 0.95, 0, 0.0115, -0.005, 'brow_thin.png'], ['heavy', 1.5, -0.0008, 0.0080, 0.003, 'brow_full.png'],
]
export const pictures = ['brow_full.png', 'brow_thin.png']
const LONG = 28, WIDE = 6
export function brows(mesh, base, mark) {
  const p = i => [base[3 * i], base[3 * i + 1], base[3 * i + 2]]
  // the skin in front, as triangles seen from the front
  const [inner, arch, tail] = mark, tris = []
  for (const f of mesh.face) for (const t of f.length === 4 ? [[f[0], f[1], f[2]], [f[0], f[2], f[3]]] : [f]) {
    const q = t.map(p)
    if (q.every(a => Math.abs(a[1] - arch[1]) < 0.045 && a[2] > arch[2] - 0.05 && Math.abs(a[0]) < 0.085)) tris.push([t, q])
  }
  function onto(x, y) {
    let best = null
    for (const [t, [a, b, c]] of tris) {
      const d = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
      if (d <= 1e-12) continue // turned away
      const v = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / d, w = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / d, u = 1 - v - w
      if (Math.min(u, v, w) < -1e-6) continue
      const z = u * a[2] + v * b[2] + w * c[2]
      if (!best || z > best.z) {
        const n = [(b[1] - a[1]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[1] - a[1]), (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]), d], l = Math.hypot(...n)
        best = {z, ref: t, w: [u, v, w], off: n.map(k => k / l * 0.0003)}
      }
    }
    if (!best) throw Error(`no skin at the brow ${x} ${y}`)
    return best
  }
  return STYLES.map(([name, thick, up, from, further, tex]) => {
    const pts = [], out = []
    for (const side of [1, -1]) {
      const first = pts.length, A = [from, inner[1] - 0.0005], C = [tail[0] + further, tail[1] - further * 0.35], M = [arch[0], arch[1] + up]
      // a curve through the three marks
      const m = (M[0] - A[0]) / (C[0] - A[0]), ctrl = [0, 1].map(k => (M[k] - (1 - m) ** 2 * A[k] - m * m * C[k]) / (2 * m * (1 - m)))
      const at = s => [0, 1].map(k => (1 - s) ** 2 * A[k] + 2 * s * (1 - s) * ctrl[k] + s * s * C[k])
      for (let i = 0; i <= LONG; i++) for (let j = 0; j <= WIDE; j++) {
        const s = i / LONG, a = at(s), b = at(Math.min(1, s + 0.01)), c = at(Math.max(0, s - 0.01)), d = [b[0] - c[0], b[1] - c[1]], l = Math.hypot(...d)
        const h = thick * (0.0088 + 0.0030 * Math.sin(Math.PI * Math.min(1, s * 1.3)) - 0.0066 * Math.max(0, (s - 0.45) / 0.55) ** 1.4), v = (j / WIDE - 0.5) * h
        const o = onto(side * (a[0] - d[1] / l * v), a[1] + d[0] / l * v)
        pts.push({ref: o.ref, w: o.w, off: o.off, uv: [s * 0.96 + 0.02, 0.98 - 0.96 * j / WIDE]})
      }
      for (let i = 0; i < LONG; i++) for (let j = 0; j < WIDE; j++) {
        const q = first + i * (WIDE + 1) + j, r = q + WIDE + 1
        out.push(...(side > 0 ? [q, r, q + 1, q + 1, r, r + 1] : [q, q + 1, r, q + 1, r + 1, r]))
      }
    }
    return {name, tex, pts, tris: out}
  })
}
