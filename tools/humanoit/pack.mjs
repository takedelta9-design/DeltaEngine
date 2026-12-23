// Packs a skin the way a graphics card reads it (see src/studio.rs, `pressed`): colour as BC7 (mode 6), relief as BC5, with all smaller sizes.
// File: "SK4K", number of levels, side of the first level, then the levels one after the other. Runs beside the main program, one picture each.
import {parentPort, workerData} from 'node:worker_threads'
import {writeFileSync, renameSync} from 'node:fs'

const LIN = Float32Array.from({length: 256}, (_, i) => { const c = i / 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4 })
const SRGB = Uint8Array.from({length: 65536}, (_, i) => { const l = i / 65535; return Math.round(255 * (l <= 0.0031308 ? 12.92 * l : 1.055 * l ** (1 / 2.4) - 0.055)) })
const W16 = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64]

// two end colours of 7 bits and a lowest one that is always set, sixteen steps between them
export function bc7(a, n) {
  const out = new Uint32Array(n * n / 4), b = new Float64Array(48), q = new Int32Array(6), best = new Int32Array(6), ix = new Uint8Array(16), keep = new Uint8Array(16), pal = new Float64Array(48), e = new Float64Array(6)
  for (let by = 0, at = 0; by < n; by += 4) for (let bx = 0; bx < n; bx += 4, at += 4) {
    const m = [0, 0, 0]
    for (let y = 0; y < 4; y++) for (let x = 0; x < 4; x++) { const o = 3 * ((by + y) * n + bx + x), i = 3 * (4 * y + x); for (let c = 0; c < 3; c++) m[c] += b[i + c] = a[o + c] }
    let rr = 0, rg = 0, rb = 0, gg = 0, gb = 0, bb = 0
    for (let c = 0; c < 3; c++) m[c] /= 16
    for (let i = 0; i < 48; i += 3) { const r = b[i] - m[0], g = b[i + 1] - m[1], u = b[i + 2] - m[2]; rr += r * r; rg += r * g; rb += r * u; gg += g * g; gb += g * u; bb += u * u }
    let vx = rr + rg + rb + 1e-3, vy = rg + gg + gb + 1e-3, vz = rb + gb + bb + 1e-3
    for (let k = 0; k < 6; k++) { const x = rr * vx + rg * vy + rb * vz, y = rg * vx + gg * vy + gb * vz, z = rb * vx + gb * vy + bb * vz, l = Math.sqrt(x * x + y * y + z * z) + 1e-9; vx = x / l; vy = y / l; vz = z / l }
    let lo = 1e9, hi = -1e9
    for (let i = 0; i < 48; i += 3) { const t = (b[i] - m[0]) * vx + (b[i + 1] - m[1]) * vy + (b[i + 2] - m[2]) * vz; if (t < lo) lo = t; if (t > hi) hi = t }
    e[0] = m[0] + vx * lo; e[1] = m[1] + vy * lo; e[2] = m[2] + vz * lo; e[3] = m[0] + vx * hi; e[4] = m[1] + vy * hi; e[5] = m[2] + vz * hi
    let least = Infinity
    for (let step = 0; step < 3; step++) {
      for (let c = 0; c < 6; c++) q[c] = Math.min(127, Math.max(0, Math.floor((e[c] - 1) / 2 + 0.5)))
      for (let i = 0; i < 16; i++) for (let c = 0; c < 3; c++) pal[3 * i + c] = ((64 - W16[i]) * (2 * q[c] + 1) + W16[i] * (2 * q[c + 3] + 1) + 32) >> 6
      let sum = 0, aa = 0, ab = 0, cc = 0
      const x0 = [0, 0, 0], x1 = [0, 0, 0]
      for (let i = 0; i < 16; i++) {
        let d = Infinity, w = 0
        for (let k = 0; k < 16; k++) { const r = b[3 * i] - pal[3 * k], g = b[3 * i + 1] - pal[3 * k + 1], u = b[3 * i + 2] - pal[3 * k + 2], f = r * r + g * g + u * u; if (f < d) { d = f; w = k } }
        ix[i] = w; sum += d
        const s = W16[w] / 64
        aa += (1 - s) * (1 - s); ab += s * (1 - s); cc += s * s
        for (let c = 0; c < 3; c++) { x0[c] += (1 - s) * b[3 * i + c]; x1[c] += s * b[3 * i + c] }
      }
      if (sum < least) { least = sum; best.set(q); keep.set(ix) }
      const det = aa * cc - ab * ab
      if (det <= 1e-4) break
      for (let c = 0; c < 3; c++) { e[c] = (cc * x0[c] - ab * x1[c]) / det; e[c + 3] = (aa * x1[c] - ab * x0[c]) / det }
    }
    if (keep[0] > 7) { for (let c = 0; c < 3; c++) { const t = best[c]; best[c] = best[c + 3]; best[c + 3] = t } for (let i = 0; i < 16; i++) keep[i] = 15 - keep[i] } // the first step has one bit less
    let p = 7
    out[at] = 1 << 6
    const put = (v, k) => { const w = at + (p >> 5), s = p & 31; out[w] |= v << s; if (s + k > 32) out[w + 1] |= v >>> (32 - s); p += k }
    for (let c = 0; c < 3; c++) { put(best[c], 7); put(best[c + 3], 7) }
    put(127, 7); put(127, 7); put(1, 1); put(1, 1); put(keep[0], 3)
    for (let i = 1; i < 16; i++) put(keep[i], 4)
  }
  return Buffer.from(out.buffer)
}

// two channels, each with eight steps between its highest and its lowest value
export function bc5(a, n) {
  const out = Buffer.alloc(n * n)
  for (let by = 0, at = 0; by < n; by += 4) for (let bx = 0; bx < n; bx += 4) for (let c = 0; c < 2; c++, at += 8) {
    let hi = 0, lo = 255
    for (let y = 0; y < 4; y++) for (let x = 0; x < 4; x++) { const v = a[2 * ((by + y) * n + bx + x) + c]; if (v > hi) hi = v; if (v < lo) lo = v }
    if (hi === lo) { if (hi < 255) hi++; else lo-- }
    out[at] = hi; out[at + 1] = lo
    for (let half = 0; half < 2; half++) { // 24 bits for eight points
      let bits = 0
      for (let i = 0; i < 8; i++) {
        const v = a[2 * ((by + 2 * half + (i >> 2)) * n + bx + (i & 3)) + c], t = Math.floor(((v - lo) * 14 + hi - lo) / (2 * (hi - lo)))
        bits += (t >= 7 ? 0 : t <= 0 ? 1 : 8 - t) * 2 ** (3 * i)
      }
      out.writeUIntLE(bits, at + 2 + 3 * half, 3)
    }
  }
  return out
}

export function pack(file, a, n, light) {
  const c = light ? 3 : 2, levels = [], to = light ? x => SRGB[Math.round(Math.min(1, Math.max(0, x)) * 65535)] : x => Math.round(x)
  let f = Float32Array.from(a, light ? x => LIN[x] : x => x), side = n
  for (; side >= 4; side >>= 1) {
    levels.push((light ? bc7 : bc5)(side === n ? a : Uint8Array.from(f, to), side))
    const h = side >> 1, g = new Float32Array(h * h * c)
    for (let y = 0; y < h; y++) for (let x = 0; x < h; x++) for (let k = 0; k < c; k++) { const o = (2 * y * side + 2 * x) * c + k; g[(y * h + x) * c + k] = (f[o] + f[o + c] + f[o + side * c] + f[o + side * c + c]) / 4 }
    f = g
  }
  const head = Buffer.from('SK4K        ')
  head.writeUInt32LE(levels.length, 4); head.writeUInt32LE(n, 8)
  writeFileSync(file + '.part', Buffer.concat([head, ...levels]))
  renameSync(file + '.part', file)
}

if (parentPort) {
  const {file, data, side, light} = workerData
  pack(file, new Uint8Array(data), side, light)
  parentPort.postMessage('done')
}
