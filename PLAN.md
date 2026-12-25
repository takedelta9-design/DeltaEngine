# The plan: from a forest renderer to a game engine

**Since 2026-12-24 the game is something else: a living modern city, `docs/MODERN_CITY_PLAN.md`. What follows is the plan of before; the zombies are out.**

Written 2026-12-18, brought up to date 2026-12-22 with 0.12.0 (the frame times are older, each with its date). `ROADMAP.md` keeps the detailed list for the look of the world (still as of
2026-12-18); this file is the order of work for everything. `CHANGELOG.md` says what each version brought, `ENGINE.md` how it works today,
`docs/LIVING_WORLD.md` what lives in the world and what is still missing from it.

## Where we stand
Three days ago this was a world renderer. Now it is the start of a **zombie survival game**: a world made by a simulation, 50,000 people
with 300 years of history who live in towns you can walk into, 34 kinds of animals that lived through the same years, a body with recorded
movements, bags and an inventory, a pause menu, saves and a map. What it does not have yet is what makes it a game to play: no zombies,
no thirst, nothing to build.

| part | today (0.12.9) | missing |
|---|---|---|
| Speed | 44 ms on the card in the largest town at noon, seen from above at 1080p with rays (35 ms at night; 2026-12-21, before 0.10.0) | steady 60; ground level not measured since 0.7.0 |
| Image | FSR 4.1 by AMD or the built-in rebuild, drawn at the real window size; Textures Full or Half | shimmer not judged since FSR came |
| World | plates, rivers, ice, weather, seasons, surf, 29 trees, 24 small plants, 10 birds and flocks; 262 km wide | caves, overhangs, waterfalls; plants that change through the years |
| Player | a body with recorded movements: walk, run, jump, hop, crouch, get up onto things, stumble, fall as a body and get up, pick up, put down, stow, hand over, fighting stance; camera from above like Project Zomboid, over the shoulder as a switch in Debug | the character creator in the game; a second player |
| Physics | Rapier: trunks, rocks, walls, roofs, bridges; branches that break; ragdolls on hard falls | |
| People | 50,000 with jobs, families, friends, feuds and sicknesses over 300 years; the townspeople near you keep their day and talk | children are only talked about, not shown |
| Animals | 34 kinds through the same 300 years, herds, farms, hunts; 21 small kinds; 10 birds | few lions; what a player can take from them |
| Houses and things | every house and business has rooms, stairs, doors, furniture and 95 kinds of things that suit the room; what you take is saved | far houses are painted boxes, not impostors; shooting and wearing what you find |
| Sound | wind, leaves, rain, surf, rivers, crickets, steps on eight grounds, doors, falls, 10 birds, 16 animals; worked out, not recorded; off to loud in the settings | not judged by ear in the game yet; voices for people, fights, bags and clothes, echo in rooms, forest that muffles, music |
| Game state | autosave every three minutes, F6, Continue and Load on the start screen | |
| Change to the world | branches break, things move | felling, digging, building |
| Interface, input | splash, start screen, pause menu, settings, map of the people (M, controller Back), inventory (Tab), talk panel, Timing page; keyboard, mouse, controller | |
| Tools | the dry run, `prof`, the Timing page, a film director in a separate copy | live reload, an editor in the game |
| Code | 211 files of `.rs` and `.wgsl` in `src`, 99,700 lines; `main.rs` still has 7,444 | `main.rs` split by job |
| Shipping | private repository on GitHub; the 4.5 GB of assets go to partners as zips | an installer; other graphics cards; licence texts (AMD, the recorded movements) |

## Next
Proposed on 2026-12-21, not decided: the order is the user's, and every big piece is talked through before it is built.
0. **Clothes start again** (the user, 2026-12-24): all garments are removed; next comes a clothes design tool of our own, in the engine, for every player.
   Before that: **clothes and soft-body physics reworked** (the user, 2026-12-23, with 0.12.9): built on 2026-12-24, to be judged in the game. What hangs is cloth (`hang.rs`), prints, armholes, scarves and
   shoe tops are sewn properly, flesh gives way to what touches it (`touch.rs`).
   Then, after the user had looked: necklines and collars, about twice the swing in the body and seen through the clothes, hair physics written anew (`comb.wgsl`, `rind.rs`). Not done: clothes that press into flesh, tissue that moves on people farther away
1. **What came since 0.10.0 tried in the game** (up to 0.12.0 and the changes not numbered yet, `CHANGELOG.md`). To judge: how it sounds, and the frame time now that the sun no longer
   throws the caches away (Timing page)
2. **The outbreak**: the next step in the order agreed for 1 to 5 (animals, the camera from above, houses, things, people in them).
   Decided 2026-12-21: the game starts on the first day with the towns still normal; the dead are slow, a few are fast at first; bites only; animals cannot
   catch it. The simulation of it is there (`worldsim/src/people/risen.rs`); bodies, senses and biting in the game are not
3. Wished for and still open, order to be chosen:
   - far buildings into the impostor system, like the trees and plants
   - plants and items through the 300 years, as the animals are (`docs/LIVING_WORLD.md` has the list and its gaps)
   - the character creator in the game: game style, with points to grab (`docs/START_FLOW_PLAN.md`)
   - deeper lives: memory, feelings, houses that are built and owned, about 150 lines of professions, going on while the game is played (`docs/LIVES.md`)
   - the companion app: stories, lives, years and places of a world on the phone are there (`people.html`). Next: the land in 3D with a slider through the years, then new worlds started from the phone and made by the PC
   - a second player with a second view, in split screen
4. Faults known: the town frame (44 ms before 0.10.0), weak hunters, only 256 things of the forest can be moved in one game, children not shown, mirror and lamp glass not see-through

## Rules for every step
1. It lands in the main source, so `start.bat` always opens the latest state. Work that takes longer is done in a copy and goes in at once.
2. It has a "done when" that can be seen or measured. `treeworld prof` and the Timing page measure; stills and videos show.
3. No step may push ground level below its frame budget. A new effect pays for itself or waits.
4. One way to do each thing: one placement rule, one time step, one save format.
5. One agent in the game folder at a time.

## Frame budget (1080p, RX 7700S)
60 fps is 16.6 ms. At ground level, measured with `treeworld prof`, worst of five views (2026-12-18, before people and towns):

| part | at the start | then | goal |
|---|---|---|---|
| Tree meshes | 11.0 | 9.6 | 4.5 |
| Ground | 8.6 | 9.6 | 4.0 |
| Far forest | 4.2 | 1.2 | 1.0 |
| Grass | 4.2 | 1.9 | 1.5 |
| Ambient occlusion | 2.4 | 1.5 | 1.0 |
| Mist and light shafts | 0 | 0.6 | 0.5 |
| Everything else | 5 | 5 | 3.0 |
| Left for characters, effects, interface | | | 1.0 |

The ground became cheaper close up in 0.7.0 and has not been timed since.

In the largest town at noon, seen from above at 17 m, 17 people about (2026-12-21, graphics card only, ms):

| part | noon | night |
|---|---|---|
| Grass cells and cull | 9.2 | 4.7 |
| Close range shadows | 7.2 | 4.2 |
| Rebuild over time (FSR 4) | 7.1 | 7.7 |
| Player and people | 5.9 | 4.3 |
| Ground | 4.3 | 4.3 |
| Caches and sea | 3.2 | 3.3 |
| Whole frame | 44 | 35 |

---

## Milestone 1: a fast, steady frame  <- still open, the town is far over budget
- [x] GPU profiler (`treeworld prof`): time per part in six views, and how even the frames are on the move
- [x] The CPU prepares the next frame while the GPU draws this one
- [x] Far forest passes skip pixels hidden by nearer things; hill and cloud light from one shared map; occlusion at half resolution
- [x] A third, thinner tree mesh from 85 m (51k, 8k, 3.9k triangles)
- [x] Drawn at a lower size and rebuilt to the window: FSR 4.1, or the built-in rebuild (F10)
- [x] Frame times on screen while playing (Timing page)
- [ ] Tree meshes: a step between 51k and 8k triangles, and parts of a tree culled on their own
- [ ] Ground: the choice of materials stored in a map that follows the camera instead of worked out per pixel
- [ ] Streaming in small portions: worst frame on the move was 31-39 ms
- [ ] Grass and close shadows from above: they cost the most in towns. Less work for both since 0.10.1, and the caches rest since 0.10.0
      (the table above is from before); to be measured with Timing, "Write to a file", then the next largest part
- [ ] `main.rs` split: gpu, world, shadows, ground, trees, sky, post, app

**Done when** every ground-level view in `prof` is at 16.6 ms or less, a town from above too, and no frame on the move takes over 20 ms.

## Milestone 2: the heart of a game  <- mostly there
- [ ] Fixed time step (60 per second) with smooth drawing in between; the same input gives the same result
- [x] A pause (the pause menu)
- [x] Entities: people, animals, loose things and the things in houses. Trees and stones stay on the GPU and become things when touched
- [x] Physics with Rapier on land, trunks, rocks, logs, walls and bridges
- [x] Walking body: steps, slopes, jump, crouch, climb, wading; falls as a body and gets up
- [x] Camera that follows: from above like Project Zomboid, over the shoulder as a switch in Debug
- [x] Keyboard, mouse and controller
- [x] Save and load: the seed and what differs from the made world

**Done when** you can walk from the shore to a hilltop with a controller, bump into trunks, climb over logs, swim, save, quit and continue.

## Milestone 3: it sounds and moves
- [x] Sound engine (`sound.rs`): sources with a place, wind and leaves, steps by ground material, water, birds and animals by hour
- [ ] Sound: the gusts of the trees and of the wind are the same ones; muffling by forest; echo in rooms
- [x] Skinned characters: recorded movements blended, feet on the ground, hair and clothes; near ones in full, far ones as meshes and pictures
- [x] A player character, and animals that walk, graze, flee and hunt (34 kinds and 10 birds)
- [ ] Particles: dust, leaves falling, insects in sun beams (splashes and surf foam exist)
- [ ] Grass and ferns bend around bodies; footprints in soft ground

**Done when** a 60-second video of walking past deer needs no excuse for sound or movement.

## Milestone 4: a world with weather
- [ ] Full day and night: moon, stars, dusk colours; exposure that follows the eye (a day of sixty minutes with the sun is there)
- [x] Mist and light shafts (`src/mist.wgsl`)
- [ ] Volumetric clouds
- [ ] Rain, storm, snow: wet ground, puddles, ripples, swaying crowns, snow that settles
- [x] Water: rivers above sea level with flow and foam, lakes, reflections of land and trees
- [x] Water: surf that rises and breaks, the view under water
- [ ] Waterfalls
- [x] Cliffs with ledges and real depth in the rock up close
- [ ] Overhangs; caves
- [x] Seasons from the climate model

**Done when** the same spot filmed in eight kinds of light and weather looks like eight photographs.

## Milestone 5: the game itself  <- the outbreak comes here
- [x] Ways: people along streets, through doors and up stairs; animals in herds, with senses and hunger
- [x] Places with a purpose: towns, houses, shops, farms and works from 300 years of history
- [x] Interface: start screen, pause menu, map, inventory, talk, settings
- [x] The outbreak in the simulation: how it spreads from town to town, how they fall or hold (`risen.rs`, not in the game yet)
- [ ] The outbreak in the game: zombies that walk, see, hear, grab and bite
- [x] Hunger, and eating what you find (`hunger.rs`)
- [ ] Needs: thirst, sleep, wounds; shooting and wearing what you find
- [ ] Touching the world: felling, gathering, digging or building, kept in the save (branches that break are there)
- [ ] The main loop of play, tested with people early and often

**Done when** someone who has never seen it plays for 30 minutes by choice.

## Milestone 6: tools
- [ ] Live reload of shaders and assets
- [ ] Editor inside the running game: place, move, paint, undo
- [ ] Asset import in one command (there are scripts per kind: `tools/things.py`, `worldsim/gen_kinds.py`)
- [x] Profiler graph on screen (Timing page)
- [ ] Recording and playback of a session to repeat a bug

**Done when** a new rock or tree species goes from download to the world without touching code.

## Milestone 7: ready for others
- [ ] Packed assets, install size under 5 GB (for partners now: zips over Google Drive)
- [ ] Quality levels from a handheld to a large graphics card; tested on NVIDIA and Intel as well as AMD (Textures Half and the built-in
      rebuild are a first step)
- [ ] Recovery when the graphics driver resets (a start that broke off is offered without ray tracing); crash reports the player chooses to send
- [ ] Text in several languages, subtitles, key settings, colour-blind modes
- [ ] A second player in split screen (decided); playing over the internet not decided
- [ ] Licence texts: AMD's for FSR, the recorded movements; Epic's two lines for the people, and a licence for players

**Done when** it installs and runs on a machine that has never seen this code.

---

## Decisions that shape the rest
1. **What kind of game?** Survival and crafting (2026-12-18), with zombies: an outbreak in a world whose people have lived 300 years.
2. **First or third person?** Seen from above like Project Zomboid for now (2026-12-20). Over the shoulder stays as a switch in Debug and
   comes back later.
3. **Alone or together?** A second player with a second view, in split screen on one machine. Over the internet is open.
4. **Which machine is the floor?** This one, the RX 7700S with 8 GB, at 1080p. Textures Half is for cards with less memory.
5. **The world's history** is worked out when the world is made, up to 30 minutes for a new one. It goes on while the game is played (2026-12-22; the plan is `docs/LIVES.md`; of it jobs, memory, feelings and causes are built, for the 300 years before the game only).

Open, for the user: oil or coal; what a player can take from animals and plants, and which skill that needs.

## Risks
- **Graphics memory.** 8 GB is the limit. The game takes 6.3 GB with Textures Full and 4.4 GB with Half; another program on the card
  (a music model holds 3.7 GB) leaves too little for Full.
- **Frame time in towns.** People, houses, grass and shadows together are far over budget from above.
- **Sound** is all worked out from noise and tones. If it does not convince, single voices can be replaced by recordings with a free licence.
- **Characters.** The people come from Humanoit, whose data is Epic's (CREDITS.md says what that asks for: two lines in the credits, a licence for
  players), and the recorded movements have no licence file; both must be in order before anything is shown to others.
- **Breadth.** Much was started in a few days. Each piece wants finishing before the next big one.
