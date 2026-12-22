# The overhaul: design, evidence, order of work

Started 2026-12-19. This file is the plan the brief (`FABLE_OVERHAUL_PROMPT.md`) asks for. It is kept true as steps land: each
section says what is **measured**, what is an **estimate**, and what is **my own idea**.

## What the measurements say (step 1)

`treeworld views <tag>` draws ten fixed views into `out/views/<tag>/` with the GPU time of every part (`src/views.rs`). They stay the
before and after for the whole project. `VIEW=n` draws one, `VIEWS_MOVE=3` takes the picture at the end of a second of walking
sideways, which is how a moving camera sees it.

Before (1080p, drawn at 80%, 4x MSAA): 13.5 to 37.6 ms, only the look up into a crown under 16.6 ms.

Three findings changed the plan:

1. **Trees cost shading, not triangles.** `PLAN.md` said the opposite. With a trivial pixel shader the same meshes take 2.9 ms instead
   of 11.5 ms. Leaves overlap many times and each layer was lit in full, then hidden. *Measured.*
2. **The ground has no single expensive part.** Of 13 ms on the forest floor: terrain height and slopes 2.6, choosing materials 2.0,
   relief march 4.0, reading the scans 1.0, lighting and the rest 3.4. It scales with the number of pixels. *Measured.*
3. **The card's modern features work in wgpu 30 and are fast** (`D:\Dev\test\gpuprobe`, a test crate of its own):

| test on the RX 7700S | result |
|---|---|
| Ray queries, 1.33 M camera rays + 1.33 M sun rays, 32,761 trees of 60,000 triangles each (2 billion instanced) | 1.9 to 2.8 ms |
| The same against 2,000-triangle and 200-triangle trees | 1.5 to 3.1 ms: the triangle count hardly matters |
| Rebuilding the top level structure | 0.9 ms for 4,096 trees, 4.2 ms for 32,761 |
| Building one tree of 60,000 triangles | under 0.2 s, once |
| Compute rasterizer with 64-bit `atomicMax` | 7 M points per ms, also when they pile up on each other |
| Adapter reports | ray query, ray tracing pipelines, mesh shaders, 64-bit atomics, subgroups, f16, binding arrays, barycentrics, conservative raster, multi-draw count: all yes |

   Mesh shaders were not tested in a picture: nothing below needs them. *Measured, except where said.*

What gives the pictures away as computer graphics, by view (my own judgement of `out/views/before`):

| view | what gives it away |
|---|---|
| trunk at arm's length | bark is a flat pattern on a perfect cylinder, no flare into the ground; grass in even straw clumps |
| up into a crown | every leaf card the same size and visibly a card; few branches, no twigs; no glow of light through leaves around the sun |
| forest floor | shadows are soft blobs, no sharp sun flecks; trunks all alike; bushes are balls |
| forest edge | all trees one age and height, crowns start at one height; no layers of undergrowth |
| meadow | the wood behind is a wall of equal trees; mountains are smooth lumps; clouds are flat |
| cliff | the camera stands too close: stretched texture, no blocks or ledges at that scale |
| river bank | the river is a straight canal, foam looks painted on; banks have no undercut or reeds |
| over the canopy | crowns are pom-poms of one size; mountains without valleys or ridges |
| very high | terraced, uneroded mountains; bare patches as blots |
| evening | no warm low light, no long shadows, sky grey: the scene goes flat when the sun is low |

So the order by effect on the picture: **who the trees are** (age, size, shape by neighbours), **light** (sharp sun, low sun, light
through leaves), **land** (erosion, drainage), then water and clouds. Speed runs alongside, because nothing counts until it fits 16.6 ms.

## The ideas

### 1. Depth first, light once (done for trees)
Everything that is cut out by alpha is drawn twice: depth and coverage alone, then light where the depth is its own. It replaced
nothing visible and took the forest edge from 26.6 to 19.4 ms with a picture that differs by 0.0007 of a grey level on average.
Builds on: the usual depth pre-pass; the point here is only that it was the dominant cost and nobody had measured it.
Next: the same for impostors (5 to 7 ms over the canopy), grass and debris.

### 2. One picture gathered over time (done)
`taa.rs`, `taa.wgsl`. The scene is drawn at 67%, shifted by a part of a pixel each frame; each display pixel keeps what earlier
frames gathered at its place, found again through depth and the previous camera, held inside the spread of the colours around it
now. 0.3 ms. It replaces the sharpening rebuild in `post.wgsl` (kept behind `TAA=0`). Builds on: Karis 2014, Salvi 2016 variance
clipping, temporal upsampling as in FSR 2. Known weak spot, *measured in pictures*: grass seen while walking sideways is softer than
before, because blades move with the wind and have no motion vectors yet.
It also makes every later technique cheaper: anything that needs many samples can take one a frame.

### 3. One light: rays against the real world (built, measured, switched off)
Since this was written that has changed: rays are now on wherever the card can trace them, and `RAYS=0` or the Rays setting turns them off. What
follows is the state of the first build.

`rays.rs`, `rays.wgsl`, `RAYS=1`. The trees within 190 m stand in one structure built from the drawn meshes: all the wood, each leaf
card as a square shrunk to 80% (the choice Assassin's Creed Shadows shipped: no texture is read along the ray). The block of trees is
read back from the card when the camera has walked 24 m and the structure rebuilt a frame or two later. Ground and tree meshes ask one
ray a pixel towards a random point of the sun's disc; the picture gathered over time averages them.
**Result, measured:** it works and never hung the card, but it costs 2.9 to 5.1 ms a frame (ground +1.4, trees +0.6, the rest in
passes around it) and the picture differs little from the shadow maps: crowns shade themselves more deeply, ground shadows look the
same, because a crown of cards is nearly closed and leaves no flecks. The probe's 1.5 ms did not carry over: there the rays came from
a compute pass, here from inside two large pixel shaders (a ray inside the ground shader's loop cost 5 ms on its own; outside the
loop 1.4). So the old systems stay and rays are off by default. What would make them win: tracing from a compute pass into a shadow
picture at the drawn size, and crowns that have real gaps (idea 4 and the growth of trees per place).
*Own idea, not built:* leaf sprays as boxes with a Beer-Lambert chance of passing, for the far level.

### 4. One list per tree (designed, not built)
A tree is an ordered list: stems by thickness, leaf sprays in a fixed random order. What is drawn is a prefix of the list whose
length follows the size on screen; the sprays still drawn grow so the leaf area stays the same, and each shrinks to nothing before it
leaves the list (Cook, Halstead et al. 2007, stochastic simplification; AMD's 2025 GPU tree generator does the same per frame). That
is one mesh instead of three with two dithered hand-overs, and triangle counts that fall with distance without steps.
*Own idea:* the same list continues past the tree: sprays as points through the 64-bit atomic rasterizer where they are smaller
than a pixel, so the impostors and both far marches would have the same source as the mesh. The probe says 7 M points per ms, so about
14 M points in budget: enough for the 180 m to 2.7 km band only if a tree there needs fewer than about 150 points. Not proven.

### 5. A forest that has a history (done)
`stand()` and `cell_tree` in `common.wgsl`, parameter `stands` (0 gives the even wood of before). Placement was one tree per 6 m cell
with size from noise. Real woods are a mosaic of patches of different age: a storm gap
full of thin young trees beside old stands with few big ones, deadwood where a patch fell recently. Age per patch drawn from an
exponential distribution (the stationary result of gap models), size and density from age (self-thinning), a one-pass priority rule so
a big tree keeps small ones out from under it. Every place can still be worked out alone.
*Own idea in this form; builds on* forest gap models (JABOWA and after), Reineke's and Yoda's thinning laws, random-priority thinning.

### 6. Land with drainage (designed)
Rivers on a network that is downhill by construction (jittered nodes that drain to their lowest neighbour, refined in levels as in
Dendry, Gaillard et al. 2019), valleys carved towards it, and gully noise aligned to the slope (Runevision 2026, reimplemented from
the description: its code is MPL) whose strength is tied to the distance from the network. *The last link is my own idea.* The cost
of `terrain_h` is the risk: the ground calls it three times a pixel. It needs the height cached in the clipmap first.

### 7. The ground as one cached surface (done: `site.rs`, `site.wgsl`, `siteread.wgsl`)
The relief cache already bakes the mixed height of the ground around the camera. Baking colour, normal and roughness beside it
turns per-pixel work (materials 2.0 + scans 1.0 + part of the rest) into two reads. Within about 6 m the texels are larger than the
pixels, so the direct path stays there. *Estimate:* forest floor ground 9.7 to about 6 ms at 67%.

## What replaces what

| part | today | becomes | state |
|---|---|---|---|
| Image | 4x MSAA at 80%, sharpening rebuild | 4x MSAA at 67%, gathered over time | done |
| Tree cull | all 9.4 M cells, twice a frame | the 0.8 M cells within drawing distance | done, 1.1 to 0.4 ms |
| Far forest march | even steps, a fine walk inside | a walk through the pyramid of highest points | done, small gain |
| Drawing trees | three meshes, lit per layer | depth first, lit once | done |
| | three meshes with two hand-overs | one list, prefix by size | designed |
| | impostors, two marches | kept; points only if the test wins | open |
| Light | cascades + close maps + land light + volume + SSAO | rays into one structure; cascades far | built, lost on cost, off |
| Placement | noise per cell | patches with an age | done |
| Growing trees | 16 offline trees | the same 16, shaped per place by neighbours | open |
| Land | layered noise | drainage network + aligned gullies | designed |
| Ground | per pixel from 45 scans | which ground lies where is cached (land cache), the scans are still read per pixel | done, ground 9.2 to 5.1 ms on the forest floor |
| Grass | blades + haze | kept: it is already one amount in two forms | earned its place |
| Water | wave trains from sines | a simulated sea (FFT, four patches), foam, surf, light net on the bed | done, not timed |
| Air | analytic sky, flat clouds, marched mist | not started | open |

## Where it stands (2026-12-19, end of the first night)

Whole frame, ms, same ten views (`out/overhaul/times_before.txt`, `times_final.txt`):

| view | before | now |
|---|---|---|
| 01 trunk | 22.7 | 15.6 |
| 02 crown against the sun | 14.6 | 8.3 |
| 03 forest floor | 30.2 | 20.3 |
| 04 forest edge | 26.6 | 16.7 |
| 05 meadow | 26.5 | 19.4 |
| 06 cliff | 37.6 | 25.8 |
| 07 river bank | 24.9 | 17.0 |
| 08 over the canopy | 28.1 | 18.2 |
| 09 very high | 35.2 | 25.0 |
| 10 evening | 28.9 | 18.2 |

Two of ten views are inside 16.6 ms, two more within half a millisecond, six are not. **The goal of 60 fps in every eye-level view
is not reached.** What is left is almost all one thing: `shade_ground`, which is the ground (9.5 ms on the forest floor, 18.8 on the
cliff) and also the far land of both marches (11 ms from very high). Idea 7 is the answer to it and is the next step.

Other measured findings:
- 2x MSAA instead of 4x saves 1.2 to 1.7 ms (`TREE_MSAA=2` works now), but crowns come out darker and the dithered hand-overs have
  three steps instead of five. Not taken until those are retuned.
- Not done: one list per tree, drainage and erosion, ground cache, air and water, the cliff view (it stands too close to a wall and
  should be picked again).
- `main.rs` is 2,570 lines instead of 3,500: the land on the CPU (`world.rs`), texture loading (`tex.rs`), bounce light (`gi.rs`),
  the relief cache (`relief.rs`), the tour, sheets, benchmark and video (`tour.rs`) and the three new parts are files of their own.
  `Renderer`, its `build` and `frame` are still one block of 2,000 lines.
- Not checked: `popscan`, `dolly`, `seam` after these changes, and the live window by eye.
- `tour` (66 s, `out/overhaul/flythrough_night1.mp4`): 23.2 ms a frame on average with every shadow map redrawn each frame, worst
  frame 86 ms at 62.7 s. That one frame is not looked into yet.

## Second day (2026-12-19): land cache and the sea

**Land cache.** Measured first: on the forest floor the choice of materials with climate and tree density took 2.4 ms, terrain heights
1.3 or more, the scans 0.6, the relief march 1.2. So what is cached is the choice and the heights, not the colours. Four squares of
2048 texels around the camera (texels 0.13, 0.5, 2 and 8 m; 262 m to 16.8 km across), filled in tiles by a compute pass as the camera
moves. They hold terrain height, water level, the climate fields, the sward and the three strongest materials with their weights.
The material ids are read at one jittered texel a frame and the picture gathered over time averages them.

Whole frame, ms, measured with nothing else on the card (`out/views/site1`):

| view | before the cache | with it |
|---|---|---|
| 01 trunk | 15.6 | 12.6 |
| 02 crown against the sun | 8.3 | 7.5 |
| 03 forest floor | 20.3 | 15.1 |
| 04 forest edge | 16.7 | 13.5 |
| 05 meadow | 19.4 | 14.8 |
| 06 cliff | 25.8 | 15.1 |
| 07 river bank | 17.0 | 13.4 |
| 08 over the canopy | 18.2 | 14.2 |
| 09 very high | 25.0 | 19.6 |
| 10 evening | 18.2 | 14.5 |

Every eye-level view is inside 16.6 ms; only the view from 1,600 m is not (the far marches, 11 ms). These numbers are from the first
version (five squares of 1024); the four squares of 2048 used now, and everything below, have **not been timed**: another copy of the
engine was open on the card for the rest of the day.

**The sea** (`ocean.rs`, `ocean.wgsl`, `searead.wgsl`). A sea still growing under its wind (JONSWAP), in four patches that repeat over
the water: 251 m, 47 m, 9.3 m and 1.9 m, 256 x 256 each, turned from wave numbers into heights by a transform in compute every frame.
- The mesh of the sea moves with the three larger patches, sideways too, which is what sharpens crests.
- Where the surface folds over itself foam is made, and it fades over seconds. It opens from a sheet into a web as it thins.
- Slopes come with their spread inside the pixel, so distant water turns from waves into roughness by itself.
- From far off a second reading of the largest patch, turned and stretched, hides the repeat.
- Surf: over a shelving bed crests slow with the root of the depth, close up, break under 1.3 m and run up the sand as a sheet.
- A net of light on the sea bed from the slopes above it, a green glow through crests against the sun.
- Lakes and rivers read the same patches (only the short ones); their meshes do not move.

Found on the way: the sharpening after the gathering, the bloom and the gathering itself were all suspected of the dark rims round
glints; none of them was it (it is the warm colour of the sun in the dim edge of each glint). The gathering now weighs its colour box
by nearness, and the bloom holds single bright pixels back.

Wrong still: the front of the run-up follows mesh triangles in places; no spray; shallows are noisy.

Whole frame with all of the above, ms (`out/views/day2`, the cleanest run of the day; the character creator was being built and run
by other work on the same card, so these are upper bounds and want measuring again on a free card): 01 trunk 14.8, 02 crown 8.7,
03 forest floor 17.2, 04 edge 15.6, 05 meadow 17.0, 06 cliff 17.3, 07 river 15.7, 08 canopy 16.2, 09 high 23.4, 10 evening 17.0,
11 beach 12.9, 12 open sea 13.0. Against the land-cache run that is about 2 ms more: 0.45 for the caches and the sea, 0.5 in the
ground's depth pass, 0.5 in the ground, the rest unexplained. **Four eye-level views are 0.4 to 0.7 ms over 16.6 again.**

Checks on the move: `tour` 21.7 ms a frame on average with every shadow map redrawn, worst frame 51 ms at 46.8 s (was 86 ms);
`seam` worst brightness step 4.2% at 28 m, colour 1.0%, roughness 5.7%; `popscan` largest jump 1.6 times the usual frame-to-frame
change at 31.3 s. None of these was compared with a run from before the land cache.

**Air.** The sun's light now passes the ozone layer (`sun_trans`, in common.wgsl and params.rs): a low sun loses green and orange,
so the evening sky overhead is blue-violet instead of grey-green.

Not done: land with drainage, one list per tree and a shape per tree, clouds with depth, the split of `Renderer`.

## Budget at 1080p, ms (eye-level views)

| part | before | now (measured) | goal |
|---|---|---|---|
| Trees, meshes | 4.4 to 12.1 | 1.6 to 5.0 | 3.0 |
| Ground | 4.7 to 13.4 (cliff 28) | 3.4 to 9.7 (cliff 18.7) | 5.0 |
| Tree cull + ground depth | 2.5 | 2.5 | 1.5 |
| Grass | to 2.3 | to 2.0 | 1.5 |
| Shadows, light volume, AO, mist | 3.0 | 2.2 | 2.5 with rays |
| Far forest, impostors | 0.1 to 1.9 | 0.1 to 1.6 | 1.0 |
| Rebuild, bloom, post | 0.3 | 0.45 | 0.5 |
| **Whole frame** | **21.6 to 29** | **16.1 to 21** | **16.6** |

Memory: trees 972 MB, ground 566 MB, debris and maps about 300 MB, gathered pictures 33 MB, ray structures (estimate) 80 MB.

## Order of work
1. Depth first for trees. **Done.**
2. Picture gathered over time, 67% scale. **Done.**
3. Forest with a history (5). **Done.**
4. Rays for the sun (3). **Built, switched off: too dear for what it shows.**
5. Ground cache (7). **Done: every eye-level view inside 16.6 ms.**
6. Depth first for impostors, grass, debris.
7. Land (6).
8. One list per tree (4); the point test.
9. Water. **Done (the sea, surf); to be timed.** Air: open.
