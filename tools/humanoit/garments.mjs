// Cuts and sews the garments of Humanoit's clothing workshop (its own code, MIT) on our bodies and writes them for the engine: assets/clothes/*.cut
// and their fabrics (*.tile). A garment has the same points on every body, so the engine can put it together for any person from the six it is cut for here.
// node garments.mjs --humanoit <its folder> --home <its data folder> --out <assets/clothes> [--only checkShirt,cargo]
import {createRequire} from 'node:module'
import {createHash} from 'node:crypto'
import {mkdir, writeFile} from 'node:fs/promises'
import {join, resolve} from 'node:path'
import {pathToFileURL} from 'node:url'
import {openHumanoit} from './open.mjs'
import {coarse, corners} from './mesh.mjs'
import {person} from './people.mjs'

const option = (n, d) => { const i = process.argv.indexOf(n); return i < 0 ? d : process.argv[i + 1] }
const repo = resolve(option('--humanoit', '../humanoit')), home = resolve(option('--home', 'Humanoit')), out = resolve(option('--out', 'assets/clothes'))
export const GARMENTS = ['checkShirt', 'longTee', 'tourTee', 'hoodie', 'knitCrew', 'sweater', 'motoJacket', 'laceTie', 'slipDress', 'plaidDress', 'plaidMini', 'cargo', 'cutoff', 'boots', 'highTops', 'beanie']
const only = option('--only', GARMENTS.join(',')).split(',')
const BODIES = ['female', 'male'].flatMap(sex => ['min', 'average', 'max'].map(weight => ({sex, weight})))
const HEAD = {values: {}, symmetry: true, edits: {}, strokes: {}, pairedLayout: true, pins: [], transforms: {}, blend: {}, blendMode: 'both', hfVariant: 0, hfStrength: 1, hfRegions: {}, expression: {}, rawExpression: {}, lashes: 'default', teeth: {}, globalDelta: 1}
const NOT = {hoodie: ['male max']} // comes out crumpled on these: made from the average one
const LODS = [36000, 9000] // triangles, close by and across the street
const TILE = 512

const h = await openHumanoit(repo, home), {body} = h
const {MeshoptSimplifier: simple} = await import(pathToFileURL(createRequire(join(repo, 'package.json')).resolve('meshoptimizer')))
await simple.ready
await mkdir(out, {recursive: true})
const mesh = coarse(h.coarse, body.vertexCount)
function model(b) {
  const s = person({female: {}, male: {}}, b)
  const m = body.evaluate(s.targets, 'a', {reference: true, clean: false, sourceRaw: new Array(body.rawNames.length).fill(0), bodyDelta: 1, detail: s.detail, digits: {left: {}, right: {}}, head: {...HEAD, ...s.head}, correctives: true})
  return {m, low: m.positions[1] - m.restPositions[1]} // (our bodies stand a millimetre lower: without the last touch of the pose)
}
const bytes = a => Buffer.from(a.buffer, a.byteOffset, a.byteLength)

// ---- fabrics, all worked out by the program itself. (Humanoit's private "After Hours" swatches, Addons/textiles, are not free: never used, g_textile): square tiles. relief: slope across and along, how far down between the threads, dye; colour: a print or checks
const tiles = [], known = new Map(), cache = new Map(), maps = new Set()
function tile(name, data, w, hh) { // laid out as often as it fits
  const id = createHash('sha1').update(data).digest('hex').slice(0, 8)
  if (known.has(id)) return known.get(id)
  const o = new Uint8Array(TILE * TILE * 4), nx = Math.max(1, Math.floor(TILE / w)), ny = Math.max(1, Math.floor(TILE / hh))
  for (let y = 0; y < TILE; y++) for (let x = 0; x < TILE; x++) { const i = 4 * ((Math.floor(y * ny * hh / TILE) % hh) * w + Math.floor(x * nx * w / TILE) % w); for (let c = 0; c < 4; c++) o[4 * (y * TILE + x) + c] = data[i + c] }
  known.set(id, {at: parseInt(id, 16), nx, ny})
  tiles.push({name, id, o})
  return known.get(id)
}
function fabric(m) {
  const u = {...h.garmentUniforms(m), g_textile: {value: null}}, kind = h.shaderOptions[u.g_kind.value][0], v = k => u[k]?.value
  const r = {name: m.name, kind, dye: [m.color.r, m.color.g, m.color.b], rough: m.roughness, metal: m.metalness, relief: 0, rx: 0, ry: 0, depth: 1, colour: 0, cx: 0, cy: 0}
  if (v('g_weaveNormalStrength') || v('g_weaveContrast')) {
    const w = h.weaveMaps(kind, u, m.defines ?? {}, cache, maps), n = w.normal(), c = w.color(), {width, height} = n.image, d = new Uint8Array(width * height * 4)
    for (let i = 0; i < d.length; i += 4) { d[i] = n.image.data[i]; d[i + 1] = n.image.data[i + 1]; d[i + 2] = c.image.data[i]; d[i + 3] = 255 }
    const t = tile(kind, d, width, height)
    Object.assign(r, {relief: t.at, rx: n.repeat.x / t.nx, ry: n.repeat.y / t.ny})
  }
  if (m.map?.image?.data) {
    const t = tile(m.name + ' colour', m.map.image.data, m.map.image.width, m.map.image.height)
    Object.assign(r, {colour: t.at, cx: m.map.repeat.x / t.nx, cy: m.map.repeat.y / t.ny})
  }
  return r
}

function sew(id, m, low) {
  const item = ['sweater', 'jacket'].includes(id) ? h.createGarment(id) : h.addGarmentPreset({look: {}}, id), piece = h.createTailored(body, item, {identity: () => m})
  piece.update(m, item, 0)
  const parts = []
  piece.group.updateMatrixWorld?.(true)
  piece.group.traverse(x => { if (x.isMesh && x.visible) parts.push(x) })
  const o = parts.map(x => { const a = x.geometry.attributes; return {p: Float32Array.from(a.position.array, (v, i) => i % 3 === 1 ? v - low : v), n: Float32Array.from(a.normal.array), uv: Float32Array.from(a.uv.array), deep: a.occlusion ? Float32Array.from(a.occlusion.array) : null, ix: Uint32Array.from(x.geometry.index.array), groups: x.geometry.groups.map(g => ({...g})), mats: [x.material].flat()} })
  const regions = o.map(x => x.mats.map(fabric))
  piece.dispose()
  return {o, regions}
}

// one body after the other: Humanoit works out the next one in the same memory
const cages = [], sewn = new Map(only.map(id => [id, []]))
for (const b of BODIES) {
  const {m, low} = model(b)
  cages.push(bytes(Float32Array.from(corners(mesh, Float64Array.from(m.restPositions)))))
  for (const id of only) try { sewn.get(id).push(sew(id, m, low)) } catch (e) { sewn.get(id).push(null); console.log(id, 'not on', b.sex, b.weight + ':', e.message) }
}
await writeFile(join(out, 'bodies.bin'), Buffer.concat([Buffer.from('BOD1'), bytes(Uint32Array.of(BODIES.length, mesh.n)), ...cages]))
for (const [id, tried] of sewn) {
  // where the pattern does not go together on a body, the engine lets the average one of that sex out or takes it in
  const on = tried.map((c, b) => c && !NOT[id]?.includes(BODIES[b].sex + ' ' + BODIES[b].weight) ? b : 3 * Math.floor(b / 3) + 1)
  const cuts = tried.map((_, b) => tried[on[b]])
  const first = cuts[0]
  if (cuts.some(c => c.o.length !== first.o.length || c.o.some((x, i) => x.p.length !== first.o[i].p.length))) throw Error(id + ' has other points on another body')
  // every point belongs to one region: a point at a border is there twice
  const regions = [], key = new Map(), from = [], where = [], tri = []
  first.o.forEach((x, k) => {
    const base = regions.length
    regions.push(...first.regions[k])
    for (const g of x.groups.length ? x.groups : [{start: 0, count: x.ix.length, materialIndex: 0}]) for (let i = g.start; i < g.start + g.count; i++) {
      const r = base + g.materialIndex, name = k * 1e8 + x.ix[i] * 64 + r
      if (!key.has(name)) { key.set(name, from.length); from.push([k, x.ix[i]]); where.push(r) }
      tri.push(key.get(name))
    }
  })
  const n = from.length, take = (q, s) => { const o = new Float32Array(n * s); from.forEach(([k, i], j) => { for (let c = 0; c < s; c++) o[s * j + c] = q[k][s * i + c] }); return o }
  const mid = cuts[Math.min(1, cuts.length - 1)].o, P = take(mid.map(x => x.p), 3), N = take(mid.map(x => x.n), 3), UV = take(first.o.map(x => x.uv), 2), deep = first.o[0].deep ? take(mid.map(x => x.deep ?? new Float32Array(x.p.length / 3)), 1) : new Float32Array(n)
  // fewer triangles where nobody sees them: the folds and the colour of the seams say what has to stay
  const look = new Float32Array(n * 4)
  for (let i = 0; i < n; i++) { look.set(N.subarray(3 * i, 3 * i + 3), 4 * i); look[4 * i + 3] = deep[i] }
  let whole = Uint32Array.from(tri)
  const lods = LODS.map(want => whole.length / 3 <= want ? whole : simple.simplifyWithAttributes(whole, P, 3, look, 4, [0.5, 0.5, 0.5, 0.3], null, want * 3, 0.02, [])[0])
  if (process.argv.includes('--whole')) lods.unshift(whole)
  const used = new Int32Array(n).fill(-1), keep = []
  for (const l of [...lods].reverse()) for (const i of l) if (used[i] < 0) { used[i] = keep.length; keep.push(i) } // the points of the coarse one come first
  const few = (a, s) => { const o = new Float32Array(keep.length * s); keep.forEach((i, j) => { for (let c = 0; c < s; c++) o[s * j + c] = a[s * i + c] }); return o }
  const region = r => Buffer.concat([bytes(Uint32Array.of(r.relief, r.colour)), bytes(Float32Array.of(...r.dye, r.rough, r.metal, r.rx, r.ry, r.cx, r.cy, ['woven', 'jersey', 'denim', 'leather', 'satin', 'wool', 'rib', 'lace', 'silk', 'hosiery', 'brushedKnit', 'washedTwill'].indexOf(r.kind)))])
  const parts = [Buffer.from('CUT1'), bytes(Uint32Array.of(keep.length, cuts.length, regions.length, lods.length, ...lods.map(l => l.length), ...on)), ...regions.map(region), bytes(few(UV, 2)), bytes(few(deep, 1)), bytes(few(Float32Array.from(where), 1))]
  for (const c of cuts) parts.push(bytes(few(take(c.o.map(x => x.p), 3), 3)), bytes(few(take(c.o.map(x => x.n), 3), 3)))
  for (const l of lods) parts.push(bytes(Uint32Array.from(l, i => used[i])))
  const file = Buffer.concat(parts)
  await writeFile(join(out, id + '.cut'), file)
  console.log(id.padEnd(12), n, 'points,', whole.length / 3, 'triangles ->', keep.length, 'points,', lods.map(l => l.length / 3).join(' / '), 'triangles,', (file.length / 1e6).toFixed(1), 'MB;', regions.map(r => r.name + ':' + r.kind).join(' '))
}
for (const t of tiles) await writeFile(join(out, t.id + '.tile'), t.o)
console.log(tiles.length, 'fabrics:', tiles.map(t => t.name + ' ' + t.id).join(', '))
h.close()
process.exit(0)
