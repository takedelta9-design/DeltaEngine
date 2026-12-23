// Which people and which sliders are worked out with Humanoit's own tools. Everybody here is an adult.
// Settings are Humanoit's: `targets` (its body measurements by number, cm), `detail` (proportions, contours, bust, glutes, sculpt), `digits`
// (hands and feet), `head` (face -100..100, teeth, expression).
export const SPREAD = 2.5 // the same number as in src/human.rs: how many usual differences a measured slider's end is
const FAT = 27, SEX = 28, MUSCLE = 29, HEIGHT = 0
const both = o => ({left: {...o}, right: {...o}})
const sum = (...l) => {
  const o = {}
  for (const x of l) for (const [k, v] of Object.entries(x ?? {})) o[k] = (o[k] ?? 0) + v
  return o
}
const times = (x, k) => Object.fromEntries(Object.entries(x).map(([a, v]) => [a, v * k]))

// the middle of Humanoit's ready faces, women and men apart
export function faces(presets) {
  const mean = l => times(sum(...l.map(n => presets[n].values ?? presets[n].settings?.values)), 0.8 / l.length)
  return {female: mean(['iris', 'lena', 'mira', 'noa']), male: mean(['orion', 'kai', 'ari'])}
}
// Humanoit knows no age: what sixty years do to a grown body and face, in its own sliders
const OLD = {
  face: {earSize: 45, noseLength: 38, noseWidth: 22, tipAngle: -34, noseDepth: 10, cheekVolume: -40, cheekHeight: -18, cheekbone: 10, upperLip: -48, lowerLip: -28, cornerLift: -38, mouthWidth: 8, eyeOpen: -26, browHeight: -22, eyeDepth: -26, eyeTilt: -14, temples: -28, jawWidth: 14, jawHeight: -14, chinDepth: 8},
  proportions: {headZ: 18, ribZ: -10, waistDepth: 9, kneeZ: 6, neck: -5, upper: -6, calf: -5, hip: -2},
  sculpt: {posture: 45, abdomen: 32},
  breasts: {gravity: 62, upper: -40, roundness: -20}, glutes: {gravity: 50, projection: -5, roundness: -30},
}
const FAT_AT = {min: -1.7, average: 0, max: 1.5}, MUSCLE_AT = {min: -1.5, average: 0, max: 1.7}
export const TALL = {female: [135, 163, 191], male: [148, 176, 204]}
const CUP = {min: {size: -30, projection: -9}, average: {}, max: {size: 45, projection: 14, width: 8}}
const FIRM = {min: {gravity: 70, lift: -9, upper: -45, roundness: -15}, average: {}, max: {gravity: -55, lift: 7, upper: 30, roundness: 30}}
const SHAPE = {average: {}, ideal: {shoulder: 4, waist: -6, waistDepth: -4, pelvisY: 18, kneeY: 6, neck: -2}, uncommon: {shoulder: -4, waist: 7, waistDepth: 6, pelvisY: -20, kneeY: -7, neck: 3}}

export function person(face, {sex = 'female', age = 'young', muscle = 'average', weight = 'average', tall = 1, cup = 'average', firm = 'average', shape = 'average'} = {}) {
  const old = age === 'old' ? 1 : 0
  const cm = TALL[sex][tall] - 4 * old
  return {
    targets: {[SEX]: sex === 'female' ? 1 : -1, [HEIGHT]: cm, [FAT]: FAT_AT[weight] + 0.3 * old, [MUSCLE]: MUSCLE_AT[muscle] - 0.6 * old},
    detail: {
      proportionVersion: 2, proportions: sum(SHAPE[shape], times(OLD.proportions, old)), ...times(OLD.sculpt, old),
      ...(sex === 'female' && {breasts: both(sum(CUP[cup], FIRM[firm], times(OLD.breasts, old)))}), ...(old && {glutes: both(OLD.glutes)}),
    },
    head: {values: sum(face[sex], times(OLD.face, old))},
  }
}
// where people come from shows in the face, on average and never surely: mild, and only against the middle of all
const KIN = {
  african: {noseWidth: 62, bridge: -48, noseDepth: -14, noseLength: -8, upperLip: 55, lowerLip: 52, mouthWidth: 14, mouthDepth: 38, chinDepth: -8, eyeSpace: 8, skullDepth: 16, browHeight: 6, faceWidth: -4},
  asian: {faceWidth: 20, cheekbone: 30, cheekHeight: 8, bridge: -46, noseDepth: -26, noseWidth: 16, noseLength: -6, browDepth: -36, eyeDepth: 34, eyeTilt: 22, eyeOpen: -18, skullDepth: -18, chinDepth: -6, upperLip: 6},
  caucasian: {bridge: 18, noseDepth: 14, noseWidth: -16, noseLength: 8, browDepth: 12, eyeDepth: -12, upperLip: -10, lowerLip: -8, cheekbone: -6},
}

// [name, settings, against which settings] for everything that is not a slider of the creator
export function corners(face) {
  const o = [], P = s => person(face, s), ages = ['young', 'old'], three = ['min', 'average', 'max']
  for (const sex of ['female', 'male']) {
    for (const age of ages) {
      for (const weight of three) {
        for (const muscle of three) o.push([`${sex}-${age}-${muscle}muscle-${weight}weight`, P({sex, age, muscle, weight}), {}])
        for (const [n, tall] of [['min', 0], ['max', 2]]) o.push([`${sex}-${age}-${weight}weight-${n}height`, P({sex, age, weight, tall}), P({sex, age, weight})])
        if (sex === 'female') for (const cup of three) for (const firm of three) if (cup !== 'average' || firm !== 'average') o.push([`female-${age}-${weight}weight-${cup}cup-${firm}firmness`, P({sex, age, weight, cup, firm}), P({sex, age, weight})])
      }
    }
    for (const shape of ['ideal', 'uncommon']) o.push([`${sex}-${shape}proportions`, P({sex, shape}), P({sex})])
  }
  for (const [k, values] of Object.entries(KIN)) o.push(['kin-' + k, {head: {values}}, {}])
  return o
}

// the creator's sliders: {group, name, unit, lo, mid, hi, at(value) -> settings, from: settings it is measured against}
export function sliders(h, average) {
  const o = [], clean = s => s.replaceAll('/', '-').replaceAll('|', ' ').trim()
  const put = (group, name, unit, lo, mid, hi, at, from = {}) => o.push({group: clean(group), name: clean(name), unit, lo, mid, hi, at, from})
  // body measurements: cm, each with the others as Humanoit keeps them
  const t = (average.values[0] - 135) / 85, between = ([a, b]) => a + (b - a) * t
  for (const [group, ids] of Object.entries(h.ranges.bodyGroups)) for (const id of ids) {
    if ([FAT, SEX, MUSCLE, HEIGHT].includes(id) || group === 'Diagnostics') continue
    const r = h.body.rangeTable[id]
    put(group, h.body.contours[id].name.replace(/^Bust$/, 'Chest'), 'cm', between(r.low), average.creatorValues[id], between(r.high), v => ({targets: {[id]: v}}))
  }
  for (const c of h.proportions.proportions) put('Proportions', c.label, c.unit, c.min, 0, c.max, v => ({detail: {proportionVersion: 2, proportions: {[c.id]: v}}}))
  for (const [id, label, lo = -100, hi = 100] of h.sculpt.localControls) put('Sculpt', label, '%', lo, 0, hi, v => ({detail: {[id]: v}}))
  const woman = {targets: {[SEX]: 1, [HEIGHT]: 163}}
  for (const c of h.breasts.breastControls) put('Chest shape', c.label, c.unit, c.min, 0, c.max, v => ({...woman, detail: {breasts: both({[c.id]: v})}}), woman)
  for (const c of h.glutes.gluteControls) put('Glutes', c.label, c.unit, c.min, 0, c.max, v => ({detail: {glutes: both({[c.id]: v})}}))
  for (const c of h.contour.contourControls) put(c.group, c.label, c.unit, c.min, c.default ?? 0, c.max, v => ({detail: {localContours: {[c.id]: v}}}))
  const toe = /^(Big|Second|Third|Fourth|Little) toe$/
  for (const c of h.extremities.digitControls) {
    // nails are plates of their own there and part of the skin here: their shape, polish and gloss have nothing to work on
    if (c.kind !== 'shape' || c.group === 'Nails' || /Nail|Residual/.test(c.id) || (c.area === 'Feet' && toe.test(c.group) && !/(Length|Width|Depth)$/.test(c.id))) continue
    put(c.area + ' · ' + c.group, c.label, c.unit, c.min, 0, c.max, v => ({digits: both({[c.id]: v})}))
  }
  for (const [group, id, label] of h.catalog.semantics) put('Face · ' + group, label, '%', -100, 0, 100, v => ({head: {values: {[id]: v}}}))
  for (const c of h.catalog.teethControls) put('Teeth', c.label, '', c.min, 0, c.max, v => ({head: {teeth: {[c.id]: v}}}))
  const seen = new Set()
  for (const s of o) {
    const k = s.group + '|' + s.name
    if (seen.has(k)) s.name += ' 2'
    seen.add(k)
  }
  return o
}
