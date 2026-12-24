// Opens Humanoit's own body and head (https://github.com/azakhary/humanoit, MIT) in plain Node, without a browser: its code is bundled the way
// the local mode of its editor builds it, and its character files are handed over by a server only this computer reaches. Nothing leaves the computer.
import {createServer} from 'node:http'
import {createRequire} from 'node:module'
import {mkdtemp, readFile, rm} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import {join, resolve} from 'node:path'
import {pathToFileURL} from 'node:url'

const ENTRY = `export {loadEpic} from './src/epic/index.js'
export * as proportions from './src/epic/proportions.js'
export * as contour from './src/epic/contour.js'
export * as breasts from './src/epic/breasts.js'
export * as glutes from './src/epic/glutes.js'
export * as sculpt from './src/epic/sculpt.js'
export * as ranges from './src/epic/ranges.js'
export * as catalog from './src/head/catalog.js'
export * as extremities from './src/extremities/controls.js'
export {readFaceFitModel} from './src/conform/face-fit-model.js'
export {spatialParents} from './src/character/spatial.js'
export {restDentition} from './src/head/dental-envelope.js'
export {posedJaws} from './src/head/dental-frame.js'
export {tongueFit} from './src/head/tongue-fit.js'
export {dentalColors} from './src/head/dental-color.js'
export {frameVertices} from './src/head/projection.js'
export {Vector3} from 'three'
export {createTailored} from './src/clothing/tailored.js'
export {addGarmentPreset} from './src/clothing/atelier.js'
export {createGarment} from './src/clothing/wardrobe.js'
export {garmentUniforms, shaderOptions} from './src/clothing/shader.js'
export {weaveMaps} from './src/clothing/weave-export.js'`

export async function openHumanoit(repo, home) {
  repo = resolve(repo)
  home = resolve(home)
  const there = p => import(pathToFileURL(join(repo, p)))
  const {localModelOnly, loadIsolated} = await there('scripts/character-runtime/isolated.mjs')
  const plugin = await localModelOnly(home)
  const {build} = await import(pathToFileURL(createRequire(join(repo, 'package.json')).resolve('esbuild')))
  const flag = n => ['import.meta.env.' + n, 'true']
  const define = {'import.meta.env.MODE': '"petite"', 'import.meta.env.BASE_URL': '"/"', ...Object.fromEntries(['DEV', 'HUMANOIT_WEB_LIBRARY', 'HUMANOIT_PROFILE_ONLY', 'HUMANOIT_STUDENT', 'HUMANOIT_NATIVE_TILES'].map(flag)), ...plugin.config().define}
  const server = createServer((q, r) => plugin.api.character(q, r, async () => {
    // whatever is not a character file is a plain file of its public folder
    const path = resolve(repo, 'public', '.' + decodeURIComponent(q.url.split('?')[0]))
    try {
      if (!path.startsWith(resolve(repo, 'public'))) throw Error()
      const b = await readFile(path)
      r.writeHead(200, {'Content-Length': b.length, 'Content-Type': path.endsWith('.json') ? 'application/json' : 'application/octet-stream'})
      r.end(b)
    } catch {
      r.writeHead(404)
      r.end()
    }
  }))
  await new Promise(ok => server.listen(0, '127.0.0.1', ok))
  const origin = 'http://127.0.0.1:' + server.address().port
  const fetch = globalThis.fetch
  globalThis.fetch = (u, {cache, credentials, mode, integrity, ...rest} = {}) => {
    const to = new URL(typeof u === 'string' ? u : u.url ?? u.href, origin + '/')
    if (to.origin !== origin) throw Error('Humanoit asked for something outside this computer: ' + to.origin)
    return fetch(to, rest)
  }
  globalThis.window = globalThis
  globalThis.location = new URL(origin + '/editor.html')
  const out = await mkdtemp(join(tmpdir(), 'humanoit-'))
  try {
    await build({stdin: {contents: ENTRY, resolveDir: repo, sourcefile: 'deltaengine.js'}, bundle: true, format: 'esm', platform: 'node', target: 'node20', outfile: join(out, 'humanoit.mjs'), define, logLevel: 'error',
      alias: {'@/editor': join(repo, 'src/app/nixie/vfx-editor/editor'), '@/lib': join(repo, 'src/app/nixie/vfx-editor/lib')}})
    const code = await import(pathToFileURL(join(out, 'humanoit.mjs')))
    const body = await code.loadEpic({native: false})
    await Promise.all([body.enableReference(), body.enableHead({})])
    const raw = await loadIsolated(home)
    const blocks = JSON.parse(raw.assets.get('model.json')).geometry.blocks
    return {...code, body, coarse: code.spatialParents(raw.body.originMesh, blocks), close: () => server.close()}
  } finally {
    await rm(out, {recursive: true, force: true})
  }
}
