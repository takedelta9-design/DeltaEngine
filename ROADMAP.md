# Roadmap: a hyper-realistic world

The look of the world in detail. The order of work for the whole engine is in `PLAN.md`.

Written 2026-12-18. Each phase is finished, measured and looked at before the next one starts. Every step lands in the main source, so
`start.bat` always opens the latest state.

Frame budget: 16.6 ms at 1920x1080 on the RX 7700S (8 GB). `treeworld bench`, 1080p, shadows redrawn every frame:

| view | before the ground rework | now (drawn at 80%, rebuilt to 1080p) |
|---|---|---|
| eye level, shore | 18-19 fps | 38 fps |
| eye level, inland meadow | 16 fps | 37 fps |
| low over the canopy | 18 fps | 29 fps |
| high overview | 19 fps | 44 fps |

Shadows take 5-10 ms of that in the benchmark, which redraws all of them every frame; the game redraws one cascade when it has to.

## Culling
- [x] Frustum culling on the GPU
- [x] Occlusion culling: trees hidden in the last frame's depth are skipped (shore view: 106,570 trees drawn -> 148). Pictures with it on
      and off are identical standing, walking and flying; 61 of 2 million pixels differed in one of the fast turns
- [x] Occlusion for grass
- [ ] Trees culled from the shadow maps when their shadow cannot be seen

## Phase 1: ground that looks like ground (done)
- [x] 45 CC0 scans from Poly Haven at their photographed size, block-compressed (566 MB on the GPU instead of 1.8 GB)
- [x] Hex tiling: no visible repeat, no smeared far copy
- [x] SPOM v1 on all ground within 30 m: real relief, self-shadowing, correct depth, cut-out crests
- [x] Aerial scans carry the variation between 10 and 200 m; scanned cliffs at two scales
- [x] Screen-space ambient occlusion, local exposure, rebalanced sky and bounce light
- [x] One sward: blades and haze share one amount of grass, no rings, to the horizon
- [x] Wildflowers with petals, in drifts
- [x] Relief to 250 m without a line; relief on debris
- [x] The aerial rock scan no longer prints stones on soft ground
- [x] Every visible ground pixel shaded once, after trees and grass

## Phase 2: SPOM v2
Pearl Abyss has not published how Crimson Desert does it, and public analysis disagrees: most call it silhouette POM, one teardown says
it is displaced geometry with POM filling the gaps. The plan takes the best of both.
1. [x] **Relief cache, our own method** (instead of cone-step maps; see ENGINE.md). The mixed ground is baked once per place into height
   maps that follow the camera, and rays jump through a pyramid of highest points. Reach 70 m instead of 30 m at the same or lower cost,
   with sun shadow, sky shade, textured steep sides and tree roots.
2. **Cliffs.** Done inside the face (`rock_march`); open: the outline. The same march along the face's own projection axis, with the lid pushed out along the normal. Done when a cliff edge
   against the sky is jagged.
3. [x] **Tree bark.** Parallax on trunks within 14 m, from CC0 bark scans. Still open: a rough outline (the edge of a trunk is smooth).
4. **Cast shadows on the relief.** Read the sun's shadow map at the hit point instead of at the lid.
5. [x] **Big stones as geometry.** Scanned CC0 rocks and boulders as instanced meshes, sunk into the ground.

## Phase 3: things meet
1. [x] Ground rises against each trunk, with splashed soil, moss and shade. Roots run out over the ground from big trunks (relief cache).
2. [x] Litter by cause: leaves and twigs under crowns, needles under conifers, bare soil on trails.
3. Wetness from the terrain: darker, smoother hollows and stream banks, from a flow map.
4. [x] Understorey: scanned ferns, herbs, branches, bark, logs and stumps (`src/props.rs`).

## Phase 4: trees up close
1. [x] Bark scans instead of the painted bark (birch: scanned relief under painted colour, as no CC0 birch scan was found).
2. [x] Scanned leaves with normal and roughness maps, 9 species in 16 shapes. Still open: scanned translucency, clumps with bent normals.
3. [x] Wind on trunks, branches and leaves, from the same gusts as the grass. Still open: shadows that sway with them.
4. [x] Full meshes to 34 m, a light mesh to 180 m, colour matched to the impostors (`tools/dev/cal.sh`). Still open: sharper impostors.

## Phase 5: light
1. [x] Bounce light: a light volume around the camera (`src/gi.wgsl`), with sun flecks on the forest floor.
2. [x] Sky occlusion under the crowns, from the same volume (out to about 165 m).
3. [x] Contact shadows and sky occlusion for debris, plants, grass and tree stems, softening with distance from the caster. Still open: sharp leaf shadows.
4. [x] Light shafts through the canopy; morning mist in the valleys.
5. Screen-space reflections on water and wet ground.

## Phase 6: image and speed
1. Temporal anti-aliasing with motion vectors instead of 4x MSAA: cheaper, and lets SPOM, AO and shadows use fewer samples.
2. The choice of materials cached in a clipmap texture: it changes over metres, not pixels.
3. Streaming spread over frames so it never costs one.
4. [x] Render scale with a sharp rebuild (`--scale`, 0.8 unless given).
5. [x] The live window shows frames straight from the GPU (46 -> 56 fps at the starting view). Still open: the CPU waits for the GPU
   three times per frame; overlapping the two would save more. (Done: frames overlap, see ENGINE.md.)
6. [x] The sun's mirror image on water is weakened by the angle it is seen at, so it no longer burns out white from high up.

## Phase 7: the world
Waterfalls, lakes joined to rivers, rivers that always run downhill; erosion from a simulated flow map; weather and seasons.
