// The people of the game out of Humanoit (https://github.com/azakhary/humanoit):
//   node tools/humanoit/bake.mjs <humanoit's folder> <its home with PrivateAssets> assets/humans [--jobs 4]
// writes assets/humans/body.bin (read by src/human.rs) and teeth.png. Humanoit's program is MIT; the people it opens are MetaHuman data under Epic's Unreal Engine
// terms: they may be part of a game, with any engine, but neither they nor body.bin belong into a public repository, and nothing made here may be used
// to build a database or to train or test an AI. See CREDITS.md.
import {fork} from 'node:child_process'
import {mkdtemp, readFile, rm, writeFile, mkdir} from 'node:fs/promises'
import {availableParallelism, tmpdir} from 'node:os'
import {dirname, join, resolve} from 'node:path'
import {fileURLToPath} from 'node:url'
import {openHumanoit} from './open.mjs'
import {coarse, corners as solve, refined} from './mesh.mjs'
import {BONES, skeleton} from './skeleton.mjs'
import {corners, faces, sliders} from './people.mjs'
import {brows} from './brows.mjs'
import {teeth} from './teeth.mjs'

const HERE = dirname(fileURLToPath(import.meta.url))
const HEAD = {values: {}, symmetry: true, edits: {}, strokes: {}, pairedLayout: true, pins: [], transforms: {}, blend: {}, blendMode: 'both', hfVariant: 0, hfStrength: 1, hfRegions: {}, expression: {}, rawExpression: {}, lashes: 'default', teeth: {}, globalDelta: 1, detailScale: 1, scale: 1, added: [], removed: [], preset: 'neutral'}
const LEAST = 2e-5 // metres: what moves less is left out
// ways real faces differ: the regions of the face, how many ways for each, and the measured patches it is made of (left ones stand for both sides)
const FACE = {skull: [2, 'skullTop', 'skullSide_L', 'skullBack'], brow: [2, 'forheadTop', 'forhead_L'], eyes: [4, 'eye_L'], nose: [4, 'nose'], cheeks: [3, 'cheekbone_L', 'cheek_L'], mouth: [4, 'mouth'], jaw: [4, 'jaw', 'jaw_L', 'chin'], ears: [2, 'ear_L']}
const PARTS = ['eyeLeft', 'eyeRight', 'teeth', 'lashes']

async function workshop(repo, home) {
  const h = await openHumanoit(repo, home), {body} = h
  const measure = JSON.parse(await readFile(join(HERE, 'measure.json'), 'utf8'))
  const zero = new Array(body.rawNames.length).fill(0)
  let bite // the teeth, made on the average face
  function show(s = {}) {
    const m = body.evaluate(s.targets ?? {}, 'a', {reference: true, clean: false, sourceRaw: s.raw ?? zero, bodyDelta: 1, detail: s.detail, digits: s.digits, head: {...HEAD, ...s.head}, correctives: true})
    // eyes, teeth and lashes lie in the head's own space. headProjection turns and scales them as this head is; where it sits is read off the skin at the
    // eyes and the nose, which is there in both spaces
    bite ??= teeth(h, m)
    const q = m.rest.headProjection, put = (p, i) => [0, 1, 2].map(c => q[c] * p[i] + q[4 + c] * p[i + 1] + q[8 + c] * p[i + 2]), F = h.frameVertices, at = [0, 0, 0]
    for (const v of F) put(m.head.anchor, 3 * v).forEach((x, c) => { at[c] += (m.restPositions[3 * v + c] - x) / F.length })
    const parts = PARTS.flatMap(k => {
      const v = k === 'teeth' ? bite.at(m) : m.head[k], o = new Array(v.length)
      for (let i = 0; i < v.length; i += 3) put(v, i).forEach((x, c) => { o[i + c] = x + at[c] })
      return o
    })
    return {fine: Float64Array.from(m.restPositions), joints: Float64Array.from(m.restJoints), parts: Float64Array.from(parts), m}
  }
  const mesh = coarse(h.coarse, body.vertexCount), average = show()
  const start = solve(mesh, average.fine, 60)
  const bones = skeleton(h, mesh, average.fine, average.joints, measure)
  const count = PARTS.map(k => k === 'teeth' ? bite.count : average.m.head[k].length / 3), first = count.map((_, i) => count.slice(0, i).reduce((a, b) => a + b, 0))
  const near = v => { let b = 0, d = 9; for (let i = 0; i < mesh.n; i++) { const e = Math.hypot(...[0, 1, 2].map(c => start[3 * i + c] - average.fine[3 * v + c])); if (e < d) { d = e; b = i } } return b }
  const jaw = [22111, 19098, 4384, 1313].map(near) // in front of the ears and at the lobes
  // corners, then one point for every bone, then the parts
  function points(q) {
    const at = n => q.main[bones.spot.get(n)], mean = l => [0, 1, 2].map(c => l.reduce((s, x) => s + x[c], 0) / l.length), pt = (a, i) => [a[3 * i], a[3 * i + 1], a[3 * i + 2]]
    const o = [...q.corner]
    for (const [, , , j] of BONES) {
      if (Array.isArray(j)) o.push(...at(j[0]).map((x, c) => x + (at(j[1])[c] - x) * j[2]))
      else if (j === 'jaw') o.push(...mean(jaw.map(i => pt(q.corner, i))))
      else if (j.startsWith('eye')) { const k = j === 'eye_l' ? 0 : 1; o.push(...mean(Array.from({length: count[k]}, (_, i) => pt(q.parts, first[k] + i)))) }
      else if (j.startsWith('breast')) o.push(...at('spine_05'))
      else o.push(...at(j))
    }
    for (const x of q.parts) o.push(x)
    return o
  }
  const laid = (fine, joints, parts, shift) => points(bones.pose(solve(mesh, fine), joints, parts, shift))
  const base = points(bones.pose(start, average.joints, average.parts, true))
  const kept = new Map()
  function seen(s) {
    const k = JSON.stringify(s)
    if (!kept.has(k)) { if (kept.size > 3) kept.delete(kept.keys().next().value); kept.set(k, show(s)) }
    return kept.get(k)
  }
  const less = (a, b) => a.map((x, i) => x - b[i])
  const change = (to, from) => { const a = show(to), b = seen(from); return laid(less(a.fine, b.fine), less(a.joints, b.joints), less(a.parts, b.parts), false) }

  // real faces: every region of the face has its measured ways to differ, the largest first. Way k of n takes the k-th and every n-th after it
  let model
  async function face(ids, k, n) {
    model ??= await h.readFaceFitModel()
    const HEADS = 24049, off = model.mean.length / 3 - HEADS - count[0] - count[1] - average.m.head.teeth.length / 3, total = new Float64Array(HEADS * 3), a = average.m.head.layout.dnaToAnchor
    const other = v => body.head.mirrorVertex(v)
    for (const p of model.patches) {
      if (!ids.includes(p.id)) continue
      const size = p.ids.length * 3, local = new Float64Array(size), middle = !p.id.endsWith('_L')
      for (let j = k; j < Math.min(p.modes, 20); j += n) { const w = (j / n | 0) % 2 ? -1 : 1; for (let i = 0; i < size; i++) local[i] += w * p.pca[j * size + i] }
      p.ids.forEach((id, i) => {
        const v = id - off
        if (v < 0 || v >= HEADS) return
        const w = p.weights[i] * model.mask[v] * 0.01, d = [0, 1, 2].map(c => w * (a[4 * c] * local[3 * i] + a[4 * c + 1] * local[3 * i + 1] + a[4 * c + 2] * local[3 * i + 2])), g = middle ? Math.SQRT1_2 : 1, m = other(v)
        for (let c = 0; c < 3; c++) { total[3 * v + c] += g * d[c]; if (m >= 0) total[3 * m + c] += g * d[c] * (c ? 1 : -1) }
      })
    }
    const fine = new Float64Array(body.vertexCount * 3)
    fine.set(total)
    // the eyeball goes with its lids as a whole, every lash with the lid it grows from
    const parts = new Float64Array(average.parts.length), move = (l, i0, n) => { const s = [0, 1, 2].map(c => l.reduce((t, v) => t + total[3 * v + c], 0) / l.length); for (let i = i0; i < i0 + n; i++) for (let c = 0; c < 3; c++) parts[3 * i + c] += s[c] }
    move([3891, 4019, 4050, 7636], first[0], count[0])
    move([820, 948, 979, 13612], first[1], count[1])
    const L = average.m.head.layout
    let i = 0
    for (const n of L.stripCounts) {
      const strip = L.strips.subarray(i, i + 2 * n), r = first[3] + strip[0], p = average.parts.subarray(3 * r, 3 * r + 3)
      let b = 0, d = 9
      for (let v = 0; v < HEADS; v++) { const e = Math.hypot(average.fine[3 * v] - p[0], average.fine[3 * v + 1] - p[1], average.fine[3 * v + 2] - p[2]); if (e < d) { d = e; b = v } }
      for (const v of strip) move([b], first[3] + v, 1)
      i += 2 * n
    }
    return laid(fine, new Float64Array(average.joints.length), parts, false)
  }
  // real bodies: Humanoit's overall ways bodies differ, without what sex, height, fat and muscle already say
  let ways
  function way(k) {
    if (!ways) {
      const n = body.globalBasis.length / zero.length, raws = Array.from({length: n}, (_, g) => zero.map((_, i) => body.globalBasis[i * n + g]))
      const says = [27, 28, 29].map(c => raws.map(r => body.contours[c].weights.reduce((s, w, i) => s + w * r[i], 0)))
      says.push(raws.map(r => body.evaluate({}, 'a', {reference: true, clean: false, sourceRaw: r}).stature - average.m.stature))
      const basis = [], make = v => { v = [...v]; for (const b of basis) { const d = b.reduce((s, x, i) => s + x * v[i], 0); v = v.map((x, i) => x - d * b[i]) } const l = Math.hypot(...v); return l > 1e-3 ? v.map(x => x / l) : null }
      for (const s of says) { const b = make(s); if (b) basis.push(b) }
      const taken = basis.length
      for (let g = 0; g < raws.length; g++) { const b = make(raws.map((_, i) => i === g ? 1 : 0)); if (b) basis.push(b) }
      ways = basis.slice(taken).map(b => raws[0].map((_, i) => b.reduce((s, x, g) => s + x * raws[g][i], 0)))
    }
    return k === undefined ? ways.length : change({raw: ways[k]}, {})
  }
  // everything there is to do, in one order
  const list = [], add = (name, run) => list.push({name, run})
  for (const [name, to, from] of corners(faces(h.catalog.allPresets))) add(name, () => change(to, from))
  const knobs = sliders(h, average.m)
  knobs.forEach((s, i) => { for (const [w, v] of [['-', s.lo], ['+', s.hi]]) if (v !== s.mid) add(`slider${w}${i}`, () => change(s.at(v), s.from)) })
  for (const e of h.catalog.expressions) add('expr-' + e.id, () => change({head: {expression: {[e.id]: 1}}}, {}))
  const real = [] // [group, name, shape]
  for (const [region, [n, ...ids]] of Object.entries(FACE)) for (let k = 0; k < n; k++) { real.push(['scan_face', `${region} ${k + 1}`, `real-${region}-${k}`]); add(real.at(-1)[2], () => face(ids, k, n)) }
  for (let k = 0; k < way(); k++) { real.push(['scan_body', `body ${k + 1}`, 'real-body-' + k]); add('real-body-' + k, () => way(k)) }
  // the lash styles differ from the plain one by a shift of every point; the brows lie on the average face
  const styles = h.catalog.lashes.map(l => {
    if (l.id === 'default') return [l.label ?? l.id, null]
    const q = show({head: {lashes: l.id}}).parts, o = 3 * first[3]
    return [l.label ?? l.id, q.slice(o).map((x, i) => x - average.parts[o + i])]
  })
  const up = [0, 1, 2].map(c => base[3 * (mesh.n + BONES.length) + c] - average.parts[c]), mark = [5117, 5120, 5118].map(v => [0, 1, 2].map(c => average.fine[3 * v + c] + up[c]))
  return {h, mesh, average, start, bones, base, count, first, list, knobs, show, teeth: bite, lashes: styles, brows: b => brows(mesh, b, mark), real}
}

// what a change moves, small: which points, by how much in 1/32767 of the largest
function packed(d) {
  let top = 0
  const keep = []
  for (let i = 0; i < d.length; i += 3) if (Math.hypot(d[i], d[i + 1], d[i + 2]) > LEAST) { keep.push(i / 3); top = Math.max(top, Math.abs(d[i]), Math.abs(d[i + 1]), Math.abs(d[i + 2])) }
  const id = Uint16Array.from(keep), by = new Int16Array(3 * keep.length)
  keep.forEach((v, k) => { for (let c = 0; c < 3; c++) by[3 * k + c] = Math.round(d[3 * v + c] / top * 32767) })
  return {id, by, scale: top / 32767}
}
const bytes = a => Buffer.from(a.buffer, a.byteOffset, a.byteLength)

if (process.send) {
  const [repo, home] = process.argv.slice(2), w = await workshop(repo, home)
  process.on('message', async m => {
    if (m === 'end') { w.h.close(); process.exit(0) }
    try {
      const {id, by, scale} = packed(await w.list[m.job].run())
      await writeFile(join(m.dir, m.job + '.bin'), Buffer.concat([bytes(id), bytes(by)]))
      process.send({job: m.job, n: id.length, scale})
    } catch (e) { process.send({job: m.job, error: w.list[m.job].name + ': ' + e.message}) }
  })
  process.send({ready: w.list.length})
} else {
  const args = process.argv.slice(2), k = args.indexOf('--jobs'), jobs = k < 0 ? Math.min(6, Math.max(1, availableParallelism())) : +args.splice(k, 2)[1]
  const [repo, home, out] = args
  if (!out) { console.log('node tools/humanoit/bake.mjs <humanoit> <its home> assets/humans'); process.exit(1) }
  const t0 = Date.now(), said = (...a) => console.log(`${((Date.now() - t0) / 1000).toFixed(0).padStart(4)} s `, ...a)
  const dir = await mkdtemp(join(tmpdir(), 'people-'))
  try {
    const got = []
    let next = 0, total = Infinity
    const crew = Array.from({length: jobs}, () => new Promise((ok, no) => {
      const c = fork(fileURLToPath(import.meta.url), [resolve(repo), resolve(home)], {stdio: ['ignore', 'inherit', 'inherit', 'ipc']})
      const give = () => next < total ? c.send({job: next++, dir}) : c.send('end')
      c.on('message', m => {
        if (m.ready) { total = m.ready; if (!next) said(total, 'shapes to work out'); return give() }
        if (m.error) { c.kill(); return no(Error(m.error)) }
        got[m.job] = m
        if (m.job && m.job % 200 === 0) said(m.job, 'done')
        give()
      })
      c.on('exit', code => code ? no(Error('a helper stopped')) : ok())
      c.on('error', no)
    }))
    const w = await workshop(repo, home)
    await Promise.all(crew)
    said('all shapes done')
    const {assemble} = await import('./assemble.mjs')
    await mkdir(out, {recursive: true})
    const shape = async i => { const b = await readFile(join(dir, i + '.bin')), n = got[i].n; return {id: new Uint16Array(b.buffer.slice(b.byteOffset, b.byteOffset + 2 * n)), by: new Int16Array(b.buffer.slice(b.byteOffset + 2 * n, b.byteOffset + 8 * n)), scale: got[i].scale} }
    // the left eye has to go wherever the skin round it goes: if a shape takes them apart, something in here or in Humanoit has changed
    const e0 = 3 * (w.mesh.n + BONES.length), eye = [0, 1, 2].map(c => { let s = 0; for (let i = 0; i < w.count[0]; i++) s += w.base[e0 + 3 * i + c]; return s / w.count[0] })
    const lid = Array.from({length: w.mesh.n}, (_, i) => i).filter(i => Math.hypot(w.base[3 * i] - eye[0], w.base[3 * i + 1] - eye[1]) < 0.018 && w.base[3 * i + 2] > eye[2] - 0.01), group = new Map()
    lid.forEach(i => group.set(i, 1 / lid.length)); for (let i = 0; i < w.count[0]; i++) group.set(e0 / 3 + i, -1 / w.count[0])
    let worst = [0, '']
    for (let k = 0; k < w.list.length; k++) {
      if (!w.list[k].run || !got[k].n) continue
      const {id, by} = await shape(k), d = [0, 0, 0]
      id.forEach((v, i) => { const g = group.get(v); if (g) for (let c = 0; c < 3; c++) d[c] += g * by[3 * i + c] * got[k].scale })
      const far = Math.hypot(...d)
      if (far > worst[0]) worst = [far, w.list[k].name]
    }
    said(`the eyes stay within ${(1000 * worst[0]).toFixed(1)} mm of their lids (farthest: ${worst[1]})`)
    if (worst[0] > 0.02) throw Error('eyes and lids come apart')
    const file = await assemble(w, shape, {refined})
    await writeFile(join(out, 'body.bin'), file)
    await writeFile(join(out, 'teeth.png'), w.teeth.picture)
    await writeFile(join(out, 'layout.bin'), w.layout) // for pictures.mjs
    said(`body.bin, ${(file.length / 1e6).toFixed(1)} MB`)
    w.h.close()
  } finally { await rm(dir, {recursive: true, force: true}) }
  process.exit(0)
}
