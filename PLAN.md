# The plan: from a forest renderer to a game engine

Written 2026-12-18. `ROADMAP.md` keeps the detailed list for the look of the world; this file is the order of work for everything.
`ENGINE.md` says how the engine works today.

## Where we stand
What exists is a strong **world renderer**: an endless streamed forest, trees from scans, relief ground, debris, bounce light, soft close
shadows, grass, wind, culling on the GPU, a parameter panel. What does not exist is nearly everything that makes a renderer a **game
engine**. A big studio spends hundreds of people and years on that whole list. The way for us to reach that level is one kind of game, one
world, one target machine, and each part done properly before the next.

| part | today | missing |
|---|---|---|
| Speed | 40-49 fps at ground level, 1080p (mist and the new soil cost 4-6) | steady 60 |
| Image | 4x MSAA, 80% render scale | temporal anti-aliasing and upscaling; shimmer on leaves and grass |
| World | terrain, climate, trees, sea, lakes, rivers at every height, ledged cliffs | overhangs, waterfalls, weather, seasons, day cycle, caves |
| Player | a free camera | body, walking, jumping, climbing, swimming, camera that follows |
| Physics | the camera stays 2 m above the land | collision with trunks, rocks and logs; loose objects; water |
| Characters, animals | character creator as its own scene (`creator.bat`, ENGINE.md "People"): morphs, parts, soft tissue; nobody in the world yet | skinned meshes, animation blending, foot placement |
| Sound | none | wind, leaves, birds, steps per material, music, echo |
| Game state | none | fixed time step, entities, events, save and load |
| AI | none | path finding, senses, herds, behaviours |
| Change to the world | none | felling trees, digging, building; stored on top of the generated land |
| Interface, input | sliders, mouse and keyboard | menus, HUD, gamepad, key settings |
| Tools | slider panel, stills, videos, profiler | placing things by hand, live reload of shaders and assets |
| Code | `main.rs` has over 3000 lines | modules with one job each |
| Shipping | needs 1.7 GB of loose files beside it | one packed folder, quality settings, crash reports, other graphics cards |

## Rules for every step
1. It lands in the main source, so `start.bat` always opens the latest state.
2. It has a "done when" that can be seen or measured. `treeworld prof` measures; stills and videos show.
3. No step may push ground level below its frame budget. A new effect pays for itself or waits.
4. One way to do each thing: one placement rule, one time step, one save format.

## Frame budget (1080p, RX 7700S)
60 fps is 16.6 ms. Measured with `treeworld prof`, worst of five ground-level views:

| part | at the start | now | goal |
|---|---|---|---|
| Tree meshes | 11.0 | 9.6 | 4.5 |
| Ground | 8.6 | 9.6 | 4.0 |
| Far forest | 4.2 | 1.2 | 1.0 |
| Grass | 4.2 | 1.9 | 1.5 |
| Ambient occlusion | 2.4 | 1.5 | 1.0 |
| Mist and light shafts | 0 | 0.6 | 0.5 |
| Everything else | 5 | 5 | 3.0 |
| Left for characters, effects, interface | | | 1.0 |

Parts peak in different views, so the columns do not add up to one frame. Whole frames, as the window runs them: 23-32 ms at the start
(31-43 fps), 20-25 ms now (40-49 fps).

---

## Milestone 1: a fast, steady frame  <- we are here
- [x] GPU profiler (`treeworld prof`): time per part in six views, and how even the frames are on the move
- [x] The CPU prepares the next frame while the GPU draws this one
- [x] Far forest passes skip pixels hidden by nearer things; hill and cloud light from one shared map; occlusion at half resolution
- [x] A third, thinner tree mesh from 85 m (51k, 8k, 3.9k triangles)
- [ ] Temporal anti-aliasing with motion vectors (camera, wind, grass), then 67% render scale with rebuild to full size. Biggest single
      win: ground, leaves and occlusion all scale with pixels
- [ ] Tree meshes: a step between 51k and 8k triangles, and parts of a tree culled on their own. At a quarter of the pixels they still
      cost three quarters as much, so the triangles are what costs, not the shading
- [ ] Ground: the choice of materials stored in a map that follows the camera instead of worked out per pixel
- [ ] Streaming in small portions: worst frame on the move is 31-39 ms now
- [ ] `main.rs` split: gpu, world, shadows, ground, trees, sky, post, app. A list of passes that each say what they read and write

**Done when** every ground-level view in `prof` is at 16.6 ms or less and no frame on the move takes over 20 ms.

## Milestone 2: the heart of a game
- [ ] Fixed time step (60 per second) with smooth drawing in between; a pause; the same input gives the same result
- [ ] Entities: people, animals, loose things, with one simple store. Trees and stones stay on the GPU and become entities when touched
- [ ] Physics: a tested library (Rapier is the first candidate) on land tiles, trunks, rocks and logs near each body
- [ ] Walking body: steps, slopes, jump, crouch, swim; first- and third-person camera that does not pass through things
- [ ] Input map for keyboard, mouse and gamepad
- [ ] Save and load: the seed, the sliders, and only what differs from the generated world

**Done when** you can walk from the shore to a hilltop with a gamepad, bump into trunks, climb over logs, swim, save, quit and continue.

## Milestone 3: it sounds and moves
- [ ] Sound engine: 3D sources, wind and leaves driven by the same gusts as the trees, steps by ground material, water, birds by hour and
      biome, muffling by forest
- [ ] Skinned characters from glTF: blending, feet on the ground, look-at, thousands of bones on the GPU
- [ ] A player character, and a first animal (deer) with walk, graze, flee
- [ ] Particles: dust, leaves falling, splashes, insects in sun beams
- [ ] Grass and ferns bend around bodies; footprints in soft ground

**Done when** a 60-second video of walking past deer needs no excuse for sound or movement.

## Milestone 4: a world with weather
- [ ] Full day and night: moon, stars, dusk colours; exposure that follows the eye
- [x] Mist and light shafts (`src/mist.wgsl`)
- [ ] Volumetric clouds
- [ ] Rain, storm, snow: wet ground, puddles, ripples, swaying crowns, snow that settles
- [x] Water: rivers above sea level with flow and foam, lakes, reflections of land and trees
- [ ] Water: waterfalls, shore waves, view under water
- [x] Cliffs with ledges and real depth in the rock up close
- [ ] Overhangs; caves
- [ ] Seasons from the climate model already in place

**Done when** the same spot filmed in eight kinds of light and weather looks like eight photographs.

## Milestone 5: the game itself
Depends on the kind of game (see below). In every case:
- [ ] Path finding on land tiles, around trunks and water; animals with senses, herds and needs
- [ ] Touching the world: felling, gathering, digging or building, kept in the save
- [ ] Places with a purpose: ruins, camps, landmarks, placed by rule and by hand
- [ ] Interface: HUD, menus, map, settings
- [ ] The main loop of play, tested with people early and often

**Done when** someone who has never seen it plays for 30 minutes by choice.

## Milestone 6: tools
- [ ] Live reload of shaders and assets, started early because it speeds up everything else
- [ ] Editor inside the running game: place, move, paint, undo
- [ ] Asset import: any glTF or texture set to packed, compressed files with levels of detail, in one command
- [ ] Profiler graph on screen; recording and playback of a session to repeat a bug

**Done when** a new rock or tree species goes from download to the world without touching code.

## Milestone 7: ready for others
- [ ] Packed assets, loading in the background, install size under 5 GB
- [ ] Quality levels from a handheld to a large graphics card; tested on NVIDIA and Intel as well as AMD
- [ ] Recovery when the graphics driver resets; crash reports that the player chooses to send
- [ ] Text in several languages, subtitles, key settings, colour-blind modes
- [ ] Co-op play, if the game wants it. This must be decided before Milestone 2 ends: it shapes the time step and the save

**Done when** it installs and runs on a machine that has never seen this code.

---

## Decisions that shape the rest
1. **What kind of game?** Decided 2026-12-18: **survival and crafting**. Work goes on with the world and its looks first: the open parts of
   Milestone 1 and Milestone 4 come before Milestones 2, 3 and 5.
2. **First or third person?** Third person needs a hero of film quality, which is the most expensive single asset. First person needs hands.
3. **Alone or together?** Co-op has to be known before entities and saves are built.
4. **Which machine is the floor?** The budget above assumes this one, the RX 7700S at 1080p.

## Risks
- **Characters.** Scanned CC0 forests are easy to find; believable people and animations are not. Expect to buy or record them.
- **Graphics memory.** 8 GB is the limit here. Trees alone take about 1 GB and the ground 0.6 GB.
- **wgpu** has no mesh shaders or hardware ray tracing that we can count on everywhere. The plan needs neither.
- **Breadth.** The fastest way to fail is to start all seven milestones. One at a time.
