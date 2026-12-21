# Overhaul the world renderer of treeworld

You are taking over the world rendering of a real-time forest engine in Rust and wgpu 30: `D:\Dev\test\treeworld`, with its tree
generator in `D:\Dev\test\treegen`. It draws an endless procedural forest with no loading, from a blade of grass at your feet to the horizon.

**Your job: discover better technology for every part of it, invent what does not exist yet, and rebuild the world with it.** How trees
are grown, how they are drawn, how the land is made, ground, grass, water, sky, light, shadows, image. Nothing in the current design is
sacred. Keep a part only when you have looked at the alternatives and it wins.

The goal is a forest that people take for film footage, running at 60 fps on one mid-range graphics card. I want techniques that are
groundbreaking, not a list of effects every engine already has.

## Why I want this

I have been improving this piece by piece, and each piece was fitted around the ones before it. The result is good but it is a stack of
separate systems: meshes, light meshes, thin meshes, impostors, a canopy march, a second far march, three shadow systems, a light volume
on a small grid. Each hand-over between them is a place where something can pop, shift or change brightness, and each costs time. I think
the next leap comes from fewer, stronger ideas, not more patches. Prove me right or show me a better way.

Afterwards it becomes a survival and crafting game: trees will be felled, ground dug, things built. Don't build gameplay now, but
don't choose anything that makes a changeable world impossible.

## The biggest unused opportunity

The engine was designed on the belief that it could not count on modern GPU features (`PLAN.md`, "Risks"). For this machine that is wrong.
`init_gpu` in `src/main.rs` asks for almost nothing and passes `ExperimentalFeatures::disabled()`.

The RX 7700S (RDNA 3, 8 GB, AMD driver 26.12.1, Vulkan 1.4) reports all of these, checked with `vulkaninfo`, and wgpu 30 has a feature for each:

| hardware | wgpu 30 feature |
|---|---|
| Ray queries | `EXPERIMENTAL_RAY_QUERY` |
| Ray tracing pipelines | `EXPERIMENTAL_RAY_TRACING_PIPELINES` |
| Mesh shaders | `EXPERIMENTAL_MESH_SHADER` |
| 64-bit atomics on buffers and textures | `SHADER_INT64_ATOMIC_MIN_MAX`, `TEXTURE_INT64_ATOMIC` |

wgpu also has subgroups, 16-bit floats, binding arrays, barycentrics, conservative rasterization and indirect draws with a GPU count.
Nobody has tried any of these inside this engine yet. Start by asking the adapter what it really offers, and prove each one you want with
a tiny test on this card: compile, correct picture, time. "Experimental" in wgpu can mean missing pieces or driver crashes.

You may target this class of card. You do not need a fallback for older ones.

## What exists today

Read `ENGINE.md` first (how it works, and traps already found), then `PLAN.md` and `ROADMAP.md`. `treegen/TREES.md` and
`treegen/IMPOSTORS.md` explain the trees, though they describe an older output (`world2`; the live one is `world4`). `docs/VOXEL_PLAN.md` is
history. Where a document and the code disagree, the code is right.

| part | how it is done now | where |
|---|---|---|
| Growing trees | Recursive parametric stems (Weber-Penn style) inside a crown envelope, on the CPU, offline. 9 species, **only 16 finished trees** for the whole world | `treegen/src/species.rs` |
| Leaves | Flat cards with a photographed sprig; the crown has no real single leaves | `species.rs`, `mesh.wgsl` |
| Drawing trees | Full mesh (2,500 to 119,000 triangles) to 34 m, light mesh to 96 m, thin mesh to 180 m, then octahedral impostors of 12 x 12 views at 192 px, then a canopy height march from 2.7 to 5 km, then an infinite march. Each hand-over is dithered | `main.rs`, `cull.wgsl`, `tree.wgsl`, `far.wgsl`, `finf.wgsl` |
| Placement | One random tree per 6 m cell, chosen by noise, climate, slope and height. Trees do not know their neighbours | `cell_tree` in `common.wgsl` |
| Land | Layered noise with ledges, cut by lakes and rivers. No erosion, no overhangs, no caves. Rivers can run uphill | `common.wgsl`, mirrored in `main.rs` |
| Ground | 45 scanned materials, hex tiling, relief marched through four baked height maps around the camera | `ground.wgsl`, `relief.wgsl` |
| Grass | Blades in 7 nested grids plus a haze that holds exactly what is not drawn, to the horizon | `sward.wgsl`, `grass*.wgsl` |
| Debris and plants | 45 scanned meshes, GPU culling, impostors | `props*.wgsl`, `props.rs` |
| Light | 3 cached sun cascades, close range maps, a 96 x 16 x 96 bounce light volume reaching 165 m, screen-space occlusion | `shadow.wgsl`, `near.rs`, `gi.wgsl`, `ssao.wgsl` |
| Air | Analytic sky and haze, a flat cloud layer, half-resolution marched mist | `common.wgsl`, `mist.wgsl` |
| Image | 4x MSAA at 80% scale with a sharpening rebuild, bloom, AgX. Nothing is reused from earlier frames | `post.wgsl`, `present.wgsl` |

Last recorded speed at 1080p: 20 to 25 ms a frame at eye level (40 to 49 fps), worst frame on the move 31 to 39 ms. In the worst views tree
meshes cost about 9.6 ms, ground 9.6, grass 1.9, occlusion 1.5, far forest 1.2. Trees cost triangles, not pixels. Those numbers are from
before some later changes, so measure again before you rely on them.

## How to go about it

### 1. See it with your own eyes
Measure with `treeworld prof` and `treeworld bench`. Choose about ten fixed views that cover the hard cases: a trunk at arm's length, looking up
into a crown against the sun, forest floor, forest edge, meadow at eye level, a cliff, a river bank, low over the canopy, very high up, low
evening sun. Keep those views for the whole project as the before and after. Then write down honestly, per view, what gives it away as
computer graphics. That list decides what matters most.

### 2. Discover
Research widely, and read the actual papers, talks and source code rather than summaries. Look at recent SIGGRAPH, HPG, EGSR, I3D, JCGT and GDC
work, and at shipped engines. Look outside graphics too: forestry growth models, plant biology, hydrology, geology, remote sensing and
lidar data of real forests, neural and point-based rendering.

These questions should get you started. They are not the limits, and I have not checked the answers:

- **Growing trees.** What if a tree grew from competition for light and space, so that a forest shapes its own trees, with every tree
  different, aged, scarred and leaning for a reason? Could the GPU grow them from a seed on demand, so 16 trees become millions without
  filling 8 GB? What does it take for branch joints, bark, twigs and single leaves to survive a look from 20 cm?
- **Drawing trees.** Can one representation cover 20 cm to 20 km without any hand-over: clusters with continuous detail, a software rasterizer
  for tiny triangles, voxels or points that become statistically right with distance, splats, or something new? Foliage breaks most mesh
  simplifiers because it is thin and separate, so whatever you choose has to keep the amount of leaf, its light and its gaps constant.
- **The forest.** Real woods have succession, gaps where trees fell, seedlings, deadwood, undergrowth that follows light and water. Can that come
  from simulation or solved rules while any place can still be worked out alone, with no border, in an endless world?
- **The land.** Believable erosion, drainage that always runs downhill, rock layers, overhangs and caves, still endless and still the same from
  every direction you arrive. This is a hard problem; hierarchical or analytic approaches may be the way in.
- **Ground.** Where is real geometry better than marched relief now? Can materials, litter, soil, roots and moss be one surface with causes?
- **Light.** With ray queries: sun shadows, sky light and bounce that work at every distance, light through leaves, and many leaf layers
  that swallow and scatter light correctly. Alpha-tested foliage is the classic way to make ray tracing slow. What do we trace against instead?
- **Air and water.** Real volumetric clouds that shade the land, light shafts, haze that agrees with the sky; water that flows, falls and wets things.
- **Image.** Reuse over time with proper motion for wind, grass and leaves. Thin leaves are the worst case for it, so test there first.

For each area keep a short record: what you found, with links; what it costs here; what could break it in *this* world (endless, dense foliage,
wind, 8 GB, wgpu); and your choice with the reason. Say plainly what is proven, what is your estimate, and what is your own idea.

### 3. Invent, with small experiments
Pick the ideas with the biggest effect on the list from step 1, and try the riskiest question of each in the smallest test that can fail.
A failed test in an hour beats a failed system in a week. Where two ideas compete, build both small and compare picture and milliseconds.
I expect at least one technique here that we cannot point to in any existing engine. Say honestly what it builds on; do not call
something new without having searched for it.

### 4. Design one system
Write `docs/OVERHAUL.md`: the new architecture, what replaces each row of the table above, what is deleted, the frame budget in ms and the
memory budget in MB per part, and the order of work. It should end with clearly fewer systems than today. Send me a short version, then
start building; don't wait for my approval.

### 5. Rebuild it
Work in steps that each show in the picture. Build the new way beside the old one, behind a switch, compare them in the fixed views, and
delete the old one when the new one wins. Split `main.rs` (3,500 lines) as you go into parts with one job each. Keep going through the whole
design, not only the first step. If evidence shows the design is wrong, change it and say why.

## What must hold

- **60 fps** at 1080p on this card in all eye-level views: 16.6 ms, no frame over 20 ms while moving. Quality comes first while an
  experiment is an experiment, but a part is not finished until it fits its budget.
- **8 GB of graphics memory** in total, with room left for characters and a game. Trees use about 1 GB and ground about 0.6 GB now.
- **No visible seams.** No rings that follow the camera, no popping, no brightness step, no shadow that shifts when a tree changes detail. I notice
  every one of them. Check on the move, not only in stills: `popscan`, `dolly`, `seam` and the `tour` video exist for this.
- **Endless, streamed, free camera**, from the forest floor to very high up, with a far view that really reaches the horizon.
- **Rust and wgpu, our own code.** No Unreal or other engine. Patching wgpu or using Vulkan underneath it is allowed if you show what it buys.
- **Colours and textures look natural.** Rock must not show through grass, textures must not repeat visibly, edges must not look flat.
- **Data that may be shipped**: CC0, or a licence as free as MIT or Apache. Note source and licence. Research code under GPL can be read, not copied.

## Traps already paid for

- A fragment shader that writes a computed `sample_mask` crashes AMD's shader compiler.
- `finf.wgsl` with the bounce light lookup compiled in hangs the GPU; large marches without a pyramid to skip empty space do too.
- `terrain_h` exists on both CPU and GPU and they must stay identical. It is only good to about 2 cm, and far from the origin 32-bit floats run out.
- Stills redraw every shadow map, the live window reuses them. A bug hid behind that once. Check the live window too.
- The PC clock can jump backwards and cargo then skips a rebuild: `touch src/main.rs` before building.

## Working on this machine

- `start.bat` builds the current source and opens it, and I use it at any time. **Keep the source building and running after every step.** If
  an engine window is open that you did not start, leave it open and build with `CARGO_TARGET_DIR=target/check` instead.
- This is not a git repository. Copy `src` and `treegen/src` to a dated folder in `backup/` before you start and before each large change.
- The character creator shares the exe (`creator.rs`, `human.rs`, `human.wgsl`, `studio.rs`, `strands.*`, `scatter.wgsl`, `refine.wgsl`,
  `assets/humans`). It is separate, unfinished work. Keep it compiling, change nothing else in it, and don't render or open pictures of the characters.
- Put downloads in their own folder under `D:\Dev\test`. Ask me before spending money or deleting anything you did not make.
- Measure with nothing else running on the graphics card.
- Keep testing light: build, look, measure. No test suites.

## Keeping me in the loop

After every step that changes the picture, send me the picture: before and after from the same view, with the frame time of each. Send
a video when movement matters. Look at every picture yourself first and tell me what is still wrong with it. Write plainly and briefly.

Decide the technical questions yourself. Ask only when it is about money, deleting my things, or what kind of game this should be.
Keep `ENGINE.md` true as parts are replaced, so the next person can start from it.

**You are done when** every row of the table has been replaced or has earned its place with evidence, all the fixed views hold their budget,
and a one-minute flight from the forest floor up to the clouds and back shows no seam. If something could not be reached, say so and show how
close it came.

Begin with step 1.
