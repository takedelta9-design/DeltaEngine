// The pictures the people wear, made by Humanoit's own skin and eye painters (https://github.com/azakhary/humanoit) in a browser without a window:
//   node tools/humanoit/pictures.mjs <humanoit's folder> <its home with PrivateAssets> assets/humans [--size 4096] [--only skins,eyes,hairs]
// writes  skin4k_<age>_<origin>_<sex>_<letter and years>.bc7   colour, in the layout of body.bin
//         skinrelief_<letter and years>.bc5                    the slope of the surface, shared by the origins
//         eye_<colour>.png, lashes.png, brow_full.png, brow_thin.png      (teeth.png comes from bake.mjs)
// Nothing leaves the computer: the page is served to this program only. As with body.bin, what comes out belongs into the game, not into a public repository.
import {createRequire} from 'node:module'
import {mkdir, readFile, writeFile} from 'node:fs/promises'
import {realpathSync} from 'node:fs'
import {dirname, join, resolve} from 'node:path'
import {fileURLToPath, pathToFileURL} from 'node:url'
import {Worker} from 'node:worker_threads'
import {availableParallelism} from 'node:os'
import {png} from './teeth.mjs'

const args = process.argv.slice(2), option = (n, d) => { const k = args.indexOf(n); return k < 0 ? d : args.splice(k, 2)[1] }
const SIZE = +option('--size', 4096), only = option('--only', 'skins,eyes,hairs').split(','), browserPath = option('--browser', process.env.HUMANOIT_BROWSER), part = option('--part', '')
if (args.length < 3 || SIZE & (SIZE - 1)) { console.log('node tools/humanoit/pictures.mjs <humanoit> <its home> assets/humans [--size 4096] [--only skins,eyes,hairs]'); process.exit(1) }
const [repo, home, out] = args.map((a, i) => i < 2 ? realpathSync(resolve(a)) : resolve(a)), t0 = Date.now(), said = (...a) => console.log(`${((Date.now() - t0) / 1000).toFixed(0).padStart(4)} s `, ...a)
await mkdir(out, {recursive: true})

// middle colour of the skin of the body (CIE Lab), and of the lips
const ORIGINS = {caucasian: {skin: [66, 11, 16], lips: '#af565f'}, asian: {skin: [64, 10, 19], lips: '#ab5a5a'}, african: {skin: [42, 11, 16], lips: '#7d4444'}}
const AGES = {
  young: {years: 25, light: 0, look: {skinLines: 8, skinSpots: 3, skinMottle: 30, skinDry: 10, skinEye: 18, skinSun: 4, skinPoreScale: 95, skinTexture: 58, skinPatchTone: 8, skinPatchFlush: 10}},
  middleage: {years: 50, light: -1, look: {skinLines: 32, skinSpots: 18, skinMottle: 44, skinDry: 22, skinEye: 32, skinSun: 18, skinPoreScale: 108, skinTexture: 70, skinPatchTone: 16, skinPatchFlush: 18}},
  old: {years: 72, light: -1.5, look: {skinLines: 58, skinSpots: 46, skinMottle: 56, skinDry: 40, skinEye: 44, skinSun: 34, skinPoreScale: 116, skinTexture: 78, skinPatchTone: 28, skinPatchFlush: 26}},
}
const SEXES = {female: {light: 1.5, look: {skinFlush: 30, lipTint: 14, skinBroadPattern: 1}}, male: {light: -1.5, look: {skinFlush: 36, lipTint: 5, skinBroadPattern: 3, skinPoreStretch: 40}, pores: 10}}
// where the two colours of an iris lie on Humanoit's palette: from slate blue over sage and hazel to brown, from dark to light
const EYES = {
  blue: [3, [0.05, 0.62], [0.02, 0.50]], bluegreen: [1, [0.24, 0.62], [0.12, 0.50]], brown: [2, [0.86, 0.30], [0.90, 0.18]], brownlight: [6, [0.80, 0.52], [0.84, 0.34]], deepblue: [5, [0.03, 0.40], [0.00, 0.28]],
  green: [8, [0.46, 0.56], [0.34, 0.42]], grey: [1, [0.27, 0.70], [0.24, 0.54]], ice: [3, [0.10, 0.90], [0.05, 0.62]], lightblue: [3, [0.06, 0.80], [0.03, 0.60]], hazel: [8, [0.70, 0.52], [0.44, 0.42]],
}

const lin = c => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4, enc = l => l <= 0.0031308 ? 12.92 * l : 1.055 * l ** (1 / 2.4) - 0.055
function fromLab([L, a, b]) {
  const y = (L + 16) / 116, f = t => t > 6 / 29 ? t ** 3 : 3 * (6 / 29) ** 2 * (t - 4 / 29), [X, Y, Z] = [0.95047 * f(y + a / 500), f(y), 1.08883 * f(y - b / 200)]
  return [3.2406 * X - 1.5372 * Y - 0.4986 * Z, -0.9689 * X + 1.8758 * Y + 0.0415 * Z, 0.0557 * X - 0.2040 * Y + 1.0570 * Z]
}
const hex = l => '#' + l.map(x => Math.round(255 * enc(Math.min(1, Math.max(0, x)))).toString(16).padStart(2, '0')).join('')

async function open() {
  process.env.HUMANOIT_HOME = home
  process.chdir(repo)
  const vite = await import(pathToFileURL(join(repo, 'node_modules/vite/dist/node/index.js')))
  const server = await vite.createServer({root: repo, mode: 'petite', logLevel: 'error', server: {host: '127.0.0.1', port: 5871 + Math.floor(Math.random() * 60), open: false}})
  await server.listen()
  const {chromium} = createRequire(join(repo, 'package.json'))('playwright-core'), flags = {args: ['--ignore-gpu-blocklist', '--enable-unsafe-swiftshader', '--enable-gpu']}
  let browser, why
  for (const how of browserPath ? [{executablePath: browserPath}] : [{channel: 'chrome'}, {channel: 'msedge'}, {}]) try { browser = await chromium.launch({...how, ...flags}); break } catch (e) { why = e }
  if (!browser) throw Error('no Chrome, Edge or Chromium found: ' + String(why).split('\n')[0])
  const page = await browser.newPage({viewport: {width: 480, height: 320}})
  page.setDefaultTimeout(0)
  // Humanoit's figures always wear a fitted top and shorts in the colour of the skin. They stay on, but without sleeves and with a lower neckline: what is
  // seen of a neck and arms in the game is to be skin, not hems and folds
  await page.route(/\/src\/studio\/base-layer\.js/, async route => {
    const answer = await route.fetch(), text = await answer.text(), was = 'float upper=min(collar,min(crop,cuff));'
    if (text.split(was).length !== 2) throw Error("Humanoit's base layer has changed")
    await route.fulfill({response: answer, body: text.replace(was, 'float upper=min(collar-.045,min(crop,.178-x));')})
  })
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/editor.html`, {waitUntil: 'domcontentloaded'})
  await page.waitForFunction(() => window.humanoit?.stage && !window.humanoit.loading && window.humanoit.body)
  said('Humanoit is open,', await page.evaluate(() => { const g = window.humanoit.stage.renderer.getContext(), e = g.getExtension('WEBGL_debug_renderer_info'); return e ? g.getParameter(e.UNMASKED_RENDERER_WEBGL) : 'no name for the graphics card' }))
  return {page, close: async () => { await browser.close(); await server.close() }}
}

// in the page: takes in the layout of body.bin (layout.bin), so that Humanoit paints its skin where our faces look for it
async function lay({rows, place, index}) {
  const c = window.humanoit, body = c.stage.figure.body, old = body.tileUV, take = (a, n) => { const o = new a.constructor(rows.length * n); rows.forEach((r, i) => { for (let k = 0; k < n; k++) o[n * i + k] = a[n * r + k] }); return o }
  if (rows.length < body.baseIndex.length || Math.max(...index.slice(0, 1000)) >= rows.length || index.length !== body.indices.length) throw Error('layout.bin belongs to another version')
  const ours = Object.create(body, Object.fromEntries(Object.entries({baseIndex: take(body.baseIndex, 1), tileUV: take(old, 2), uv: take(body.uv, 2), indices: Uint32Array.from(index), lining: body.lining && take(body.lining, 1)}).map(([k, value]) => [k, {value, writable: true, enumerable: true}])))
  // Humanoit paints the head (left in its own layout) with other rules than the body
  const parts = [[], []]
  for (let i = 0; i < index.length; i += 3) parts[(old[2 * rows[index[i]]] + old[2 * rows[index[i + 1]]] + old[2 * rows[index[i + 2]]]) / 3 < 0.5 ? 0 : 1].push(index[i], index[i + 1], index[i + 2])
  window.ours = {body: ours, place: Float32Array.from(place), parts: parts.map(p => Uint32Array.from(p)), owner: {}}
}
// which dot belongs to the head (1), the body (2) or nobody (0)
function owners(size) {
  const {place, parts} = window.ours, o = new Uint8Array(size * size)
  parts.forEach((index, part) => {
    for (let i = 0; i < index.length; i += 3) {
      const p = [0, 1, 2].map(k => [place[2 * index[i + k]] * size, place[2 * index[i + k] + 1] * size]), [a, b, c] = p, way = Math.sign((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]))
      if (!way) continue
      const x0 = Math.max(0, Math.floor(Math.min(a[0], b[0], c[0]))), x1 = Math.min(size - 1, Math.ceil(Math.max(a[0], b[0], c[0]))), y0 = Math.max(0, Math.floor(Math.min(a[1], b[1], c[1]))), y1 = Math.min(size - 1, Math.ceil(Math.max(a[1], b[1], c[1])))
      const side = (p, q, x, y) => way * ((q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0])) >= 0
      for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) if (side(a, b, x + 0.5, y + 0.5) && side(b, c, x + 0.5, y + 0.5) && side(c, a, x + 0.5, y + 0.5)) o[y * size + x] = part + 1
    }
  })
  return o
}
// what lies between the pieces takes the colour of what is nearest, from fine to coarse: nothing foreign may seep in, however small the picture is drawn
function fill(data, n, size, has) {
  const steps = []
  let w = size, v = data, h = i => has[i] ? 1 : 0
  while (w > 1) {
    const W = w / 2, o = new Float32Array(W * W * n), k = new Float32Array(W * W)
    for (let y = 0; y < w; y++) for (let x = 0; x < w; x++) { const i = y * w + x, q = h(i); if (!q) continue; const j = (y >> 1) * W + (x >> 1); k[j] += q; for (let c = 0; c < n; c++) o[n * j + c] += q * v[n * i + c] }
    for (let j = 0; j < W * W; j++) if (k[j]) { for (let c = 0; c < n; c++) o[n * j + c] /= k[j]; k[j] = Math.min(1, k[j]) }
    steps.push({W, o, k}); w = W; v = o; h = i => k[i]
  }
  for (let s = steps.length - 2; s >= 0; s--) { const {W, o, k} = steps[s], up = steps[s + 1]; for (let y = 0; y < W; y++) for (let x = 0; x < W; x++) { const j = y * W + x; if (!k[j]) { const i = (y >> 1) * up.W + (x >> 1); for (let c = 0; c < n; c++) o[n * j + c] = up.o[n * i + c] } } }
  const {W, o} = steps[0]
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) { const i = y * size + x; if (!has[i]) for (let c = 0; c < n; c++) data[n * i + c] = Math.round(o[n * ((y >> 1) * W + (x >> 1)) + c]) }
}
// in the page: paints head and body into one square picture. The rows run as the engine reads them. Back comes the middle colour of the body
async function paint([look, size, relief, whole]) {
  const c = window.humanoit, {bakeOutfit, exportGeometry} = await import('/src/studio/bake.js'), {body, place, parts, owner} = window.ours, LIN = Float32Array.from({length: 256}, (_, i) => { const x = i / 255; return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4 })
  c.stage.update(c.stage.model, {...c.s.look, clothing: false, shade: 'studio', faceFidelity: true, fiberOutput: 'none', head: 'none', hair: 'none', ...look})
  owner[size] ??= window.owners(size)
  const figure = c.stage.figure, was = figure.body, has = owner[size], rgb = new Uint8Array(size * size * 3), slope = relief ? new Uint8Array(size * size * 2).fill(128) : null, sum = [0, 0, 0]
  let n = 0
  figure.body = body
  try {
    for (const tile of whole ? [0, 1] : [1]) {
      const g = exportGeometry(figure), uv = g.attributes.uv
      for (let i = 0; i < uv.count; i++) { uv.array[2 * i] = place[2 * i] / 2 + tile / 2; uv.array[2 * i + 1] = place[2 * i + 1] }
      g.setIndex(new g.index.constructor(parts[tile], 1))
      const {maps: [colour, , normal, hidden], w, h} = bakeOutfit(c.stage, g, size, {tile})
      g.dispose()
      if (w !== size || h !== size) throw Error('this graphics card cannot paint ' + size + ' points')
      for (let i = 0; i < has.length; i++) if (has[i] === tile + 1) {
        // hardly any light finds its way into nostrils, ears and the mouth, and the engine cannot know: it is in the colour (hidden: 0 closed in, 255 open)
        const deep = Math.min(1, 0.18 + 0.82 * hidden[4 * i] / 95)
        for (let k = 0; k < 3; k++) { rgb[3 * i + k] = colour[4 * i + k] * (deep < 1 ? deep ** [0.8, 1.1, 1.15][k] : 1); if (tile) sum[k] += LIN[colour[4 * i + k]] }
        if (tile) n++
        if (slope) { slope[2 * i] = normal[4 * i]; slope[2 * i + 1] = normal[4 * i + 1] }
      }
    }
  } finally { figure.body = was }
  if (whole) { window.fill(rgb, 3, size, has); if (slope) window.fill(slope, 2, size, has) }
  window.painted = {rgb, slope}
  return sum.map(s => s / n)
}
async function fetchPicture(page, key) {
  const parts = [], STEP = 6 << 20
  for (let at = 0; ; at += STEP) {
    const s = await page.evaluate(([key, at, STEP]) => {
      const b = window.painted[key].subarray(at, at + STEP), o = []
      for (let i = 0; i < b.length; i += 0x8000) o.push(String.fromCharCode.apply(null, b.subarray(i, i + 0x8000)))
      return btoa(o.join(''))
    }, [key, at, STEP])
    if (!s) return Buffer.concat(parts)
    parts.push(Buffer.from(s, 'base64'))
  }
}

const busy = new Set()
async function pack(file, data, light) {
  while (busy.size >= Math.max(1, Math.min(4, availableParallelism() - 1))) await Promise.race(busy)
  const own = data.buffer.slice(data.byteOffset, data.byteOffset + data.length)
  const p = new Promise((ok, no) => { const w = new Worker(join(dirname(fileURLToPath(import.meta.url)), 'pack.mjs'), {workerData: {file, data: own, side: SIZE, light}, transferList: [own]}); w.on('message', ok); w.on('error', no) }).finally(() => busy.delete(p))
  busy.add(p)
  p.catch(() => {})
}

async function skins(page) {
  const file = await readFile(join(out, 'layout.bin')).catch(() => { throw Error('layout.bin is missing beside the pictures: run bake.mjs first') }), points = file.readUInt32LE(4), corners = file.readUInt32LE(8)
  if (file.toString('latin1', 0, 4) !== 'LAY1' || file.length !== 12 + 12 * points + 4 * corners) throw Error('layout.bin is damaged')
  const part32 = (T, from, n) => [...new T(file.buffer.slice(file.byteOffset + from, file.byteOffset + from + 4 * n))]
  await page.addScriptTag({content: `window.owners=${owners};window.fill=${fill}`})
  await page.evaluate(lay, {rows: part32(Uint32Array, 12, points), place: part32(Float32Array, 12 + 4 * points, 2 * points), index: part32(Uint32Array, 12 + 12 * points, corners)})
  const all = []
  for (const [age, A] of Object.entries(AGES)) for (const [sex, S] of Object.entries(SEXES)) for (const [origin, O] of Object.entries(ORIGINS)) all.push({age, sex, origin, A, S, O, who: sex[0] + A.years})
  const failed = []
  for (const {age, sex, origin, A, S, O, who} of all) {
    const name = `skin4k_${age}_${origin}_${sex}_${who}.bc7`
    if (part && !name.includes(part)) continue
    const goal = fromLab([O.skin[0] + A.light + S.light, O.skin[1], O.skin[2]]), look = {...A.look, ...S.look, skinPoreScale: A.look.skinPoreScale + (S.pores ?? 0), lipColor: O.lips, lipLowerColor: O.lips}
    const first = origin === Object.keys(ORIGINS)[0], mid = await page.evaluate(paint, [{...look, skin: hex(goal)}, SIZE, first, true]), off = Math.max(...mid.map((x, c) => Math.abs(255 * (enc(x) - enc(goal[c])))))
    if (off > 6) failed.push(`${name}: middle colour is ${off.toFixed(0)} of 255 off`)
    await pack(join(out, name), await fetchPicture(page, 'rgb'), true)
    if (first) await pack(join(out, `skinrelief_${who}.bc5`), await fetchPicture(page, 'slope'), false)
    said(name, 'middle colour', hex(mid), 'wanted', hex(goal))
  }
  await Promise.all(busy)
  if (failed.length) throw Error(failed.join('\n'))
}

// Two eyes in one picture, as the mesh of assemble.mjs lays them: the iris 113 of 1024 points wide round (0.2936, 0.7016) and (0.7064, 0.2984), the white beyond it
async function eyes(page) {
  const SIDE = 2048
  for (const [name, [pattern, inner, outer]] of Object.entries(EYES)) {
    const tile = Buffer.from(await page.evaluate(async ([pattern, inner, outer]) => {
      const {prepareEyeMaps, bakeEye, eyeTile} = await import('/src/portrait/eye-atlas.js'), {eyeReset} = await import('/src/portrait/eye-defaults.js')
      const eye = structuredClone(eyeReset)
      Object.assign(eye.Iris, {IrisPattern: 'Iris00' + pattern, PrimaryColorU: inner[0], PrimaryColorV: inner[1], SecondaryColorU: outer[0], SecondaryColorV: outer[1]})
      eye.Pupil.Dilation = 1.05 // a pupil of 0.29 of the iris, where the shader has it
      await prepareEyeMaps({EyeLeft: eye, EyeRight: eye})
      const a = new Uint8Array(4 * eyeTile * eyeTile), b = new Uint8Array(4 * eyeTile * eyeTile)
      if (!bakeEye(eye, [0, 0], a, b, undefined, true)) throw Error('the eye was not painted')
      let s = ''
      for (let i = 0; i < a.length; i += 0x8000) s += String.fromCharCode.apply(null, a.subarray(i, i + 0x8000))
      return btoa(s)
    }, [pattern, inner, outer]), 'base64'), T = Math.sqrt(tile.length / 4), LIMB = 26.2 * Math.PI / 180, R = 6.04 / Math.sin(LIMB)
    const at = (x, y, c) => { // millimetres from the middle of the eye
      const u = Math.min(T - 1.001, Math.max(0, (x / 26.18 + 0.5) * T - 0.5)), v = Math.min(T - 1.001, Math.max(0, (y / 26.18 + 0.5) * T - 0.5)), i = u | 0, j = v | 0, f = u - i, g = v - j, q = (a, b) => lin(tile[4 * (b * T + a) + c] / 255)
      return (q(i, j) * (1 - f) + q(i + 1, j) * f) * (1 - g) + (q(i, j + 1) * (1 - f) + q(i + 1, j + 1) * f) * g
    }
    const image = Buffer.alloc(SIDE * SIDE * 3), white = [0, 1, 2].map(c => { let s = 0; for (let k = 0; k < 64; k++) s += at(9.5 * Math.cos(k / 64 * 2 * Math.PI), 9.5 * Math.sin(k / 64 * 2 * Math.PI), c); return s / 64 })
    for (let y = 0; y < SIDE; y++) for (let x = 0; x < SIDE; x++) {
      const px = (x + 0.5) / SIDE, py = (y + 0.5) / SIDE, [cx, cy] = Math.hypot(px - 0.2936, py - 0.7016) < Math.hypot(px - 0.7064, py - 0.2984) ? [0.2936, 0.7016] : [0.7064, 0.2984]
      const dx = (px - cx) * 1024, dy = (py - cy) * 1024, r = Math.hypot(dx, dy) || 1e-6, a = r < 113 ? Math.asin(r / 113 * Math.sin(LIMB)) : LIMB + (r - 113) / 177 * (Math.PI - LIMB)
      const far = Math.min(1, Math.max(0, (a - 0.9) / 0.35)), mm = R * Math.sin(Math.min(a, 1.25))
      for (let c = 0; c < 3; c++) image[3 * (y * SIDE + x) + c] = Math.round(255 * enc(far < 1 ? at(dx / r * mm, -dy / r * mm, c) * (1 - far) + white[c] * far : white[c]))
    }
    const ring = (a, b) => { const s = [0, 0, 0]; let n = 0; for (let k = 0; k < 720; k++) for (let r = a; r < b; r += 2) { const x = Math.round((0.2936 + Math.cos(k / 2 * Math.PI / 180) * r / 1024) * SIDE), y = Math.round((0.7016 + Math.sin(k / 2 * Math.PI / 180) * r / 1024) * SIDE); n++; for (let c = 0; c < 3; c++) s[c] += lin(image[3 * (y * SIDE + x) + c] / 255) } return hex(s.map(x => x / n)) }
    await writeFile(join(out, `eye_${name}.png`), png(image, SIDE, SIDE))
    said(`eye_${name}.png  pupil ${ring(0, 26)}  iris ${ring(40, 100)}  white ${ring(125, 200)}`)
  }
}

// drawn here, not by Humanoit: hairs as strokes, white on clear. The engine gives them their colour
function random(seed) { return () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296 } }
async function hairs() {
  // a lash is one strip: across 0..1, from the lid (row 0) to the tip
  const w = 64, h = 256, l = Buffer.alloc(w * h * 4)
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const t = (y + 0.5) / h, wide = 0.40 * (1 - t) ** 0.6 + 0.05, a = Math.min(1, Math.max(0, (wide - Math.abs((x + 0.5) / w - 0.5)) / 0.12 + 0.5)) * (1 - Math.max(0, (t - 0.93) / 0.07)), g = 60
    l.set([g, g, g, Math.round(255 * a)], 4 * (y * w + x))
  }
  await writeFile(join(out, 'lashes.png'), png(l, w, h, 4))
  // a brow: left its beginning beside the nose, right its tail, top its upper edge. Hairs stand up at the beginning, then lie along it, from above and below towards the middle line
  for (const [name, count, thick] of [['brow_full', 900, 1.5], ['brow_thin', 520, 1.25]]) {
    const W = 1024, H = 256, a = new Float32Array(W * H), rnd = random(name.length * 7919 + count)
    for (let k = 0; k < count; k++) {
      const s = 0.03 + 0.93 * rnd() ** 0.92, low = rnd(), edge = 0.5 + 0.5 * Math.min(1, s / 0.12), v = 0.5 + (low - 0.5) * 0.86 * edge
      const up = s < 0.16 ? 1.25 - s * 3 : 0.75 - 0.35 * s, turn = low > 0.45 ? -up * (0.55 + 0.5 * rnd()) : up * (0.18 + 0.35 * rnd()) * Math.min(1, s / 0.3)
      let x = s * W, y = v * H, dir = turn
      const long = (70 + 60 * rnd()) * (1 - 0.45 * s), thin = thick * (0.75 + 0.5 * rnd())
      for (let q = 0; q < long; q += 0.5) {
        const t = q / long, r = thin * (1 - t) ** 0.7 + 0.25
        x += 0.5 * Math.cos(dir); y += 0.5 * Math.sin(dir); dir *= 0.994
        for (let j = Math.max(0, Math.floor(y - r - 1)); j <= Math.min(H - 1, y + r + 1); j++) for (let i = Math.max(0, Math.floor(x - r - 1)); i <= Math.min(W - 1, x + r + 1); i++) {
          const c = Math.min(1, Math.max(0, r + 0.5 - Math.hypot(i + 0.5 - x, j + 0.5 - y))) * (1 - 0.35 * t)
          if (c > a[j * W + i]) a[j * W + i] = c
        }
      }
    }
    const b = Buffer.alloc(W * H * 4)
    let full = 0
    for (let j = 0; j < H; j++) for (let i = 0; i < W; i++) {
      const m = Math.min(1, i / 24, (W - 1 - i) / 24, j / 10, (H - 1 - j) / 10), c = a[j * W + i] * m
      full += c
      b.set([80, 80, 80, Math.round(255 * c)], 4 * (j * W + i))
    }
    await writeFile(join(out, name + '.png'), png(b, W, H, 4))
    said(`${name}.png  ${(100 * full / W / H).toFixed(0)} % covered`)
  }
}

if (only.includes('hairs')) await hairs()
if (only.includes('skins') || only.includes('eyes')) {
  const {page, close} = await open()
  try {
    if (only.includes('eyes')) await eyes(page)
    if (only.includes('skins')) await skins(page)
  } finally { await close() }
}
said('done')
process.exit(0)
