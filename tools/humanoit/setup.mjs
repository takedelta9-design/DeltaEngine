// Makes the people of the game on this computer: started by humanoit.bat (or: node tools/humanoit/setup.mjs [back | clothes] [--size 4096]).
// Everything is made in a folder of its own first and only then changes places with the people there were; those go to backup/people-before-humanoit.
import {spawnSync} from 'node:child_process'
import {createHash} from 'node:crypto'
import {existsSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync} from 'node:fs'
import {dirname, join, resolve} from 'node:path'
import {fileURLToPath} from 'node:url'

const HERE = dirname(fileURLToPath(import.meta.url)), GAME = resolve(HERE, '../..'), BESIDE = dirname(GAME)
const FROM = 'https://github.com/azakhary/humanoit.git', VERSION = '933db0b9be735772aaec8ba076e97b060e168213' // the version all this was tried with
const REPO = join(BESIDE, 'humanoit-program'), HOME = join(BESIDE, 'humanoit-people'), PEOPLE = join(GAME, 'assets/humans'), NEW = join(GAME, 'assets/humans-new'), OLD = join(GAME, 'backup/people-before-humanoit')
const OURS = /^(body\.bin|scan\.bin|skin.*|eye_.*|teeth\.png|layout\.bin|tongue\.png|lashes\.png|brow.*\.png|LICENSE-SKINS\.txt)$/ // motion.bin and whatever else is there stays
const args = process.argv.slice(2), k = args.indexOf('--size'), size = k < 0 ? '4096' : args[k + 1]

function stop(text) { console.log('\n' + text); process.exit(1) }
let left = 'Nothing in the game was changed. Start it again to go on from here.'
function run(what, program, list, folder, shell = false) {
  console.log('\n== ' + what)
  const r = spawnSync(program, list, {cwd: folder, stdio: 'inherit', shell})
  if (r.error || r.status !== 0) stop(`This step did not work: ${what}.${r.error ? ' ' + r.error.message : ''} ${left}`)
}
function move(from, to) {
  mkdirSync(to, {recursive: true})
  for (const f of readdirSync(from)) if (OURS.test(f)) renameSync(join(from, f), join(to, f))
}

if (args[0] === 'back') {
  if (!existsSync(join(OLD, 'body.bin'))) stop('There are no earlier people in backup/people-before-humanoit.')
  const now = join(GAME, 'backup/people-from-humanoit')
  move(PEOPLE, now)
  move(OLD, PEOPLE)
  console.log('The earlier people are back. The new ones wait in backup/people-from-humanoit.')
  process.exit(0)
}

if (+process.versions.node.split('.')[0] < 22) stop('Node ' + process.versions.node + ' is too old for Humanoit. Install the current one from https://nodejs.org (22 or newer), then start this again.')
if (!existsSync(join(PEOPLE, 'motion.bin'))) stop('assets/humans/motion.bin is missing: this folder has no game assets. Start it in the folder you play from.')
if (spawnSync('git', ['--version']).status !== 0) stop('Git is not installed: https://git-scm.com')

if (!existsSync(join(REPO, '.git'))) run('Fetching the Humanoit program (about 1 minute)', 'git', ['clone', '--filter=blob:none', '--no-checkout', FROM, REPO], BESIDE)
if (spawnSync('git', ['rev-parse', 'HEAD'], {cwd: REPO}).stdout?.toString().trim() !== VERSION || !existsSync(join(REPO, 'package.json'))) run('Setting it to the version tried with this game', 'git', ['checkout', '--quiet', VERSION], REPO)
if (!existsSync(join(REPO, 'node_modules/.package-lock.json'))) run('Fetching what the program needs', 'npm', ['ci', '--no-audit', '--no-fund'], REPO, process.platform === 'win32')
if (!existsSync(join(HOME, 'PrivateAssets/Materials/manifest.json'))) run("Fetching Humanoit's people (about 83 MB). They are MetaHuman data by Epic Games: read the terms, then type I agree", 'node', ['scripts/local-setup.mjs', '--home', HOME], REPO)

// clothes from Humanoit's sewing patterns. The game goes on without them if this does not work
function clothes() {
  left = 'The people are finished and the game works without these clothes. "humanoit.bat clothes" tries only this step again.'
  const to = join(GAME, 'assets/clothes'), made = join(GAME, 'assets/clothes-new')
  rmSync(made, {recursive: true, force: true})
  run('Cutting and sewing clothes (a few minutes)', 'node', [join(HERE, 'garments.mjs'), '--humanoit', REPO, '--home', HOME, '--out', made], GAME)
  if (!existsSync(join(made, 'bodies.bin')) || readdirSync(made).filter(f => f.endsWith('.cut')).length < 10) stop('Something is missing among the new clothes. ' + left)
  rmSync(to, {recursive: true, force: true}) // (only ever made here)
  renameSync(made, to)
}
if (args[0] === 'clothes') {
  clothes()
  console.log('\nDone: the new clothes are in the wardrobe of creator.bat, under "Cut and sewn from real patterns".')
  process.exit(0)
}

// bodies that were finished before a later step failed are kept, as long as nothing they are made with has changed
const mark = join(NEW, 'bodies.done'), made_with = createHash('sha256').update(VERSION)
for (const f of readdirSync(HERE).sort()) if (/\.(mjs|json)$/.test(f) && !['setup.mjs', 'pictures.mjs', 'pack.mjs', 'garments.mjs'].includes(f)) made_with.update(readFileSync(join(HERE, f)))
const key = made_with.digest('hex')
if (existsSync(mark) && readFileSync(mark, 'utf8') === key) console.log('\n== Bodies and faces are there from last time')
else {
  rmSync(NEW, {recursive: true, force: true})
  run('Working out bodies and faces (a few minutes)', 'node', [join(HERE, 'bake.mjs'), REPO, HOME, NEW], GAME)
  writeFileSync(mark, key)
}
run('Painting skins and eyes (a few minutes, needs Chrome or Edge)', 'node', [join(HERE, 'pictures.mjs'), REPO, HOME, NEW, '--size', size], GAME)

const made = readdirSync(NEW), skins = made.filter(f => f.startsWith('skin4k_')).length
if (skins !== 18 || !['body.bin', 'layout.bin', 'teeth.png', 'lashes.png', 'brow_full.png', 'eye_brown.png'].every(f => made.includes(f) && statSync(join(NEW, f)).size > 0)) stop('Something is missing among the new people. Nothing in the game was changed.')
console.log('\n== Changing places')
if (!existsSync(join(OLD, 'body.bin'))) move(PEOPLE, OLD) // the people from before Humanoit are kept once, later rounds replace only what came from it
else for (const f of readdirSync(PEOPLE)) if (OURS.test(f)) rmSync(join(PEOPLE, f))
move(NEW, PEOPLE)
rmSync(NEW, {recursive: true, force: true})
console.log(`\nDone: the people of the game now come from Humanoit. Start creator.bat or start.bat.\nThe earlier ones are in backup/people-before-humanoit ("humanoit.bat back" brings them back, for a version of the game from before this).`)
clothes()
console.log('\nDone: clothes cut from real patterns are in the wardrobe of creator.bat.')
