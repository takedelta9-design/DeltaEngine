# DELTAENGINE engine notes

The engine and the game DELTAENGINE, in Rust + wgpu (Vulkan); the folder, the package and the program are still called `treeworld`. A made world
262 km wide that closes on itself (see "The made world"), streamed around the camera; trees from the library of species in `library/trees` (`grove.rs`).
Where it is going: `PLAN.md` (everything), `ROADMAP.md` (the look of the world). Earlier sources: `backup/`. Older design notes: `docs/`.

## Run
`start.bat` builds the current source and opens the game, `target/release/treeworld.exe`. `creator.bat` builds the character creator as a program of its own,
`target/release/treeworld-studio.exe` (feature `studio`), so that it can be rebuilt while the game runs.

    treeworld fly --w 1600 --h 900        interactive (see Controls)
    treeworld still 16                    one frame at story time t  -> out/still.rgba (1920x1080 RGBA)
    treeworld shots [sheet]               ground-level camera moves to out/shots.mp4 (tools/dev/ground_video.sh)
    treeworld bench                       frame cost for six views
    treeworld prof                        GPU time of every part of a frame in six views, and how even frames are on the move

Environment:
- `SPOT="lo,hi,nth,slope"` moves a still's camera to the nth place whose ground height is between lo and hi
- `CAM="x,y,z,fx,fy,fz"` camera for `still`; `CAM_AGL=1` makes y a height above the ground
- `P="name=value,name=value"` overrides parameters (after `params.txt`)
- `PANEL=1` draws the parameter panel over a still
- `MAXD=1500000` view distance (the land ends at `SEE` in finf.wgsl, 128 km), `INF=0` far march off, `FAR_DEBUG=1` far-field tints
- `ATLAS_DIR` a ready tree set instead of the one `grove.rs` puts together in `out/grove_*`, `MAT_DIR` ground materials (default `assets/mat`)

`NO_PROPS=1` draws without debris; `NO_PIMP=1` without its impostors; `PIMP_FROM=metres` impostors from there on, to compare them with the meshes; `PROPS_DIR` debris assets (default `assets/props`).

Folders that must exist (not in the repository, see README.md): `assets/` and `library/`. The trees come from `library/trees`; the ground materials are in
`assets/mat` (`python tools/fetch_materials.py` downloads the CC0 scans once, `python tools/bake_materials.py` packs them; the list of scans and authors
is `assets/materials.json`).

## Controls
Seen from above (`above.rs`): she faces, reaches and aims where the pointer or the right stick points, the wheel zooms. Debug has the view over the shoulder.
On foot: WASD, Shift run, X walk or jog, Space jump / leap over / get up onto, H hop, C crouch. **E** talk, open, take, drag, hold on, let go; **G** put down; **F** into the other
hand; **Tab** or I inventory; **M** map of the world and its people; V look through the bag; left mouse shove; right mouse fighting stance and strafing, with the left one a blow. J emote, K fall, N be shoved, U be knocked down, T ragdoll,
B mannequin, R reset, F3 what is being played. Controller: A jump, B crouch, X use (held: put down), Y other hand, LT stance, RT shove, LB strafe, L3 run, cross left inventory, Back the map,
cross down look through the bag, Menu the pause. P and O: people.
In a vehicle: WASD, Space handbrake, H horn, F lamps, C from the seat or from behind, E off.
One key does one thing: every one goes through `Table::press` (seat.rs), also from the pad and the menu, and returns in words what came of it (shown by F3).
F4 walks or flies. Flying: WASD + mouse, Shift fast, Space / Ctrl up / down. Arrow keys: height and direction of the sun.
**Esc** pauses (`pause.rs`): nobody is stepped, `App::clock` stands, the picture alone goes on. Settings are the ones of the start screen (`front::OPTIONS`); the list of controls is `pause::CONTROLS`.
**Debug** in it, or **F1**, opens the panel with every parameter (`ui_proto.rs`); the world goes on behind that one. Drag a slider, right-click to reset it, wheel to scroll, click a group title to fold it.
F5 saves `params.txt`, F9 loads it, F8 restores defaults. Orange sliders ("World") regenerate trees and maps when released.

## Parameters
One table, `PARAMS` in `src/params.rs`. Each entry becomes a slider, a line in `params.txt`, and a WGSL constant `P_NAME`
read with `pv(P_NAME)` (the values travel in the `p` array of the frame uniform). To add one: add a line to the table, use
`pv(P_NEW)` in a shader. Entries made with `w(...)` change the shape of the world and trigger regeneration.

Groups: sun and sky, atmosphere (air, haze, fog), clouds, camera (exposure, contrast, saturation, warmth, vignette, bloom, fov),
trees (leaf hue / saturation / brightness / glow, AO, colour variation), shadows, ground and water (waves, clarity, dryness,
wetness, grass colour / height / density, ground detail, texture scale, snow line), world (sea level, mountains, hills,
forest cover, tree line, rivers, temperature, moisture).

## Frame
1. `gen` (gen.wgsl): trees for the 18.4 km window around the camera, a torus of 6 m cells; only cells that changed are rewritten.
2. `count / prefix / scatter` (cull.wgsl): cull and depth-sort the trees into one indirect draw; the nearest go to per-variant mesh lists.
   Only the block of cells within drawing distance is looked at (`cull_slot`), 0.8 of 9.4 million.
3. Shadows (scull.wgsl, shadow.wgsl): 3 sun cascades, cached. The caster is the sun-facing impostor, with its depth taken from
   the baked depth of the sun-facing frame, so a tree's shadow is the same whichever LOD the camera sees.
4. Main pass, linear HDR (Rgba16Float, 4x MSAA, 67% of the display's size, shifted by a part of a pixel each frame): sky, close-up tree
   meshes (depth and coverage first with `fs_mesh_depth`, then light only where the depth is their own: leaves overlap many times and
   lighting every layer was the largest cost of a tree), impostors, grass, the ground,
   far canopy march (far.wgsl),
   infinite march (finf.wgsl: terrain and forest beyond the window, per pixel, through a 7-level clipmap), cloud layer. The terrain mesh is first drawn to depth only; `fs_terrain` then shades each visible ground pixel once
   from that depth, in 8x8 tiles placed at the nearest ground depth inside them. Ambient occlusion (ssao.wgsl) follows from the depth buffer.
5. `taa.rs`, `taa.wgsl`: the picture is rebuilt at the display's size from this frame and what the frames before gathered, found again
   through depth and the camera before. `TAA=0` gives the old path (80%, sharpening rebuild in post.wgsl). `still` draws 24 frames first
   so its picture is what the window shows after a moment.
6. Bloom (6 mips, blur.wgsl), then post.wgsl: exposure, white balance, AgX tone curve, contrast, saturation, vignette, dither.

## Views (2026-12-24; `view.rs`)
- `Renderer` is the world: what is loaded, and what is written anew for every picture. `View` (the picture's size, targets and the picture before) and in it `Here` (what is kept round one eye:
  land, relief and grass caches, surf, debris, shadows, light volumes) are what an eye has for itself. The rule: what one picture leaves behind for the next one of the same eye goes there, all else not.
- `self.depth`, `self.near` and so on are read through `Deref`: they are those of the view that is being drawn.
- `python3 tools/dev/standin.py <folder> <world>` makes a folder in which the whole game can be drawn by the software driver without the files that are not in the repository. The pictures are plain, but
  two builds of the program can be compared in it (`treeworld looks <list>`, `treeworld still`). One and the same build differs from run to run (up to 3 % of the pixels, a little), so take several runs of each and compare the
  pairs. The driver as Mesa delivers it stops at its limit of 128 MB for a buffer; the head of `standin.py` says what it takes.

## Two views in one picture (2026-12-24; `view.rs`, `Renderer::split`, `Renderer::frame_two`)
- Both halves are whole pictures of half the size, drawn one after the other: the first is handed to the card before the second one is written. So whatever is written anew for every picture (`g`, the lists of
  what is to be drawn, cascades of the lamps, people) is there once and shared. Only what a picture leaves for the next one of the same eye exists twice: the targets, the history of TAA, FSR and the rays,
  exposure, and all of `Here`.
- `Set` makes the second one. `Swap` knows for every texture and buffer of the first eye the one of the second, and the bind groups are made again from their descriptions with those (`Bound`). A new cache that
  is one eye's own needs a line in `Here::other` or `View::half` (`twin`), and nothing else. What was forgotten shows in the test below.
- To draw something new, ask what it keeps from one picture to the next:
  - Nothing (its lists are written anew each time): draw it as if there were one eye. It shows in both halves by itself.
  - Something seen from the eye (a cache round the camera, a history): make its texture or buffer with `Own` (`own_texture` with `Kind::Land` or `Kind::Past`, `own_buffer`), its bind groups with `Bound::new` in
    place of `create_bind_group`, and give it a line in `Here` or `View` and in its `twin`. Plain Rust fields that remember the eye stand there too, or in an array read with `[view::place()]`.
  - Something of the world that moves on (a simulation, a clock): only when `view::place() == 0`, or it goes twice as fast with two.
  - What is loaded round the player asks `view::eyes(at)` for all places that somebody looks from, not only for the camera's.
- Done once for both (`view::place() == 0` begins a moment, `view::last()` ends it): weather, wind, birds, animals, skinning, hair, clothes, the pictures of far people, the sea's waves, what is loaded.
- Trees and the maps of the far land (`Forest`) are shared while both are within 7.1 km: the window lies in the middle between them. Farther apart the second one gets a window of its own.
- `world::org` is one place for both, in the middle. A float is exact to 2 mm at 18 km from it and to 8 mm at 65 km: that is the limit for how far apart two may be.
- Checked by `view::tests::two_halves_are_two_pictures` (a real picture, here with the software driver): the same camera twice gives the same halves, each half is the picture that eye has alone at that size,
  also when the other one looks at something else. To the byte it is not: the order in which cells are noted down differs from run to run of one and the same program.
- Memory of the card, in MB. Only the first line was seen on a card (RX 7700S with 8.6 GB, at 1080p and before there were streets). The rest is counted from the list of what is laid out
  (`view::tests::what_a_second_eye_takes` prints it by name) and **the sums are calculated, not measured on a real card**.

  | | Textures Full | Textures Half |
  |---|---|---|
  | One player, as seen | 6280 | 4430 |
  | 2560 x 1440 in place of 1080p (33 bytes for each pixel) | 53 | 53 |
  | The city of 2026 (that of 1890: 100) | 159 | 159 |
  | **One player** | **6490** | **4640** |
  | The second view at 2560 x 1440 | 1159 | 1159 |
  | Both within 7.1 km | 7650 | 5800 |
  | Farther apart: a forest and far land of their own | 559 | 559 |
  | **Two players at the worst** | **8210** | **6360** |

  What FSR keeps for the second view (the library lays that out itself), Windows and other programs come on top. So on 8 GB two players need the textures at Half.
- Of the second view's 1159 MB the land cache is 604, the relief cache 179, what is gathered of the plants 59, the near sun's shadows 50, grass cells 34; all its targets together some 200. The next thing to
  save, if it has to be less: smaller land and relief caches for both halves, each half shows half as much. About 590 MB less, for a ground that gets coarser from 65 m on. Not built.

## Two players (2026-12-24; `seat.rs`)
- `Seat` is what somebody who plays has for themselves: camera, which way they go, talk, what stands near them. `Scene` is their person. Tasks for one of them are written for `Table::me`; `Table::turn` swaps the
  two (`Table::second` does something for the second one and swaps back). `NpcManager::guest` holds the second person: they are drawn as a townsperson in full, but step as a player.
- One world, one list of things: `Stage::lend` gives the things to whoever's turn it is. What the other one carries is `Place::Theirs`, so nobody takes it out of their hands. Bodies of the things that lie near
  both are in the first player's physics only; the doors are moved for both by the first.
- The second player joins with Menu on a second controller, or from the pause menu, and leaves in the same place. What they are and carry is in the same save (`two ...` lines; `Save::second`). A game without
  them is written as before, and a program from before reads one with them, without them.
- Whether two fit on the card is asked before the second one comes (`view::fits`: what is in use, and what a second view, a forest of its own, FSR and Windows need besides). If not, and the textures are
  at Full, Half is written into the settings, the game is saved and started again (`asks_for_two`, `TWO=1`), and the second one comes there by themselves. It stays at Half until somebody sets it back.
- Pausing asks both: the menu opens in the half of whoever pressed it, and the world stands still when the other one agrees with the same button. Whoever has no controller any more has agreed.
- One for both: the map (over the whole window), the hour, the view from above or over the shoulder. The first player's only: Debug, F1, flying (F4), wild animals and birds.
- To show something on one half: `seat::part_of` is called for each player with their rectangle (`vp`), and `me`, `p` and `cam` are theirs. Draw there, within `ctx.scope_viewport(me.who, vp, ..)`, and count from `vp`, never
  from the window's size; `on(at, ..)` in it says where a place in the world is on that half. What belongs to a screen (is it open, what is chosen) is a field of `Seat`. Its keys: `Press` and `Table::press` for what a person
  does, `Seat::buttons` for the controller; both then go for both players. `talk` is the example to follow.
- Two people without a picture: `two_test.rs`.

## Two players (2026-12-24; `seat.rs`)
- `Seat` is what somebody who plays has for themselves: camera, which way they go, talk, what stands near them. `Scene` is their person. Tasks for one of them are written for `Table::me`; `Table::turn` swaps the
  two (`Table::second` does something for the second one and swaps back). `NpcManager::guest` holds the second person: they are drawn as a townsperson in full, but step as a player.
- One world, one list of things: `Stage::lend` gives the things to whoever's turn it is. What the other one carries is `Place::Theirs`, so nobody takes it out of their hands. Bodies of the things that lie near
  both are in the first player's physics only; the doors are moved for both by the first.
- The second player joins with Menu on a second controller, or from the pause menu, and leaves in the same place. What they are and carry is in the same save (`two ...` lines; `Save::second`). A game without
  them is written as before, and a program from before reads one with them, without them.
- Pausing asks both: the menu opens in the half of whoever pressed it, and the world stands still when the other one agrees with the same button. Whoever has no controller any more has agreed.
- One for both: the map (over the whole window), the hour, the view from above or over the shoulder. The first player's only: Debug, F1, flying (F4), wild animals and birds.
- What a player steers is their person, or a thing they sit in: `Seat::ride` (`ride.rs`), one for each of the two. Whoever moves it makes a `Ride::new(which, at, turn, half)` and puts it there; every picture they read
  `asks` (`Wish::wheel`, `Wish::gas`) and take what is in `pressed`, and write `at`, `turn` (it goes along its Z) and `vel`. The camera goes behind it by itself; with `eye` set, C or the right stick changes to the view from
  the seat (those two keys are not passed on then). To get out: `ride = None`, then `Seat::behind`. The person
  in it stands still meanwhile; that they sit is for whoever puts them there. `at` is moved along when `world::org` does.
- Two people without a picture: `two_test.rs`.

## World (common.wgsl; the CPU copy of `terrain_h` in main.rs must stay identical)
- `raw_land`: continents, hills, knolls, ridged mountains with ledges (slider `cliffs`). `terrain_h` cuts lakes and rivers into it.
  It also reports `water_y` (height of the nearest water: there is water where the ground is lower), `above_w` (height above it, for shores),
  `fresh` and `riv_q` (the way a river runs). `terrain_g` is the same height for slopes and leaves those alone; `land_h` is ground or water.
- Lakes: at most one per 2400 m square (slider `lakes`). Levels for 9 x 9 squares around the camera are worked out on the CPU (`lake_table`).
- Rivers run along the zero line of a slow noise, level from bank to bank. A gorge is at most about 160 m deep and then runs out into the mountain.
- `treeworld water` lists lakes, rivers and steep walls near the start, to point a camera at. CPU and GPU versions must stay identical.
- `climate(p, y)`: temperature (falls with height) and moisture. Everything biome-like reads it.
- `cell_tree`: the one placement rule (instances and canopy maps both call it). Density from the wood mask and climate; woods
  thin at their rim and near the tree line; lone trees and scrub clumps in open country; species drawn by climate, in stands
  (`eco_w`), with shrubs and birch at edges and conifers in the cold; size from age, position in the wood, altitude and dryness.
- A tree is 32 bits: variant 4, size 7, turn 12, tint 9 (`i_var`, `i_scale`). Up to 16 variants; `g.vcol` holds each one's mean
  leaf colour and species, read from `meta.json`.

## Ground (ground.wgsl, shared by the mesh and both marches so near and far agree)
- 45 CC0 scans in three block-compressed texture arrays (albedo + height, normal, roughness + AO), at their real size.
- Climate, height, slope, shore and tree cover give each material a weight. Biomes hand theirs to `put()`, which keeps the four
  strongest; three are mixed by their height maps up close, softly far off. Do not go back to a 40-entry weight array or to
  constant tables indexed at run time: they spilled to slow memory and cost more than half the frame.
- Anti-tiling: hex tiling (`hex_at`, `mat_fetch`). Two aerial scans add variation between 10 and 200 m on rock and bare high ground only; soft ground has noise (`soft_drift`), or the stones in the photographs show on it.
- SPOM (`relief_march`): within 250 m, where its highest stone becomes smaller than a pixel, the mesh is lifted to be the lid of a shell, the view ray is marched into the mixed height map,
  and the hit sets texture, depth and self-shadow. Slider `spom`. Rock faces have their own (`rock_march`, within 170 m): broken blocks of
  stone in beds (`rock_blocks`) plus the scan. The mesh is lifted along its normal (`lid` in terrain.wgsl); a ray that passes over every stone
  shows the land or sky behind, so the outline is made of stones. Before a ray counts as past, it is held against the terrain itself. Trunks have
  rough outlines too (`bark_uv` in mesh.wgsl). Near terrain: square rings with vertices fixed in the world (`vs_terrain`). Rock filling the
  screen is still the dearest view: about 25 ms of ground shading.
- Steep ground: a cliff scan at two scales, projected from the side the face points to. Snow: a snow scan.
- Grass: one sward, split between blades and haze; see "Grass" below.
- Water: the simulated sea (see "The sea" below) that turns into roughness with distance, ripples and foam carried along rivers, scanned pebbles on the bed, reflection of sky, land and crowns (`land_mirror`), sun glitter, depth colour, foam.

### How it is drawn (2026-12-20, 0.7.0)
- **Tiles.** The land's depth is drawn first. `tilemax.wgsl` then lays a lid over every tile of 8 x 8 pixels: a plane in clip space that is nowhere behind the ground in it. Flat ground is such a
  plane, so seen from low down the lid lies close on it and the depth test throws away what grass and stones hide, before any shading. Tiles with sky in them get their nearest depth instead.
- **Two programs.** The same pass decides whether all 64 pixels are plain ground: within 0.6 of the finest square of the land cache, away from water, not steep, not dry, below the trees' and the
  snow's edge. "terrain plain" draws those, "terrain" and "terrain inland" the rest. It is the same text (`plain_text` in main.rs): lines between `//<all` and `//>` are left out, lines
  behind `//+` are put in. 16 000 expressions against 88 000. **The bounds in `plain_at` belong to the cuts**: whoever cuts more, or changes when stone, snow or dunes begin, has to look at both,
  or tiles show as squares. `Renderer::how_ground` 1 draws all of it with the large program, 2 with flat lids as well.
- **The sun's rays** of the ground are followed in `rt_sun.wgsl`: two opposite ones for a block of 2 x 2 pixels, another pixel every frame; `ground_sun` (rays.wgsl) takes the four blocks around a
  pixel, as far as they lie on the same ground.
- `th()` reads binding 137, the height alone (R32Float), not the four numbers of `site_l`.
- What "terrain plain" reads stands in `PLAIN_USES`; `programs_are_sound` fails if that is not true any more.

## Light (common.wgsl + params.rs)
Plane-parallel atmosphere (Rayleigh, haze, ground fog) used for both the sky and aerial perspective. `params.rs` mirrors it on
the CPU to get sun radiance, sky and ground ambient, and auto exposure each frame.

## Known limits
- The ground is still the largest cost at eye level. Trunks meet the ground with a hard edge; bark is painted, not scanned.
- A sample mask next to a depth output in one fragment shader crashes AMD's Vulkan compiler: use alpha to coverage.
- Tree meshes are used only near the camera; beyond that impostors (192 px frames) show pixels when very close.
- A river does not always run downhill: its level follows the slow part of the land. No waterfalls, and lakes are not joined to rivers.
- The haze of grass is smoother than blades: thin patches 15 to 30 m out still look softer than they are up close.

## The overhaul (docs/OVERHAUL.md)
Source files with one job each, taken out of main.rs: `world.rs` (the land on the CPU, `terrain_h`), `tex.rs` (tree pictures and their
smaller levels), `gi.rs`, `relief.rs`, `tour.rs` (fly-through, sheets, benchmark, video), `views.rs`, `taa.rs`, `rays.rs`. Where this file
says "in main.rs" for one of those, it is now in that file.
The plan, the measurements behind it and where it stands are in `docs/OVERHAUL.md`. `treeworld views <tag>` draws the twelve fixed views
with the time of every part into `out/views/<tag>/` (`views.rs`); `VIEW=n` one of them, `VIEWS_MOVE=3` at the end of a second of walking.
Switches for comparing: `TAA=0`, `RAYS=0` (no rays), `P="stands=0"` (the even wood of before), `TREE_MSAA=2`. Rays (`rays.rs`) are on wherever
the card can trace them (`init_gpu` in main.rs); `RAYS=0` or the Rays setting turns them off, and `RAYS=1` goes before the setting. The frame time
they cost in this version has not been measured.

## Land cache (`site.rs`, `site.wgsl`, `siteread.wgsl`)
Which ground lies where, kept around the camera so that a pixel reads it instead of working it out: four squares of 2048 texels
(0.128, 0.512, 2.048, 8.192 m a texel), each filled in 64-texel tiles by `sbake` as the camera moves (1024 tiles in the first frame,
128 after). `th(p)` is the cached terrain height, `land_c(p)` ground or water, `site_at(xz, seed)` everything `shade_ground` needs;
each falls back to the direct sum outside the squares. Towards its rim a square's height goes over to the next one's. The far march
of `finf.wgsl` does not use it. Change the world (`world_key`) and all of it is baked again.

## The sea (`ocean.rs`, `ocean.wgsl`, `searead.wgsl`)
Four patches of simulated waves (251, 47, 9.3, 1.9 m; 256 x 256), one transform a frame in compute. `sea_shift` moves a point of
still water (the terrain mesh is the water's surface where there is sea: `lid` in terrain.wgsl), `sea_surf` gives slope, foam and
the spread of slopes inside a pixel. `surf_h` is the surf on a beach and `sea_rise` what it and the swell add to the sea's level
at the shore: both the mesh and the pixel ask it, so they agree. Time loops every 200 s. Views `11_beach` and `12_open_sea`;
`treeworld clip <view> <seconds> <file.mp4>` films any fixed view with the camera turning slowly.

### The surf (`shore.rs`, `shore.wgsl`, `shoreread.wgsl`; made anew on 2026-12-20)
A square of 128 m around the camera, cells of 25 cm, 120 steps a second, only where a beach is near. Three pairs of textures: water (depth, flow, bed),
foam (skin of bubbles, wetness, how far the pattern was carried), and up and down (vertical speed, pressure, breaking).
- **Why there is a pressure.** The shallow water equations alone turn every swell into a step of foam as soon as it comes in (1.6 m deep). With the water's vertical movement
  the crest stays round, grows as the bed rises (0.70 to about 1.0 m) and breaks at about 1.1 m. `sh_press` works it out from a cell's four neighbours; the water may be squeezed a
  little (`SQ`), so no system of equations has to be solved. It must give the same number whichever cell asks, so it reads only what was loaded. Where the surface rises
  faster than a third of the wave's speed the wave breaks (`breaks`): there the pressure is let go and the old equations run the front as a step.
- **Two whites.** Air beaten in where it breaks (thick, gone in a second or two) and the skin it leaves (lives about six seconds, is drawn together and torn by the flow).
  The air has no texture of its own: the wetness of the sand is 0 to 1, over water the same number is 1 + air.
- **The open sea runs in.** Where the bed is less than 3.2 m down the long waves of `ocean.wgsl` are fed into this water (`sh_drive`), and the mesh and the slopes in `ground.wgsl`
  leave them out by the same share (`sea_hand`). Change one and the other has to follow, or the waves are there twice.
- **People.** The spheres that bend the grass (`Renderer::touch`) also push the water (`wading` in shore.rs): a heap before them, a trough and foam behind, drops at the feet.
  The player and the one person nearest to them; more would need more spheres.
- The mirror rays (`rt_refl.wgsl`) know nothing of the surf's slope; on the face of a wave `ground.wgsl` takes the sky instead.
- Tried on the processor before it was written for the card (a copy of `sstep` in numpy, one beach and one with 40 stones). Not possible in this form: a lip that falls over, since
  each place has one height.

## Trees: where they stand
`cell_tree` in common.wgsl: one tree at most per 6 m cell. Inside a wood `stand()` gives the patch (about 50 m) its age: a fresh gap is
nearly empty, a thicket of young trees as dense as the cells allow, old growth has half the places taken by big trees with a few young
ones under them. Parameter `stands`.

## Trees: what is drawn
1. `cull.wgsl` drops trees outside the view, then trees whose bounding sphere is behind last frame's depth (`hiz.wgsl`: farthest depth per
   8x8 pixels, and per 32x32). The sphere grows with camera movement so nothing pops in. `OCCLUSION=0` switches this off for comparison.
2. Full mesh to 34 m, light mesh to 96 m, thin mesh to 180 m (both built at load by `light_mesh` in main.rs), impostor beyond, canopy march
   in the far distance. The distances are NEAR0/NEAR1/THIN0/THIN1/MID0/MID1 in `common.wgsl`; every hand-over is dithered.
3. Bark, leaves, meshes and impostors come baked, per species, in `library/trees`; `grove.rs` links the sixteen models of a place into `out/grove_*`.
4. `terrain.wgsl: trees_near` finds the trees around a ground pixel for litter, needles, the mound and the shade at the trunk.

`--scale 1.0` draws at full resolution. `STREAM="dx,dz,frames,degrees"` makes `still` fly and turn up to the picture first.

## Time (`src/prof.rs`)
- In the live window the CPU prepares a frame while the GPU draws the one before (`go` in main.rs): at most two are under way, and the count of
  drawn trees arrives a few frames late. `LIVE=0` goes back to one by one. Stills, videos and `bench` always run one by one.
- `prof.mark(&mut e, "name")` books the time since the last mark under that name. Add one after every new pass.
- In the game: F1, page **Timing** (`timing.rs`, `draw_timing_tab` in ui_proto.rs), or kept in a corner while playing. `Prof::arm` switches the marks on for a frame only while one of the two
  shows and one of three readback buffers is free, so nothing is ever waited for. "waiting for the GPU" is the wait for the frame before last.
- "Write to a file" on that page adds its numbers to `out/timing.txt`, with place, hour and sizes: the way to compare before and after.
- `speed.bat` (`treeworld speed`, speed.rs) measures without a window what the game costs on a computer: one player in a street of the largest town (noon, walking, from above, without FSR, night), then two, in the same
  street and 3 km apart. It ends by itself and leaves a table in `out/speed.txt`. New places and hours: `LOOKS`.
- "Ground cost" on that page (`measure.rs`) leaves out one thing after the other for a second each and writes every part's time to `out/ground_parts.txt`. To try
  something new, add a line to `TRIES`.
- Close range shadows (`near.rs`): what stands still in the first two sun maps (land, houses, fields; in the wide one the plants too) is drawn when the map moves on, the sun does or something on the ground changes, and
  copied into every other picture. Then come plants, people, birds and things in yards and rooms. A house only goes into a map it lies on as the sun sees it (`Homes::cast`).
- People drawn in full have a shadow map each. It is filled, and they are drawn, only while they are in the picture (`shown` in `Renderer::frame_with_npcs`).
- `land_light` (landlight.wgsl): hill and cloud shadow near the ground, one map of 512 x 512 m per frame. Grass, debris and ground read it.
  Trees get theirs once per tree in cull.wgsl, packed into the top 8 bits of the mesh list.
- The far marches are drawn as a triangle standing where each begins, with a conservative depth, so pixels behind nearer things are skipped.
  If a march is made to start closer, its triangle has to move with it.

## Checking what the window really shows
`still` redraws every shadow map each frame; the live window keeps them. A bug hid there for a while (maps marked as drawn before they were,
so all ground started in shadow). To see a still the way the window draws it: `STILL_CACHED=1 STREAM=0,0,60 MAXD=1500000`.
`tools/dev/livecheck.ps1` pictures the real window, `tools/dev/livefps.ps1` reads its speed. Both close the window they opened.

## Bounce light (`src/gi.wgsl`, `Gi` in main.rs, `gi_at` in common.wgsl)
A volume of 96 x 16 x 96 cells (4 x 2.5 x 4 m) hugs the ground around the camera. `gden` fills columns that enter it with leaf density and
colour from the real trees and with the ground's colour; `gsun` reads the shadow maps (a quarter of the columns per frame); `gstep` moves
two streams of light, up and down, two steps per frame (64 when the volume is refilled). Trees, grass and ground read it out to about
165 m, then the plain sky/ground model takes over. Slider: `bounce` (0 = off). Constants at the top of gi.wgsl: `LEAF_K`, `SCATTER`, `LEVEL`.

## Grass (sward.wgsl, grassgen.wgsl, grasscull.wgsl, grass.wgsl)
There are no levels of detail that hand over to each other. Every place has one amount of grass (`sward_dens`, `sward_tall`, m2 of blade per m2 of
ground), and each bit of it is either drawn as a blade or counted in a haze over the ground, never both, never neither. `sward_drawn(dist)` says how
much is drawn; `sward_haze`, called by `shade_ground`, holds exactly the rest, out to the horizon.
- Blades: 7 nested torus grids of 320 x 320 cells (6 cm to 4 m), 4 blades a cell. Each grid reaches from the feet to its own range (9 m to 600 m), and
  each blade thins away alone at a distance of its own. Cells behind last frame's depth are skipped (occl.wgsl, shared with the trees).
- Which cells the card looks at is decided before (`blades.rs`, `grasspatch.wgsl`): `ggen` gets only the strips the grids have moved into, `gcull` the
  rectangle of each grid the view can touch. If a blade may grow taller or stand further from its cell, `View::patch` has to know (`more`); the test
  `grass_view` tries every cell over hills.
- Haze: four slices along the ray through the height of the sward, each with the tuft noise of its own place. Blades are seen through what
  haze lies before them. Where less than 2% of the ground shows, its materials are not worked out at all.
- Light: `sward_light` for both, with self-shadow from the same amount of grass. The close range map only adds the fine shadows on top.
- Flowers: 8 petals near by, then fewer points, then single pixels thinned out so their colour per area stays the same. They grow in drifts.
- Change the amount drawn with the slider `grass_detail`: the meadow must look the same, only coarser. `treeworld seam` measures that: brightness,
  colour and roughness against distance, over 24 level places. It cannot see flowers or thin patches: look at those by eye.
- If `blade_left`, `grass_range` or `blade_wide` change, the fit in `sward_drawn` has to follow.

## Relief cache (`src/relief.wgsl`, `Relief` in main.rs, `relief_march` in ground.wgsl)
Our own take on SPOM. The finished ground (all materials mixed, hex tiling, soil mounds, roots) is baked once per place into four square
height maps around the camera (16, 65, 262, 1049 m; 2048 texels each; toruses of 32 x 32 tiles, at most 128 tiles per frame). Mips keep the mean
and the highest point. Rays jump over everything lower than themselves; sun shadow, sky shade and the texture on steep sides come from the
same map. Anything added to `foot_mound` or `relief_at` shows up in all of it.
Towards its rim each square goes over to its own second mip, which is as coarse as the next square, so there is no line where they meet.
The two grass scans keep a quarter of their height (`mat_rel`): their single stems would stand up as black shards.
Debris has relief too (`prop_relief` in props.wgsl): `tools/props_tex.py` integrates each normal map into a height map and puts it in the alpha
channel, which only plants need for their cut-out. Parallax and self-shadow, no cut outline: that comes from the mesh. Bark: `bark_uv`, to 48 m.

## Driver traps found on AMD (RX 7700S, Vulkan)
- A fragment shader that writes a computed `sample_mask` crashes the compiler. Tree hand-overs use `fade_in` / `fade_out` instead: the new
  version is solid before the old one starts to go, so nothing shows through.
- finf.wgsl hangs the GPU (device lost) if the light volume lookup is compiled into it: `far_ground()` takes it out for the far passes.

## Mist and light shafts (`src/mist.wgsl`, `src/mistblur.wgsl`)
A half-resolution march along each view ray through the shadow maps: 24 steps to 230 m, and 12 more to 5 km when the sun is low. By day only
the shafts under the trees show; below about 25 degrees of sun the mist thickens and fills low land. post.wgsl lays it over the frame after
ambient occlusion. Slider: `mist` (0 = off). It is apart from `haze` and `fog`, which are smooth and cast no shafts.

## Wind and leaves (`tree_wind` in mesh.wgsl, `gust_at` in common.wgsl)
One gust field moves grass and trees. Trunk and branch sway are smooth functions of the place in the tree, so leaves stay on their twigs;
leaves flutter on top of that up to 70 m. It is gone by 145 m, where the still impostors take over. Tree shadows do not sway. Slider: `wind`.
Near leaves also get ribs, a sky sheen and colour that differs along a branch; all of it fades out before the hand-over.

## Fly-through (`Tour` in main.rs)
`treeworld tour` writes out/flythrough.mp4 (1080p60). `treeworld tour sheet` writes one picture every two seconds, `TOUR_AT=56 treeworld tour
sheet` one full-size frame. The route is a list of keys; the path then steps around trunks, bushes and crowns by itself.

## Ground traps
- terrain_h is only good to about 2 cm (32-bit noise coordinates): never take a slope over less than 3 m.
- Scans can lean as a whole. table.bin holds the mean of every normal map and `hex_tap` takes it off, or hex cells show as a pattern.
- Materials that share a place need unlike weights: where the top four tie, only rounding noise is left to choose between them.

## What is made anew when (0.10.0)
Two counters in `Renderer`. `lgen` (the shaders' `P_GEN`) counts what changes the land and what is on it: grass, plants, debris, ground tiles, sea and surf are made anew with it. `pgen` counts what changes the
light: the bounce volume, the land light and the near shadows begin again with it. `Params::differs` says which of the two a slider belongs to. The sun is in neither: it moves twice a second, and the light follows
it by itself; only a jump of more than 1.6 degrees counts. **Whoever adds a slider that shapes the land outside of the groups for light and camera has nothing to do; inside them it would not be noticed.**

## Sound (`sound.rs`, 0.10.0)
- Nothing is recorded. `Air` are the sounds that go on (wind, leaves, rain, sea, river, crickets): shaped noise in `Mixer::next`. A `Cry` is a sound heard once, up to 12 `Note`s: a whistle, a throat (two tones made louder), a hiss.
- `Sound::tick` once a frame: four times a second it looks at the surroundings (water around, river, crowns, roof), then steps, falls, doors and voices. Heard from the player's head, left and right as the picture has them.
- A step is heard when a foot that was swinging stops (`Feet`), so it fits every recording. `ground` says what it lands on.
- A thread of its own holds the sound card (cpal) and opens another when it goes away. The mixer takes the news with `try_lock`: it never waits for the game.
- `SOUND=0` leaves it out. `WAV=out/sound cargo test --release sound_ -- --nocapture` writes every voice and weather into files, without a sound card.
- After a jump of the player or of `world::org` call `Sound::moved`, or the feet believe they ran there.

## Debris and plants (props.rs, props*.wgsl)
- What somebody took is known by its slot and cell (`Taken`), never by the tag: `Props::sync` writes the tag the card would count (`props::tag`, a copy of the lines in `propsgen.wgsl`; a test holds the two together).
- 45 scanned meshes (bark, branches, logs, stumps, ferns, rocks, boulders, nettles, dandelions, dock) with two levels of detail each.
- `propsgen.wgsl` decides what a cell holds, once, when it comes into reach: small things on a 1.6 m grid, logs, stumps and big rocks on a
  7 m grid. Forest cover, moisture, slope, height, trails and the nearest trunks decide the kind. The `debris` slider scales the amount.
- `propscull.wgsl` fills one indirect draw per mesh and level of detail; the first two shadow cascades get wood and stone, not plants.
- Cost: within 1 fps of the same scene without it in every benchmark view.
- Impostors (propsbake.wgsl, propsimp.wgsl): at start-up each mesh is baked from 8 x 8 directions over the upper half sphere, 64 texels a view
  with 5 mips: colour, coverage, normal, depth, occlusion. Beyond `prop_flat` (42 radii, 14 to 90 m) one quad blends the three nearest views, each
  shifted by its depth; it writes true depth and goes through the same `prop_shade` as the mesh. One indirect draw for all. `prop_reach` (420 radii):
  small things to 195 m, big ones to 540 m. No shadows on the ground from impostors beyond the shadow reach (100 m small, 220 m big).
- Close range maps (near.rs; `near_sun`, `near_grass`, `near_sky` in common.wgsl), under 120 m above the ground. Two sun maps, 18 m and 64 m
  half width (2 and 6 cm per texel), hold debris, plants and the stems of all trees around (neartree.wgsl finds them, also behind the camera);
  their shadows soften with the height they fall from. A third, 14 m half width, holds grass (the first two of its three lists): it shades the ground and debris, and, more
  softly, the blades themselves. The wide map is kept once without people, birds and houses (`still`), and they are drawn over a copy of it. A top-down height map of the debris gives the sky each bit of ground loses (propsao.wgsl); both stay until the map moves, things change (`Props::moves`) or the eye is 2 m further. `NO_NEAR=1` turns all off.
- To rebuild: `python tools/fetch_scans.py`, `tools/props_mesh.py` (inside Blender), `python tools/props_tex.py` -> `assets/props`.

## People (`creator.bat`; human.rs, creator.rs, studio.rs, human.wgsl, refine.wgsl, scatter.wgsl)
The creator is a scene of its own; the world is not loaded for it. How the world uses people: "People in the world" below.
- Its panel (`creator_pages.rs`): `sections_of` says what stands on which page, `say` and `hear` turn a slider's value into cm, mm or per cent and back. A group of sliders that is new in the
  people file lands at the end of the body page by itself; the test `every_slider_has_a_page` watches that none is lost or there twice. `creator still out.png --panel face [--find nose] [--open 1] [--face Iris]` draws it.

- Data: `humanoit.bat` (`tools/humanoit/`, see its README) writes `assets/humans/`: `body.bin` with one closed mesh of 13,575 points (four- and three-cornered faces), 1,111 shapes,
  530 sliders in cm, mm and %, 99 bones, 17 fitted parts (eyes, teeth, lashes, brows), and the pictures. All of it comes out of Humanoit's own code and people; our bones, movements,
  clothes and hair stay as they were. Every point also has a place on the old measuring body (`pos`): whatever is looked up at a fixed place (hairline, seams, marks) is looked up there.
  Adults only: the age slider starts at 25.
- Shape: the large targets are corners of a space (sex, age, muscle, weight, ...) weighted by nearness; weight may go past 1 (to 1.7).
- Parts: head, torso, arms, hands, legs, feet. Each can have a full recipe of its own. A bone takes its length from its part's recipe; a point
  moves with its bones, and its six part weights add up to one, so seams close without welding.
- Soft tissue (`Soft` in `human.rs`): 2,628 points on springs (stomach, glutes, chest, thighs, upper arms, calves), pulled by their neighbours, each region keeping its volume.
  Softness and reach come from the fat under a point (the shape minus the same recipe made lean). Runs at 240 steps a second on the CPU.
  - Touch (`src/touch.rs`): thighs, calves, forearms, hands, the trunk, a chair, a bed and the ground press into it. Limbs are measured from this body (`Limb` in `hang.rs`), how deep they are in
    each other as modelled does not count. The dents are worked out once a picture from the pose alone, so they cannot start to shake; the springs pull towards the dented skin. What goes in on one
    side comes out beside it, and a dent takes 0.1 to 0.25 s to fill again. A chair is 18 to 40 mm in the seat and the flesh gives way by two thirds of that; the rest is still in the chair.
  - Only for who is worked out in full (the player and the nearest). Clothes follow the flesh, they do not press on it: a belt or a waistband leaves no dent.
  - `creator soft` prints for four bodies, standing, walking, running, sitting and lying: time (0.7 ms a picture, touch included), how far each part swings, what is in what, the worst jolt.
    Since 2026-12-24 it swings about twice as far, slower and longer (`CALM`): walking, a slight body 9 to 17 mm at stomach, chest, glutes and thighs, a heavy one 16 to 24; running up to 30.
- Real differences (groups `scan_face`, `scan_body`): the measured ways faces and bodies differ in Humanoit's own fitting model, by region (skull, brow, eyes, nose, cheeks, mouth, jaw, ears) and
  for the body as a whole, without what sex, height, fat and muscle already say.
  `Scene::random` draws these as bells; the drawn sliders only add a little. `creator people` compares the spread with real adults: keep it there.
- Expressions: the 25 or so face movements of the base data as sliders (`Data::expressions`).
- Pulling (`Data::grip`, `Data::pull`): the grabbed point's 14 most local sliders are solved together so the point follows the mouse, a step every
  frame; a slider at its end drops out and the others take over. Shapes stay inside what the sliders allow. Ctrl+Z / Ctrl+Y.
- People in the light of the world (since 2026-12-19): `daylight.rs` and `daylight.wgsl` take the studio lamps out of `human.wgsl` and light people by the sun, the
  sky, the bounce volume and the shade of hills and clouds, with light through thin skin. `trail.rs`: how they moved since the last picture, so running stays
  sharp. `soak.rs`: wet and muddy from the soles to the crown, only from wading, not from rain. About 1.3 ms. `SHOTS="..."` (see daylight.rs) takes several
  pictures in one run without a window, `CLOCK=1` measures.
- Walking and jumping in the world (since 2026-12-20; it replaced the motion matching described in the next point, whose old code is in
  `backup/src-2026-12-20-before-locomotion`): `mobility.rs` names the 304 clips of the Mobility Pro pack, `Mover` in `motion.rs` goes from one to the next
  (stand, start, loop, turn, stop; every way in walk, jog, run and crouch). The recording carries the person: her speed over the ground is the clip's own,
  so the feet do not slide. `take_over` starts without any bend of the steps (`skew`, `swing`): a landing's direction means nothing.
  - Things on the way: `flight` in act.rs is the only place that decides. Under 11 cm she steps over. What she can clear she hops or leaps over by herself,
    whichever way she faces (backwards up to 0.65 m). Onto rocks and stumps up to 0.95 m she jumps by herself if `Stage::landing` finds a level place with
    no trunk in the way, not backwards. Space does the same on purpose, also onto logs and up to 1.12 m, and in the creator room onto its blocks (`Stage::built`; not
    yet onto what towns are built of). Above 0.95 m, or where no jump fits, it is the recorded mantle (`ledge`, `moves::MANTLE`, up to about 1.25 m). Higher: a plain jump.
    From a stand it is `spring`. Space on the move is kept (`Act::leap`) until the takeoff is due, and Space during a landing (`Act::again`) until they stand.
  - Landing (`JumpPhase::Land`): most landings are recorded on the spot, so who wants to go on keeps the flight's speed (`keep`) and turns to the keys; `Mover::resume`
    then goes straight into the loop. A side or back jump keeps the facing and its speed (`allowed`). Tests in the creator room: `moving_test.rs` (`moving_*`).
    Run-up, takeoff and speed in the air are computed so that she comes down where planned (`Jump::leaves`); the pose is always the recorded jump.
  - No recorded vault with hands exists on disk (pack, Quaternius, CMU and LAFAN1 takes searched). The computed one was taken out at the user's wish.
  - Walls: at a walk or jog she brakes before them and stays (`Act::braked`), at a run she crashes (`head_on_sprint`). Whoever is held up by a wall is told so: act.rs stops the
    `Mover` (`blocked`) or turns it along the wall and leaves a `Stage::knock`; body.rs makes of it a fall (`CRASH`), a stagger with the hands out (`brace`) or a shoulder that strikes. While
    `Body::halted` the legs go nowhere, and `stuck` stops legs that run while the body gets no further. Test: `moving_into_things`.
    What she stands on is never a wall, also at its edge.
  - On slopes a swinging foot goes with the hips and only has to clear the ground; a foot that stands follows it. A foot never comes nearer to the hip than
    46 % of the leg, and `leg` in limbs.rs turns the old direction of the knee with the leg: without both the knee turned over on steep ground.
  - Jumps downhill: `Lands` (act.rs) works out where and how the flight ends on the real ground. Falls: `Lands::falls` says when nobody lands on their feet
    (over 8 m/s into the ground, over 11 m/s altogether, or onto a wall). `Stage::tumble` then hands the body over to the physics with its speed; running down
    more than about 2 - 0.2 x speed of slope for 0.1 s does the same. While falling the limbs use predicted contacts (`swift` in phys.rs): hard continuous
    collision tore at the joints, and none at all let limbs through the ground. After the first second they brake more and more. Getting up is tilted to the
    slope and straightens as she rises.
  - Branches (`snap.rs`, `Stage::trample`): when the scans are loaded, every branch mesh gets its two halves for three places along it, as meshes of their own after
    the scanned ones, cut with a rough face and closed with bare wood. At a jog or faster (`Stage::tramples`) branches are no obstacle and no ground, and break
    when the leg reaches them. At most 120 pieces: then the farthest is used again. So it is for a thing picked up when all 256 places are taken. What somebody had in hand, dragged or shoved is never cleared away. A save calls a half by its branch (`snap::name`).
  - Tests without the graphics card: `keys_test.rs` (`down_hill_jumps`, `down_cliffs`, `sticks_break`, `sticks_pile_up` and the older `keys_*`); `Try::new` sees to it.
  - Two agents work here at once: change a copy (`../treeworld-light`), `merge_live.sh` brings in what the other did, `golive.sh <name>` runs the game's tests and
    writes only files nobody touched since. `out/keys/course.sh <name>` there runs the movement tests of `keys_test.rs` (logs and rocks at every pace and facing,
    sticks, hills, turns) and prints only what is not clean. Not more than five at a time: each opens the graphics card.
- Recorded movement (the creator's older walking; `motion.rs`; data `assets/humans/motion.bin`, written by `python -I tools/motion.py` from the 252 FBX files in
  `../animations`, 92 minutes at 30 a second; `tools/fbx.py` reads binary FBX). Stand, walk, run and sprint use it; key G in the creator walks around.
  - `Bank`: the frames and, for each, 27 numbers (both ankles' place and speed, speed of the hips, the way 1/3, 2/3 and 1 s ahead). `Bank::find`
    compares them all with the wish, skipping blocks of 64 and 16 that cannot win: 0.1 to 0.2 ms, ten times a second or when the keys change.
  - `Mover`: the wish follows the same springs the recordings were steered with (half-lives: speed 0.36 s, braking 0.22 s, turning 0.28 s, on the spot
    0.20 s); change those and the matches get worse. A jump to another moment must be clearly better (10% and 0.03), what differs fades in 0.1 s.
    The body may be up to 0.18 m off the wish. Who stands for half a second goes to `Idle_Loop`.
  - `Rig::steer` puts the pose on our bones: turns in the room times a fixed difference per bone, steps scaled by leg length. A foot on the floor is
    held there until it would overstretch the leg; the hips sink up to 6 cm for both feet to reach. For the world it only needs a ground height.
  - No jumps or climbing in `motion.bin`; crouching and single moves come from `moves.bin` (see Recorded moves). Number keys 4 and 5 are still computed moves.
- Doing things (`act.rs`, `limbs.rs`, `stage.rs`, `stage.wgsl`; key G, then E / Space / C / B). A room with things to take, shelves, stairs, ledges, a wall
  and a door with a lever. No recordings: each movement is planned when it starts and laid over the recorded walking and standing.
  - Who has the legs: one at a time, decided in `Act::owns`. While somebody reaches or holds the door, `Mover::pause` stops the recording at its
    moment (legs and hips wait, back, arms and head go on standing quietly, the hips' speed sways out); given back, it goes on from that very pose.
    `act::wish` is what the legs are told: keys held since before do not end an action, a new key does; from a stand nobody walks off while a jump
    pushes or lands. New actions belong in `owns`.
    Elbows and knees turn about their line at a speed a body has (`swing`), they never flip.
  - `Limbs` bends a finished pose: `lean` (trunk, 8 numbers), `leg`, `arm` (the shoulder blade follows, the hand swings around the shoulder, `path`),
    `close` (shuts each finger until it touches), `look`. `Limbs::reach` tries crouches, leans and turns and takes the one with the least effort that
    keeps balance: that alone decides between bending, squatting and standing on the toes. 1 to 5 ms, once per reach.
  - `Gaze`: eyes jump first, the head follows, the eyes stay on the target meanwhile; the last bit comes from the upper back. They look where the camera
    looks, back at a camera in front of them, and at what the hands are about to do.
  - Ground: each foot has its own height, taken from where the recording will set it down (`Mover::landing`), moved off a stair's edge (`set`) and out
    of walls and crates (`out`). Blocks are boxes in `Stage::new`; a world would only have to answer `ground`, `out`, `across` and `ray`.
  - Bodies (`phys.rs`, the only file that knows Rapier; `docs/RAGDOLL_PLAN.md` is where this is going): floor and blocks stand still, the things
    are real bodies (cans 0.4 kg, crates by size), the door a 25 kg leaf on a hinge with a closer. 60 steps a second whatever the picture rate,
    drawn in between (`Item::shown`, `Door::shown`). act.rs still writes `at`, `rot`, `held`, `angle`: `Stage::step` passes on what changed
    (held: moved by the hand and pushing what is in its way; let go: on its own with the speed in `v` / `speed`) and reads the rest back.
    With the body off (next point) people still walk through crates. `bash out/bark/pile.sh` films a stack being knocked over (`ROOM_PILE=1`).
  - The person as a body (`body.rs`, off unless `--body 1`, env `BODY` or the T key; N shoves): 20 parts on joints, a muscle on each
    pulling for the pose that `Mover`, `Limbs` and `Act` make, a limited helping hand on hips and chest. `stage::live` steps person and
    room together; the pose that is drawn is what the body did. Pushed it sways, steps, falls with its arms out, lies, gets up. While
    `act.rs` has the body the parts are only set where the pose is. `BODY_PUSH="seconds part newtons degrees;..."` shoves by script;
    what happens is written into the act log as `body: ...`. What is shallow and what is missing: `docs/RAGDOLL_PLAN.md`. Left alone it is the animation; physics wakes only where something happens (an arm that touches something goes loose alone, a shove or a hard hit wakes the whole body, standing slow it blends back). Awake, the legs carry the weight and it balances by its capture point (ankles, then catch steps of its own after a blow; a sideways hand and an upright torque still steady it, `A_SIDE`/`A_TURN`); each foot is held where it came down (`stood`), and feet far apart are brought in again (`WIDE`). Struck at a jog or a run they stumble on (`reel`): the recorded stride, set down under the body as it is and ahead of it (`lead`), arms out, until the trunk is upright again; act.rs asks for the same after a hard landing (`Stage::trip`, `HEAVY`). Running and stairs are still carried; state in `docs/RAGDOLL_PLAN.md`.
  - Checks: `bash out/bark/all.sh [names]` runs the scripts in it: how far hands and feet are from their holds, soles inside things, hardest jolt; then
    films them as the doll (`NOFILM=1`: numbers only). One of your own: `creator act --stage 1 --walk "1 stop 0;9 stop 0 use tin"`, words `use [name]`,
    `jump` (what Space does), `look <left> <up>`. `out/bark/held.sh` is the same with the walking keys held down all the while, as people play: run both, for what
    works from a stand may not work on the move. `out/bark/jerk.py` finds the frames where a joint jumps.
  - Recorded jump and ledges (since 2026-12-19 evening; the formula-built jump, step-up and hip-high mantle are gone, old code in `backup/src-before-anim/`):
    `move_mantle` (LAFAN1 obstacles1_subject1: **not for anything sold**) in `moves.bin`; the jumps come from the Mobility Pro pack by now. The clip was
    re-rooted by `reroot` in `tools/moves.py` (z = 0 at the ledge's edge). Height and distance stay physics in `act.rs`; the recording only gives the pose, picked by
    share of the flight or played from the frame whose distance to the edge fits (`moves::Ledge`). Feet that stand are pinned
    (`Jump::pin`, `Act::stay`). Back to walking: `Mover::take_over` (joint by joint after jumps; `clean` + the act's `Soft` after ledges, whose shoulders are
    recorded twisted another way). The computed climb of 1.95 m was taken out at the user's wish (2026-12-24).
  - Recorded moves (`moves.rs`, `assets/humans/moves.bin`): up a ledge at a run, crouching (slide and roll are still in the file, not played: the user took both out). `python -I tools/moves.py` writes the file from
    the list `MOVES` in it; `--sheet out.png "ual:Roll"` draws a clip as a stick figure first. `Bank::load` joins it with `motion.bin`: names `crouch_..`
    are searched like walking while `LocoMode::Crouch` is on, names `move_..` are only played by name. `Move::step` bends the way over the floor (speed,
    ledge, beam), `sunk` keeps every part above the ground, hands and feet are then put onto what they touch. `Soft` fades the change from one to the
    other and carries the speed of every bone along: use it wherever something else takes the body. `Stage::tall` is how high the person is now.
    Scripts know the word `low` for key C; `bash out/bark/moves.sh` measures them, `movefilm.sh` films them.
  - Where they come from: slide, roll, ledge and slow crouching from Quaternius' Universal Animation Library 1 and 2 (CC0, free for anything). The livelier
    crouching is from LAFAN1 (CC BY-NC-ND 4.0: not for anything sold, and altered clips may not be passed on). `tools/moves.py --free-only` leaves those out.
  - Missing: two people at once, things thrown, ladders, corners while hanging, a hand on the rail, landing on anything but flat tops.
- Computed moves: curves of hip, knee and ankle after the usual shape of measured gait, used where there is no recording. Standing and twisting, the feet
  are pinned and the knees solved. Height is averaged over a moment so landings have weight. Eyes blink and glance (`eyes()`).
- Camera: `View::mix` glides to a goal; `SHOTS` in creator.rs is the film (key C, or `creator video out.mp4 --cinema 0 --secs 47`); lens blur in
  `fs_develop` (key F, `--lens 1`). A new shape flows in over 0.8 s (`Scene::flow`).
- Steering by script: `creator walk out.txt --walk "1 stop;3 run 0;2 walk 90 face 0"` (seconds, gait, direction) writes joints, clip, cost and path of
  every step, `--skin 1` also looks for hands inside the body; `out/bark/walks.sh <name>` measures sliding, reach and jolts over six such scripts and
  `out/bark/figure.py` films a plain figure from them. The same `--walk` works with `creator video`.
- Checks without pictures: `creator gait`, `creator pull`, `tools/dev/grabcheck.ps1` (grabs the body in the real window).
- Drawing: the cage is refined twice on the GPU (Catmull-Clark, 428,096 triangles). Light that enters the skin is drawn apart and spread on the
  screen, red farthest.
- Time (1600x900): 4.9 ms a frame waiting for the GPU, of it 0.5 ms skeleton and tissue; a new shape 2 ms.
- Modes: `creator still out.png --person "weight=1.2,legs.muscle=1"`, `creator video out.mp4 --move 2 --to "weight=1.6;sex=1"`, `creator time`.
  Pictures of many builds: `tools/dev/builds.sh`, `moves.sh`, `faces.sh`, `people_video.sh`. A saved person is text: `characters/last.txt`.
- Hair (groom.rs, comb.wgsl): 22 haircuts are only starting values of `Style` (KNOBS); guides are grown from the scalp, strands run between three guides.
  Brush strokes (`Dab`) are kept in the character file and replayed over the cut. Roots also wait all over the face and neck: "add roots" shows them, "shave" hides them.
  Scissors cut along the line of sight.
- **How hair moves** (`swing` in comb.wgsl, redone on 2026-12-24). A guide is a chain of 16 pieces with weight that cannot stretch: all lengths are put right at once in every step (`taut`, a
  tridiagonal system), so a lock whips and swings as one. About 240 steps a second, seen from the joint of the head: worked out in the room's own measure, neighbours and shoulders run ahead of a
  strand within the frame and hold it back like a gale.
  - The style stays because every piece carries exactly what it takes to hang as it was combed on an upright head (`bear`); that turns with the head, the weight does not, so a head that tilts lets it fall.
    On top of it: stiff near the root, a memory of its own line (`give`), the hair beside it (`crowd`), air across it with the square of the speed.
  - It lies on what is there: `src/rind.rs` maps neck, shoulders, chest and back every picture (48 directions, 32 heights, 0.1 to 0.3 ms); it rubs on that and goes along
    with it. The arms are round pieces, the skull is `skull_map`. `place` also keeps every single strand out of the map.
  - Somebody who has just appeared gets 200 steps in the first picture, so hair never drops into place while one looks.
  - `creator hair [--styles "long straight,bob"]` measures it without drawing: how it hangs, swings, comes to rest and jerks, and how much of it is inside something. Long hair: 13 mm walking, streams back 30 degrees
    running, swings through after a stop and rests after 0.9 s; ponytail 38 mm walking, five swings after a stop. `creator video --pick 20,50,90` draws only these pictures of a film.
- Hairline: the table in `above()` (angle round the head, height). Strands within 16 mm of it are finer and partly short. Check any change to hair from
  all sides with `out/bark/round.sh <name> "<person>" "<styles>"` (eight sides, above, behind) and `out/bark/styles.sh <name> <yaw>` (all 22); heads only.
- **Cloth of our own** (`src/atelier`, since 2026-12-24): triangles with flat pattern coordinates (`mod.rs`), solved with XPBD in compute
  shaders (`gpu.rs`, `cloth.wgsl`), 900 small steps a second, coloured so no two constraints of one pass share a point. The body is its real
  triangles, sorted into cells on the processor each picture; contact of cloth with itself is points against triangles. Nothing is read back: the
  card writes the drawn points. About 3 ms a picture for 3,700 points on the RX 7700S (`cargo test --release how_long -- --ignored --nocapture`).
  Test pieces: `pieces.rs`; `--cloth skirt|sheet --fabric silk|cotton|denim`.
  Designs: `pattern.rs` (outlines of points and curves in metres, x = 0 the front's middle, x = 1.3 the back's, y the height; `cut` fills them with even
  triangles and lists the points along each edge, for sewing) and `board.rs` (T in the creator). All pieces of a design are one `Cloth`.
  Seams (`Seam`, `Run` in `pattern.rs`) join two stretches of outline between named points; `Pattern::cut` puts matching points on both sides, and `lay` in
  `pieces.rs` makes each pair one point from the start, halfway. While it closes (`CLOSING`, `Sim::ease`) no point moves faster than 0.7 m/s and gravity
  hardly pulls. `Scene::fit` holds the person in the modelled pose, arms out, for that and while the board is open.
  Fullness: `cut_all` also returns every stretch sewn to a shorter one (`Drawn`), and `bunched` in `pieces.rs` lays the cloth there in even waves, or drawn over
  itself for pleats (`Seam::pleats`, `folds`: three layers sewn into one point of the short side). Such pieces are cut finer (`FINE`).
  Elastic (`Knot::pull`, `Cloth::snug`): the triangles along the edge want to be shorter, give more, and do not slide on the skin; they keep their height
  while they are put on. Once a design is on (`Home`, `homes`, `carried` in `pieces.rs`), every point is carried by the bones of the skin nearest to it, evened
  out over the cloth, and may only stray from there as far as it hung loose. `--clip 1` with `creator video` says how many points are under the skin,
  `--clock 1` what every picture costs. `find_body` is the dear part: its cells go along with the person, and hold only where the skin is now once a design is
  carried; the small steps go down from 900 to 360 a second then.
  Stills: `--pattern patterns/x.txt --hold flat|hang|loose [--board 1]`.
- **Finished garments** (`src/atelier/worn.rs`): the pattern plus, for every point of the cloth, the skin under it, the bones that carry it and how far off
  it hangs, so nobody has to be dressed again. "Wear it in the game" writes `characters/outfit.worn`; `Scene::new_world` loads it and `pieces::ready` starts
  the solver from there. On another body `Worn::at_rest` evens out over the cloth how much that skin is elsewhere, then pushes it clear (about 23 ms, once).
  In the world the clothes are drawn wherever `inhand::Draw` is (`Draw::wear`). Somebody who jumps takes theirs along (`Sim::jump`).
  Written but switched off (`worn::TOWN`): townspeople in designs from `characters/closet`, near by bent on the card by their bones (`gpu::Light`), far off
  3,000 triangles in `npc_lod.rs`. Seen in the creator only: `creator still a.png --pattern x.txt --keep a.worn`, then `--worn a.worn [--by bones|far]`.
- **No clothes for now** (2026-12-24). Every garment of before is gone (drawn ones, the Humanoit patterns, shoes, hats), to start again with an
  engine of our own for designing clothes. Everybody has a plain layer painted on the skin, briefs and for women a band round the chest: `BASE_LAYER` in
  `src/human.rs`, the same numbers in `src/human.wgsl` (a test compares them), said on the measuring body so that it lies alike on everyone. Far figures and
  `creator`'s impostor bake get it too. `cloth.*` lines of saved characters are ignored. Kept for what comes next: the body as round pieces that push things
  off it (`src/limbs_shell.rs`); what is in a hand is drawn by `src/inhand.rs`.
- Next: finer skin relief, face expressions and gaze, then people in the world
  (`Mover` on the ground height).

## Where the scans come from (all CC0)
- Leaves: ambientCG LeafSet002, 005, 010, 014, 016, 018, 019, 024. Conifer sprigs: Poly Haven fir_sapling, pine_sapling_small.
  `tools/make_sprigs.py` of treegen, the earlier tree program (not in this repository), laid single leaves out into sprays with normal and roughness maps.
- Debris: Poly Haven bark_debris_01, dry_branches_medium_01, dead_tree_trunk (and _02), tree_stump_01, tree_stump_02, fern_02,
  rock_moss_set_01, rock_moss_set_02, boulder_01, nettle_plant, dandelion_01, weed_plant_02.
- Bark: Poly Haven (downloaded by treegen's `tools/fetch_bark.py`).

## People in the world

`npc.rs` runs a crowd of up to 100. How somebody is drawn follows from how large they appear on the screen:

- in full (`studio.rs`): the nearest 2 to 6, with cloth, strands of hair and scattered light. 3 to 4 ms each.
- as a mesh (`npc_lod.rs`): everybody else who is near. Their own body in 27,000, 9,000 or 3,200 triangles (up to about 9, 22 and 46 m). The
  points lie on the card once, only the bones are sent, `vs_body` in `npc_imp.wgsl` bends the body and fits both feet to the slope.
- as a picture (`npc_imp.rs`): far away only, never nearer than 30 m (`NEAREST_PICTURE`) whatever the frame rate. The pictures are taken from
  the same mesh, and the two share their pixels over 5 m where one turns into the other.

The governor (`feed_frame_dt`) first has fewer people in full, then brings the mesh distances nearer (`reach`).
Shadows: a picture casts its shadow from an upright card that begins at the feet, and the wide sun map is drawn every fourth frame while people
are about. Tests: `npc_lod_same` (outline, colour, feet, shadow of mesh against picture), `npc_crowd`, `npc_cost`.

## The fighting stance

Held with LT (L2) or the right mouse button: she faces ahead, strafes, and has her hands up. `fight.bin` holds the user's three Mixamo takes (`python -I tools/moves.py --fight`):
hands up, bouncing, hands down. `Guard` in `motion.rs` plays them and lays them over the strafing from the waist up: back and head by where they point as
seen from where she faces, more so the higher up, so that the swing of the hips does not shake the guard; the arms against the chest. Legs and hips stay
exactly as they were (test `guard_over_strafing`). Anything else that needs the body (jumps, climbing, picking up, crouching, falling) takes it away.

## Hands, things and the inventory

What the player may do with things and why: `docs/HANDS_AND_BAGS.md` (the rules, the buttons, and what is still open). The code:

- `goods.rs`: the catalogue (weight, size, shape, where it is gripped), `Traits` (strength, better hand; part of the person, chosen in the creator under "Survivor"), and
  the rules as plain functions that know no scene: `way` (which hands, or why not), `fits`, `weight`, `load`. `forest` makes things out of stones and branches of the world.
- `Item.place` in `stage.rs` is the one truth about where a thing is: loose, in a hand, on the back, or in a bag. `hands::sacks` makes the visible bags follow it.
- `hands.rs`: one order at a time per person (`order(scene, thing, to)`), further ones wait. It finds where to stand, walks there, reaches, lifts, carries, puts down, changes
  hands, drags, holds on and shoves. `act.rs` still owns the legs.
- `daily.rs`: the days of whoever is played (`Scene::daily`): seven needs, food at home, crowns made and spent since midnight. `spot` finds the furniture before them that is good for something and the
  `Offer`s for it (table `CAN`, times and gifts from the cards of `worldsim/life`), `step` does what was chosen, `closes` tells the books at midnight (`What::Day`). `treeworld dayfilm <list>` films such a day.
  Test: `FAMILY=1 WORLD=<world>`, `two_test::daily_at_home`.
- `hunger.rs`: how full the player is (`Scene::hunger`), what that does to them, when they die. Only rules; `App::hunger` in `main.rs` lets the time pass, `To::Eat` in `hands.rs` eats, and `Page::Dead` in
  `pause.rs` is the end. A dead player is never saved. Tests: `hunger_`, `goods_food`, `goods_hunger`, `saves_hunger`, `bag_eating` need no files; `hands_eat` needs the assets, no card.
- `ui_bag.rs`: the inventory, drawn into any rectangle so that it also fits half a screen. It never changes anything by itself, it only gives orders to `hands.rs`.
- Tests: `goods_` (rules), `hands_` (every movement with things; prints jolts as `WORST`), `hands_sacks` (the real bags round all places), `bag_` (the inventory, pictures in
  `out/ui`).

## Bags

Three bags: sling, backpack, duffle (`bags.rs`). Each exists once and is in the left hand, in the right hand, on the back, or lies in the world (`Scene::bag_to`,
`bag_from`). Where it is follows `Item.place`. Looking through one (`Scene::bag_search`, V, cross down) kneels down and digs; a worn one comes off first and goes on again
afterwards. That takes the other hand free and ground that is not too steep; pushing the stick makes it quicker.

- `bags::step` runs before the muscles (`act::step` first) and tells the arms where to go; `bags::hang` runs after the clothes and lets the bag hang from
  the hand, or lie on the back, where they really are. Order: `step_pre_phys`, `stage::live`, `step_post_phys`.
- In a hand the bag is a solid body that only its straps hold (`strung.rs`); what moves it to
  the place where it is set down must not count as its speed, or it is thrown past it. On the back it rides on springs (`Ride`) that give 7 cm and never go into her.
- `worn.rs` fits a bag to the back once per body and clothes: how low, how it leans, and its straps as strings pulled tight over shoulder, chest and ribs.
  The straps are then carried by the bones like skin and kept outside the moving cloth; `Fit::clear` lets the back and hips push the bag off.
- Every change of place has its own movement (`bagmoves.rs`): hand to hand, on and off the back, set down, taken up. `hands.rs` says where a bag belongs (`Item.place`) and
  `hands::sacks` sends it there with `Bags::send`; only for what comes from the ground or goes to it the hands follow the movement (`Hands::led`). Two full hands change places by
  way of the ground. A bag that lies in the world has its body in `stage.rs`, its straps follow (`Bags::led`).
- **Picking up and putting down** (`takes.rs`): `Take::plan` chooses a take by height, weight and hands, finds the picture in which its hand is as low as the thing (`deep`, and `up` on the way back) and lays it on the
  floor so that this hand is over the thing; `Take::pose` plays it with the feet stepping there and back. `Do::Reach` in `act.rs` uses that as the pose and `Limbs::reach` only bends the rest. Without the file
  everything is computed as before. `tools/takes.py` writes `assets/moves/takes.bin` from the CMU database (free for anything) and Quaternius (CC0); `--tell` prints heights, `--sheet x.png` draws it.
  `Reach::snatch` is the one in passing: the legs walk on, the back is bent anew in every picture.
- **Stowing and handing over** (`stow.rs`): `Dig` follows the clock of the inventory (`Hands::chore`); `Pass` is from hand to hand; both change the place of a thing in the picture in which the hand is there.
- Every hand is held to 8 m/s and 13 rad/s against its shoulder (the arm loop in `act.rs`), the head to 9 rad/s (`Gaze::step`). `Act::ledge` smooths steps for the eye only: `high` stays exact, or walls get in the way.
- Doors: `Stage::door_there` and `door_told` give each townsman near enough to be drawn in full a door of their own to hold; a leaf whose holder is gone is let go after 0.4 s.
- Measuring movements: `REVIEW=<folder> [ONLY=take_tin] WORLD=worlds/108079 cargo test --release review_moves`, then `python tools/dev/review.py <folder> [name] [--sheet out.png]`: speeds, jolts, turns, sliding feet.
- With a bag in a hand there is no fighting stance. Climbing, jumping and falling take the arm away; the bag dangles from the fist meanwhile.
- `bags.bin` (recorded kneeling and rummaging) comes from `tools/bags.py` in the fork `treeworld-bags`. Test: `bags_in_the_world` prints how far a strap
  slips, how hard the hands jerk and how deep bag and straps get into her, for every bag and place.

## The made world (merged on 2026-12-20)

- The world is 262 144 m from side to side and closes on itself. `worldsim/` (a library of the game, and a program: `cargo run --release <seed>` there) makes it: plates, ice ages, rain, rivers, lakes, life. The maps of the world that comes with the game are in `assets/world/42`, made ones in `worlds/<seed>`;
  `landmap.rs` loads them, `terrain_h` in `common.wgsl` and its twin in `world.rs` read them and must stay identical.
- Trees: 29 kinds in `library/trees`, 16 models at a time, chosen at the start for the place (`grove.rs`; `AT=x,z` chooses another one). `stand` lets each patch of wood grow older with the
  years (`Renderer::grow`). Small plants: 24 kinds in `library/plants` (`flora.rs`, `flora*.wgsl`).
- Days, seasons and weather: `wild.rs`, `weather.rs`, `rain.wgsl`. A day takes a minute. Rivers and lakes rise up to 42 cm after long rain (`world::set_rise`, `flood()` in `common.wgsl`).
- Birds: ten kinds in `library/birds` (`birds.rs`, `bird.wgsl`); `perch.rs` finds branches they can sit on, `canopy.rs` knows how high the treetops are.
- Films without a window: `landfilm.rs` (`treeworld.exe flight | year | grow | birdfilm | looks`).
- For trying things: `DAY=1..365`, `WILD=0` (no weather, birds, passing days), `NO_FLORA=1`.
- The generators of the trees and plants are still in `D:\Dev\test\treeworld-world\library\gen`.
- The state before the merge: `backup/src-2026-12-20-before-world-merge`, with ENGINE, start, params and the finished program beside it.

- **The end of sight** (`SEE` in finf.wgsl, 128 km **over the land**, not along the ray, a little less than half the world): until 2026-12-20 the land was drawn out to 1500 km, so it stood up to five times behind itself, faint from low ground
  and plain from high up. From 0.7 of `SEE` on, `finf.wgsl` mixes the land into `sky_air(d, 12)`, exactly what `fs_sky` draws, so there is no edge. It is worked out from the size of
  the world. Counted along the ray, the land faded away under a camera high up.
- `landmap::bind` adds the maps (210 to 212) to a bind group in the combination the shader uses. A shader reads only those it needs: `hill_shadow` reads 210 alone.
- `trees_here()` picks the models only after `landmap::choose`, on the loading thread. Anything that asks for `landmap::maps()` earlier fixes the world for the whole run. Where no trees grow (sea, desert, ice)
  `grove.rs` takes those of the nearest land that has some.
- To do with the next change to the ground's shader: `land_out` (GROUND_OUT in main.rs) does not know lakes, so behind a near crest a lake more than 500 m away is found at its bed, a little too low.

### Saves (2026-12-20; `saves.rs`)
- `saves/<n>/now.txt`, plain text, all of a game in one file; the two before it are `before.txt` and `before2.txt`. Written as `new.txt`, then renamed. `Save::read` takes only a file with its last line `end`
  and a form it knows (`FORM`: raise it when older programs could no longer read it), otherwise the one before it counts.
- In it: world, place (from the middle of the world), camera, day, weather, the years the woods have grown, the parameters that shape the land, all things (loose, in hands, on the back, in a bag), what was
  taken out of the forest, the person. Not in it: other people, birds, tracks.
- Loading: the place decides the origin (`world::set_org`) and the trees (`grove::choose`) before anything is worked out; things come back when the debris is ready (`hands::put_back`, without movement).
- `high` is the height of the feet (a floor, a bridge); games without it start on the land. What was taken and which houses were searched is set in the loader (`Save::touched`), before anything is filled.
- `hunger <kcal> <hours starved>`: without that line they begin three quarters full. Whoever is loaded has at least six hours of the game left to find food.
- Each game keeps its own person. What the creator saves is for new games and for the game played last or now (`characters/last.for`, `saves::Who`).

### The dry run (`dry_run.rs`)
A whole world is loaded, entered, drawn, saved and gone on with on wgpu's stand-in device: no graphics card, about ten seconds. It finds what the shader checks cannot: bindings that do not fit, sizes that differ.
`WORLD=worlds/<seed> RAYS=0 FROM=x,z cargo test --release dry_run:: -- --nocapture`. **Run it after every change to shaders or bindings**; on 2026-12-20 a new world could not be loaded because of a fault it would have shown.
It does not show what a picture looks like.

### Watching it being made (2026-12-20; `making.rs`, `map.wgsl`, `worldsim/src/look.rs`)
- `worldsim::make` has four parts: plates (`lib.rs history`), finer and finer ground (`fine.rs`), life (`life.rs`), people (`people.rs`). After the first two it leaves `state.part` and `land.part`, and goes on
  from there if it was stopped. `world.json` comes last: a folder without it is not a world yet.
- `Watch` hears how far it is, can stop it, and gets a `Moment` (1024 x 1024, ready for the screen, drawn by `look::draw`) about three times a second. `making.rs` lets one go over into the next.
- About 120 of them are kept in `making.bin` (and 31 of the people in `making_people.bin`) (BC1, 0.5 MB each). While a world is loaded they pass by along with the loading; once it is loaded, at most 2.5 s are added for the end of the story.
- The game can read one world per start (`landmap::choose`, then `maps()` once). `WORLD=<folder>` goes before the choice of the start screen.

### People (2026-12-20; `worldsim/src/people.rs`, `people/*.rs`, `names.rs`, `people.html`; where it is going: `docs/PEOPLE_PLAN.md`)
- The fourth part of making a world: from the first settlers (1727, `FIRST`) to New Year of the year in which the game begins (`TODAY`, 1890 for now). It reads only the files of the finished land, so a world of before can get people as well: in `worldsim/`,
  `cargo run --release people <folder>` (one minute until 1890, five to nine until 2026; adds its files, changes none). The land is written with `world.part`, which becomes `world.json` when the people are done: stopped in between, only they
  are made again. If anything goes wrong with them the world is finished without people.
- `Sim::year` is one year: `hardship` (bad harvests, fire, floods), `spread` (sickness, day by day), `deaths`, `weddings`, `births`, `moves`, `ships`, `settle` (a group founds a new place), `empty`, `roads`, `work`.
  `count` works out how many a place can feed (`room`): fields within 3.2 km, fish, and for the city whoever works for people elsewhere (`grows.rs`).
- Years are counted from 1 inside; `book::ad(day)` and `said(year)` give the one people read (1727 and later), `book::year(day)` the one counted from 1.
- Every person has a day for everything (`busy`: the next thing comes after the last). The same seed gives the same people, on any number of threads: whoever leaves something to chance throws the dice of somebody (`Sim::dice(what, key, year)`). Keep it so.
- One region: the place where a town does best (fields, a river or the sea, level land) not too far from the start. In it one city and some ten villages.
- Paths (`link`): the easiest way on foot over a grid of 256 m, cheaper where somebody has walked before; so they join by themselves.
- **Work** (`trades.rs`: the wares and kinds of business with all their numbers; `work.rs`). Once a year: who takes over from whom, who stops, then `market` (what every place needs, makes and sends along its
  paths; prices move towards what is missing), `sizes` (profit, so more or fewer people, or the end), hiring, and new businesses where a price is good. Change numbers in `trades.rs` only, then read the shares
  of work in the report: about 45 % on the land at first, 5 to 8 % in 2026.
- **Sickness** (`ills.rs`): `GERMS` has how each is passed on (home, work, school, street, road), how long until it shows, how long it lasts, whom it kills, who is safe afterwards. `spread` goes through the days
  on which somebody is ill; each case keeps who gave it, where and when.
- **Where everything stands in the villages** (laid out when the last year before the game is over, so it changes nothing that happens; the city has its own, below). `ground.rs` is the exact shape of the land, the one the game stands on (`world.rs` only passes it on): whoever
  builds asks it, not the coarse maps. `roads.rs`: each piece of a path finds its way on that ground (`walk`), is cut where it crosses water (`cut`: a bridge up to 150 m, else a ferry; `one_water` counts pieces
  that hang together as one). `town.rs`: streets along those ways, houses in rows at them, `Taken` keeps them off one another, off streets, paths and water; `faults` and `report` count what went wrong: 0 of each.
  Whether a way is dry is asked every quarter of a metre (`Land::dry`): a brook is 4 to 6 m wide and a step of a street 26 m, so a few places on it miss the water.
- `book.rs` reads people.bin and writes the pages (person, home, place, business, sickness, work, all). `worldsim tell <folder> person 60000` prints one. The map in the game only sets and draws them.
- `people.bin`: 16 numbers (the first is its form, `MAGIC`: raise it when what is written changes, then worlds of before get their people anew), words as JSON, then columns of 4 bytes (`write` in people.rs, `Book::read`). `people.html` holds the same and reads it in the browser. `report` counts what does not fit together
  (children older than their mothers, partners under two roofs ...): it has to say "everything fits together".
- In the game `Watch::looks` asks for a picture of every year and `Watch::wait` lets the window keep up. `making_people.bin` has every tenth for the loading screen. With somebody watching, up to eight
  sicknesses are shown in twelve pictures each.

- **Where the next thing goes.** Each of these has one place, and nothing else has to know of it:
  - something to make or to sell, or a kind of shop: a line in `WARES` or `TRADES` (`trades.rs`; worlds of before are made anew then); how much room its people need in the city and in what kind of house it may be: `per` and `suits` in `city/rooms.rs`.
    It finds its rooms or its lot by itself then, in every year.
  - a job with its work, dangers and how one learns it: a card, a file in `worldsim/jobs/` (`docs/JOBS.md`), no code.
  - a sickness: a line in `GERMS` (`ills.rs`). A kind of building: a number and a line in `size` (`city/build.rs`), and whoever asks for it (`rooms.rs` for work, `build.rs` for homes, `renew.rs` for what belongs to all).
  - something that happens to people every year: a step of its own in `Sim::year`, in a file of its own like `fires.rs`; what it leaves goes into `news`, `events`, `deals` or `lives`, and `book.rs` tells of it. What it has to remember is a field of `Sim`, named in `keep.rs` too.
  - something the player does: whatever somebody decides about their own life is an act of the family line (`What` in `lineage/acts.rs`, see there); what is done to others goes into `did` or `fell`, or a list beside them (`living.rs`).
  - whatever cannot be: a line in `sane.rs`, which holds a finished world against it.

### The city (2026-12-25; `worldsim/src/city.rs`, `worldsim/src/city/`, `people/grows.rs`, `people/settled.rs`)
- **What hangs on what.** `city.rs` is the finished plan as everybody else reads it (`city.bin`: streets, crossings, buildings, units, areas). `city/` is the town as it grows, a part of the simulation (`Sim::town`, kept in `living.bin`):
  it knows of ground, houses and rooms and nothing of people. `settled.rs` lies between the two: who needs a roof or a workshop asks it, it asks the town, and a home or a business gets a room.
- **For the simulation the city is one place** like a village is one. Only where something stands is different there: `Home::plot` and `Firm::plot` are the number of a room (`town.rooms`) and not of a plot (`in_town`, `in_rooms`).
  A business can have several rooms (`town.firms`). A home is one record from the day its house is built until that house comes down, whoever lives in it.
- **Why it grows** (`grows.rs`): what the land and the ways out allow it to sell elsewhere (`BUYS` by year, times harbour, railway, motorway, ore, fields), how many that employs, and how many live off those (`mouths`). Is there more work than
  people, ships and trains bring some; is there less, they go. The railway comes from 1839 on, the university from 1866, the motorway from 1960, as soon as there are people enough for them.
  What the country buys in each period is given (`BUYS`), and with it the rough size of a city of our time; how much of that one gets, and when, is for its land, harbour, railway and motorway to say.
- **Where** (`lay.rs`, once at the founding): the easiest ways out to all sides over the land, a market where they meet, the old town inside its wall round it, villages along the roads and ways between them that become the ring road; then for later the
  line of the railway and the motorway, found on the land like the roads. `quarter.rs` opens the ground between them when it is needed, what lies nearest along the roads first: old ones with crooked lanes, later ones in blocks, estates with cul-de-sacs, works at
  the railway. A quarter gets its streets when the first house is built in it. `net.rs` holds streets and crossings; `faults` there says what crosses what.
- **Everybody who drives gets everywhere and away again** (`flows` in show.rs; `City::cut_off` finds what is left, and `faults` names it). There are one-way lanes from 1925 on, and only where that cuts nobody off; before that all go both ways. Where the
  streets of the old town become footways in 1974, those stay open without which something could not be reached. No street crosses the motorway on the level: it ends before it on either side, and where that would cut something off one gets onto it. `parks`: room to stand at both kerbs, for carts first and for cars later.
- **Fire** (`fires.rs`) goes from house to house: far among timber and thatch, hardly ever later. What the news tells has burnt: the homes are gone from the books and the city, and who lived there looks for others.
- **What is built** (`build.rs`: the forms with sizes, years and storeys): along the front of a block, by what is asked for: a home, so many rooms for a business, a school for so many children. `renew.rs`: when the ground of a house is worth more
  than the house, it goes, those in it look for something else, and the larger one goes up (`House::after`, `why`; `Got::Razed` in the books).
- `show.rs` makes the `City` of any day out of it: what stood, how the streets were paved and how wide, who had which unit. `Sim::plan_of(today)` is that with the people in it. `plan_wrong` holds the two against each other: 0 of each.
- **Look at it:** in `worldsim/`, `cargo run --release plan <folder>` draws `plan.png` and `plan_middle.png` from `city.bin` and says what is in it. `plan <folder> <out> rough 1900` lets a town grow on that land by rough numbers in seconds, without
  people: for work on streets and houses.

### Any year can be today (2026-12-25; `worldsim/src/people/living.rs`, `keep.rs`)
- `TODAY` in people.rs is the year on whose first day a game begins if nobody says another one. For one world: `worldsim::make_until(seed, 1800, ..)`, `people::until(folder, .., 1800, ..)`, or `TODAY=1800 worldsim people <folder>`.
  A world whose files have an old form is made again until the year it had (`book::year_of`). 1735 is the soonest, there is no latest.
- **Nothing in the rules knows when the game began.** They go by the calendar (`YEARS`, 299: until then the curves are given, after it their last value holds; no new villages and roads after that), so the years before the game and those in it are the same thing.
  A world made until 2026 and one made until 1800 that lived on until 2026 have the same people, events, businesses, rooms and streets. What can differ is where a house in a *village* stands: plots are laid out with as much room as is known
  to be needed on the day it is done, and what comes later goes to the free ones (`Laid::later`; it lays out villages founded since as well, with their roads).
  Whoever adds a rule keeps it that way: ask for the year, never for the beginning of the game; throw dice by the key of somebody (`Sim::dice(what, key, year)`), never by how many there are.
- **On the disk** people.bin, lives.bin and city.bin show the morning of the first day. living.bin is everything the simulation knows on that morning, the town included (2 MB in 1800, some 60 MB in 2026). `worldsim on <folder> <year>` lets a
  world live on and writes all of them anew for that year.
- **The job cards may change** while somebody plays: the names of all cards, works, things and marks stand in front of what hangs on them (`Named` in lives.rs), and what has another number now is found by its name; what is gone drops
  out. Kinds of business, wares and sicknesses may not (`form` in keep.rs): with others living.bin cannot be read, and the world is made anew. Whoever adds a field to the state raises `LIVING`.
- **While it is played** (`Living`): `read` a world; `book(day)` is everything on the morning of a day, `city()` the streets and houses of it; `did` and `fell` are what the player did and whom he killed. It works a year out as a whole and shows as much of it as
  has been. `goes_to(year, &mut |passed| ..)` lets years go by, tells of each and can be stopped after any of them. `write(file)` keeps it as it was on the last New Year and `Living::of(file, ..)` goes on from there: so a game that has come far
  need not live through it all again when it is loaded.
- **For the family line:** `year()` is the year that has begun, `new_year()` its first day in the days of the books. Whoever is to decide more in the books than `did` and `fell` do adds it beside those two: they are lists that `goes_on` looks into on its way through
  the year (`Lives::deeds`, `Lives::falls`), and that is why a year with them comes out the same twice.

### The family line: who one is in the books (2026-12-25; `worldsim/src/lineage/`, `people/fallen.rs`)
- **Whoever is played is one of the people in the books**, real like everybody else. `Books` (`Sim::line`, kept in living.bin) has a list of them, `held`, with one or two in it; `Line` is the same seen from outside, a list with an entry
  for each player (`now`), every life so far (`lives`) and all that was done in them (`acts`). For those in `held` the yearly rules do not decide what somebody decides for themselves: marriage, children, work, moving, houses. Everything that
  comes to people comes to them too, by the same chances. Nobody under 21 is played or shown on the way there.
- **What the game asks the core** (`Played` in line.rs; every question works the year out, so ask from a thread of its own):
  - *Who am I?* `Played::begins(living, how many players, day)` finds somebody real of 21 with next to nothing. `line.now[player]` is `Plays(person)`, `Waits(child)` or `Unborn`; the number is the one the `Book` uses.
  - *What have I done?* `does(Act)`, and `would(act)` says beforehand whether anything would come of it, and if not, why. `morning(day)` takes the place of `Living::book`: the same book, and what threatens whoever is played. `next_stop(day)` is the next day on
    which something happens that they would want to know of: until then time can be let run.
  - *Who comes after me?* `after(person, day)`: the will first, then husband or wife, then the children, the eldest who is of age before the others. An empty list: everything would be lost.
  - *What happens when I die?* Send `Dies`, or let the books do it (nobody who is played dies in the books without a warning, `Omen`; `Heeds` does something about it). The next `morning` has settled it: `line.now` says as whom one goes on,
    and that person has all of it. `goes_on_as` takes another one of those who were in line. If the heir is a child (`Waits`) or there is nobody (`Unborn`), `waits(player, ..)` lets the years go by until somebody of 21 can be played;
    `grew_up` tells of those years, `family_book` of every life there ever was.
  - *Saving:* `Line` as text (`to_string`, `parse`) goes into the save, and `keeps(folder)` writes the world of the last New Year. `goes_on` reads both. Even with only the first world and the text it comes out the same.
- **How an act gets into a year** (acts.rs, mod.rs): the year is worked out as if nothing had been done; on the morning of an act what it changes is taken back (`taken_back` in fallen.rs, the same that a murder does) and the rest goes on from there.
  So no morning that has been changes afterwards. Where nobody is played not one byte of the world is different (`a_world_nobody_plays_in`).
- **Money:** the line only moves money from one to another, through `moves_money` in acts.rs, and nothing is lost or made on the way (`Books::odd` counts, the tests look). That is not true of the world as a whole: the books put savings aside and
  take the costs of living off without asking where it goes. For that a ledger is needed, and there is none yet.
- **To add something somebody can do:** a line in `What`, its word in `Display` and `FromStr`, and an arm in `Sim::act` that refuses with a reason or does it. **A ledger joins on** at `moves_money` and `purse_on` (who has how much on a day), and at
  `bequeaths` in will.rs for what somebody owes; **ways to earn money, honest or not,** are more lines in `What`.
- **To try it:** in `worldsim/`, `cargo run --release -- line <folder> play` is the whole of it in words, one line in, a few lines out (`help`); it goes on where it was left. `line <folder> <number> <years> <players>` lets somebody play by simple rules
  and says what cannot be. Tests: `lineage`; `asked_as_the_game_does` needs WORLD=.
- Missing: the window of the game knows nothing of it yet.

### Towns in the world (2026-12-20, 0.8.0; `towns.rs`, `homes.wgsl`)
- `towns::load` runs before `landmap::load`: it reads people.bin (or makes the people again, `book`) and works out what stands today, with heights from the land (`Solid`: walls, roof; a bridge: a sloped deck). 0.2 s.
- **Drawn** (`Homes`): one instance per house or beam, the shape comes from the vertex number, doors, windows, tiles and planks are painted by `fs_home`. Sorted in squares of 1 km, each one draw; seen up to 8 km. The same
  shapes go into the cascades and the close range maps of the sun. For the rays: two shapes (box, roof) stretched per house, the nearest 384 in the same structure as the trees, with their colour in the custom
  number (`TAG`; `home_side` in rays.wgsl gives the side that was hit by the number of the triangle).
- **What keeps clear of it**: `towns::pack` writes streets, paths and houses into further layers of the map of life (`lw_m`, binding 212), by squares of 32 m. `built(xz)` in common.wgsl reads it: how far the next street
  and the next wall are. `cell_tree`, `flgen`, `pgen`, `ggen` leave them free, `sbake` puts trodden earth there. The ground's own programs do not call it, so they need not be compiled anew.
- **Solid**: `top`, `out`, `hit` are asked by stage.rs for feet, bodies and the camera; `near` gives the walls to the physics (`set_walls`). All of them look only at the square of 32 m one is in.
- Checks: `towns_stand` (WORLD=, no card) holds walls, card and list against each other and looks for bridges under water; `OUT=<folder> homes_by_hand` draws four pictures on the processor.
- Missing: fields, graves, light in the windows. A house far away is a painted box, nothing cheaper exists yet.

### The city (`downtown.rs`; drawn from `city.bin`, which the world maker writes: `worldsim/src/city.rs`)
- Everything follows from one `City`: nodes, streets, lots with their use, year and storeys, areas, the year it is. A world without a `city.bin` has only the towns above, and nothing changes for it.
- **Who asks whom**: `worldsim/src/laid.rs` says how the streets lie (crossings, lanes, stop lines, lights); the picture and the traffic both ask it. `streets.rs` makes the ground out of that, `stands.rs` what stands on it,
  `facades.rs` the buildings from outside, all on the processor and once. `downtown::Town` holds the result for everybody, `Drawn` is the same on the card, `Eye` is what one camera sees of it.
- **By its year**: `streets::paving` (earth, setts, asphalt), `stands::lit_by` (oil, gas, arc lamp, today's), and in `facades.rs` a building looks like the year of its lot, with what was changed since. Pictures in other years: `treeworld look city1890_street_13`,
  and with a finished world `treeworld look plan_street_13 out.png --city <folder with city.bin> --land <world folder>`.
- **Underfoot**: `Town::top`, `out`, `boxes`, `floor` answer feet, bodies and the physics; `downtown::ground` is how high one stands anywhere, with or without a city. Whoever puts somebody down asks that, not the land.
- **What towns.rs leaves to it**: who lives or works on the city's ground gets no house of their own there (`towns::alone`).
- **Where to add**: a thing beside a street: a `Kind` and its shape in `kit.rs`, a place in `stands.rs`. A sort of building: `Build` in `city.rs`, then `style` and `build` in `facades.rs`. A material: `surfaces.rs`.
- Checks (none needs a card or a world): the tests in each of these files; `WORLD=<folder>` runs those with real plans as well.
- Missing: bridges over a motorway (no street crosses one, `City::faults` would find it). The city is read once, with the world: a game that runs does not take another one.

### Vehicles and traffic (2026-12-25; `roads.rs` puts it together; the plan: `docs/CARS_AND_TRAFFIC.md`)
- **Who knows what.** `cars.rs`: which sorts there are and in which years (a `Make` is one number). `carform.rs`, `carold.rs`, `carbig.rs` make their shapes, `cardraw.rs` and `cars.wgsl` draw them; the shapes are kept in `cache/vehicles.bin`.
  `drive.rs`: a car with an engine (`Rig`); `horses.rs`: a team; `steer.rs`: somebody at the wheel of either (`AtWheel`), and doors and seats. `fleet.rs`: where every vehicle is in this picture; feet, cameras and drivers ask there.
  `worldsim/src/lanes.rs`: lanes, turns, lights and the ways through the city; `traffic.rs`, `traffic/`: who drives where at what hour. `ride.rs`: the camera and the keys of whoever sits in one.
- `roads::step` runs once in every step of the world, before the people. The traffic goes by the clock of the people, and the lights that are drawn by that of the traffic (`lamps::set_round`).
- One a player takes is taken out of the traffic (`Traffic::takes`), and given back when it stands (`gives`). One that is hit hard is a `Loose` until it rests.
- `treeworld townfilm <list>` with `drives` or `seat` at the end of a line films a drive: `Guide` steers by lanes and lights. HOLDS=1 says what lies in the card's memory.
- The sound of them is in `sound.rs` (`motors`): five voices that go on, and what bangs once (`roads::Bang`).

### Shops of the city (`shops.rs`)
- Behind every shop front of `facades.rs` lie a sales room and, where the building is deep enough, a store room. `towns.rs` has each shop as a house of its own (`Solid::shop`), so doors, hands, those who work there, goods and the saved game know it like any other house. Plan and furniture are made when somebody comes near.
- What it sells follows from its sign (`Front::wares`), and the sign from the firm of the book. `stores.rs` puts the goods on the shelves. One takes them; nothing is paid yet, as everywhere in the game. What was touched is saved with the whole shop.
- **Where to add**: a sort of shop: `Wares` and a name in `SIGNS` (`facades.rs`), and what it sells in `stores::wares`.
- In the back wall are doors to the stairs or the stores of the house (`Front::back`, set by `within::fronts`).
- Missing: paying.
- Check: `one_walks_in_and_takes_something`, every shop of six years.

### Flats, offices, stairs and lifts (`within.rs`, `indoors.rs`, `inside.rs`)
- `within.rs` lays out a storey: walls, rooms, doors, stairs and lift, from the shape of the house alone (`Shape`), the same every time. What is a shop's on the ground floor belongs to it by number (`FRONT`). `rooms_for_everybody` and `every_room_can_be_reached` check all sorts of houses.
- `indoors.rs` makes a place out of it (a flat, an office, the stairs): plan and furniture, in the words of `houses.rs`. In `towns.rs` each is a `Solid` of its own behind the houses, with a `Flat` that says which storeys of which lot it has; `A_FLAT` is its shop number.
- `inside.rs` makes them when somebody is near, a whole storey at a time, and moves the lifts (`ride`). `downtown.rs` leaves the drawn outside open where there are rooms (`open`, bits `ROOMS_IN` and `SHOPS_IN` in `facade.wgsl`).
- Townspeople: `paths::way_out(k)` is the way from a flat to the street. Tests: `down_from_the_flats`, `from_the_street_to_the_ninth_floor`.
- To look at one: a film (`townfilm`) with a room of `houses::ROOMS` as the spot. `SMALL_CARD=1` takes the second graphics chip.

### When things were in use (`times.rs`)
- One table: from which year a thing is in ordinary use, from when it gets rare, when the last one goes, and what stands in its place before or after. Goods (`stores.rs`), furniture (`houses.rs`), yards (`yards.rs`), streets (`stands.rs`) and roofs (`facades.rs`) all ask it. Nothing comes or goes within one year.
- The year is that of the city, else of the book of the world (`towns::year`). A house somebody has touched keeps the year it was filled in (`Stores::kept`, in the saved game).
- **Whoever adds a thing gives it its years there.** `everything_has_its_years` fails for a name without them and prints which. It asks the whole catalogue where `library/things` is, and otherwise the names in the code and in `docs/LIVING_WORLD.md`; then it says SKIPPED for the catalogue.
- Models the library has none of yet. Whoever makes one adds a line to `TIMES`, puts its name into `NAMED` (`houses.rs`) and asks for it in `furnish`; the thing it follows gets its last year and names it as `instead`:
  - kitchen: a cooker of today (gas from about 1900, electric from the 1930s; until then the iron `stove` stands in 2026 as well), a hand pump at the sink (until water came into the house, about 1880), an icebox (about 1860 to 1945, before `fridge`), a sink of today with a tap (from about 1930, after `sink`);
  - others: a milk can and a milk carton (before and after `milk_bottle`), a wooden tub (before `bath_tub`), loose hay (before `hay_bale`), a carton box (after `crate_box`), corner stones (before the iron bollards, made by code in `kit.rs`).
  - The open hearth is made of parts (`homely.rs`).

### Houses inside (2026-12-21, 0.9.0; `houses.rs`, `inside.rs`, `rooms.rs`, `rooms.wgsl`)
- `houses.rs` turns the size, the trade and the number of a house into a plan: rooms, doors, stairs, windows, furniture. Nothing is stored; it takes under a millisecond. Windows and the front door are where `homes.wgsl` paints them.
- `inside.rs` keeps the plans of those near somebody, says what is solid in them, and moves the doors. `rooms.rs` draws the nearest 64 out of their parts; the others stay the painted box. Both use the same paint.
- From above, the house she is in is opened (`cut2` in rooms.wgsl): the roof and the storeys over her go, walls she stands behind sink to table height. The eye and the shadows are told by the same numbers.
- `things.rs`: the models of `library/things` (`tools/things.py` packs them), 42 pieces of furniture and 95 things, all drawn by `rooms.wgsl`. `goods.rs` has weight, size and hands for those that can be carried.
- `stores.rs`: what is in a cupboard, by room and trade, from the number of the house. A container is a thing of the stage that nobody takes away (`Place::Stands`). A house where something was touched goes into the saved game whole.
- Checks: `houses_can_be_walked`, `houses_can_be_entered`, `ways_can_be_walked`, `houses_hold_things` (WORLD=).

### The townspeople (2026-12-21, 0.9.0; `folk.rs`, `paths.rs`, `settle.rs`, `ui_talk.rs`, `worldsim/src/people/folk.rs`)
- **The plan comes first**: from their work, age and home everybody has a day (`Town::plan`), so where somebody is follows from the hour alone (`Dweller::now`). Only those within 78 m get a body, at most 34, and only adults.
- A thread (`Errands`) chooses the seat or bed, finds the way (`paths.rs`: a grid of 10 cm in the rooms, streets outside) and makes the body with its hair, clothes and pictures. The main thread only takes over what is ready.
- `settle.rs` sits them down and lays them down: the bones end exactly on the seat. Seated people are not in the physics.
- **Physics** only for those the player could run into: three of them within 4 m, more if somebody falls. The rest walk by their feet alone. The legs, skins and hair of all are worked out on all threads (`worldsim::each`).
- **Friends and feuds** are not kept: `Book::bond` works them out from the two of them, the same from both sides. What somebody says is written in `worldsim/src/people/folk.rs`, the panel is `ui_talk.rs`. The save keeps the hour
  and what those the player met think of them.
- A day has 24 hours of 150 s (`HOUR`), the sun goes with it. Debug: people off, sun off, the hour.
- Checks: `town_day`, `town_lives` (PLACE, HOUR, SECS, SAY), `people_sit_and_lie`, `talk_panel`; in worldsim `people_talk`. About 5 ms a frame with 30 people about, on 16 threads.

### Animals (2026-12-21, 0.9.0; `worldsim/src/beasts.rs`, `beasts/*.rs`, `fauna.rs`, `beastfar.wgsl`; the rules and results: `docs/ANIMALS.md`)
- The last part of making a world: 300 years in steps of half an hour, about 150,000 animals one by one. `beasts::make` writes `animals.bin`. In `worldsim/`, `cargo run --release animals <folder>` does it for a world of before.
  It uses the numbers of people.bin: make the animals again whenever the people are made again.
- `fauna.rs` puts those of the patches within 1.4 km into the game with their number, kind, herd, age and sex. They stand near the houses if they are farm animals. A world without the file has animals by climate (`MANNERS`).
- `think` and `one` are what they do: graze, go with the herd, flee, stalk, chase, feed. Each has its own `fit`; hunters choose who runs badly, cats creep close and give up soon, wolves run longer. `beasts_live` (WORLD=) counts how hunts end.
- Those who die while somebody plays are kept by number in the save (`gone`).
- The models are read and given to the card on a thread of their own.

### The map of the people (2026-12-20; `atlas.rs`, `atlas.wgsl`; the land: `worldsim/src/people/map.rs`)
- M opens it. The first time a thread reads people.bin and `map.bin` (the land without people, 4096 x 4096 in BC1, and the light on it); a world without them, or with older ones, gets them then (`people::run`).
- One instanced quad per shape (`Shape`: from, to, size in metres and at least so many pixels, from which day until which, colour, form). What stays where it is lies in one buffer: rivers with the widest first,
  paths, streets, houses; the card itself leaves out what is not there on the day that is shown. Dots, fields, sick people and lines are put together for every picture (0.1 ms).
- Close up the water's edge comes from the heights of the world (`edge`), not from the picture. Homes and businesses show from 18 m a pixel on.
- The words are set once per page (`set`, `flow`); clickable is what has a `To` or a day. "Go there" sets `visit`; main.rs puts the player on a street there (`towns::arrive`).
- `OUT=<folder> WORLD=<folder> cargo test --release atlas_by_hand` draws fourteen views on Windows' own renderer (the processor, never the card). Look at them after changing anything here.

## The building kit (`build.rs`, `build.wgsl`)
What a building is made of is worked out in one place, from its `houses::Inside` and size:
- `openings`: windows, front door and business board, wall by wall. `homes.wgsl` paints the far house from this list, `houses.rs` cuts the holes near by from it.
- masses: walls, roof with gables, chimney, bridge planks. `build.wgsl` makes their triangles (picture, cascades, close sun map); `towns.rs` gives walls and roof their ray shapes.
Collision still uses the walls' rectangle and the roof (`towns::Solid`): a piece that sticks out past them has to be added there.
To add a shape: a number in `build.rs`, its triangles in `mass_point` (`build.wgsl`), its ray shape in `towns::ray_shapes`.

What walls and roofs are made of is in `walls.rs`: eight materials (brick, plaster, boards, stone, slate, tile, thatch, tin), read with relief by `stuff_at` in `homes.wgsl`, picked from the colour a building already has. Scans: `python tools/fetch_walls.py`, then `tools/bake_walls.py` -> `assets/walls`; without them plain substitutes are made at start.

## Test pictures (`treeworld look`; `look.rs`, `look.wgsl`)
Small fixed scenes drawn on the processor (apt `mesa-vulkan-drivers`), with no asset file. The same build gives the same bytes.

    treeworld look street_eye_13 out.png       <scene>_<view>_<hour>
    treeworld look all <folder> [--only text]  every picture, one process each
    treeworld look compare <a> <b> [out]       before and after side by side (files or folders)

Scenes `street`, `trades`, `square`, `interior`, `people`; views `above` (the normal camera), `wide`, `eye`; hours 08, 13, 19, 23.

Real: `homes.wgsl`, `rooms.wgsl`, the ground with `built` in the land cache (`site.rs`), the sky, the sun's shadow maps, SSAO, bloom, `post.wgsl`.
Not real: the ground materials and furniture are made up, people are featureless figures in the colours of their clothes, the land is flat,
and there is no far land, forest, water, grass, cloud, mist or rays.

## Pictures on the card (2026-12-21, 0.9.0; `tex.rs`, `fsr.rs`)
- `tex::blocks` puts block-compressed arrays on the card; `tex::bc7` (mode 6, about 18 ms for 2048 x 2048) and `tex::bc4` make them on the CPU.
  Birds, animals (`Kind::make` in birds.rs), plants (flora.rs) and the AO atlas of the trees are always compressed (colour off by about 1 of 255,
  normals by 1 to 4). The tree albedo and normal/depth atlases only with Textures = Half: thin branches smear visibly in BC7.
- Textures = Half (`tex::HALF`, from `settings.half` or env `TEXTURES=half`) leaves out the first level of the ground materials, props and rooms,
  and `SHEET` in common.wgsl becomes 1024 (`shader()` replaces it). About 1.3 GB less.
- `MemoryHints::Manual` with blocks of 32 to 64 MB: wgpu's default blocks left a lot held and unused.
- When FSR opens the card it also asks for `VK_AMD_memory_overallocation_behavior` (ALLOWED): with another program on the card (a music model held
  3.7 GB) the driver moves things to system memory instead of failing. With the built-in upscaler the card is opened the usual way, without it.
- Measured with the film copy (1080p, rays, from above, 17 m): whole game 6.28 GB used at Full, 4.43 GB at Half. Biggest: land cache 578 MB,
  ground materials 546 (Full), albedo atlas 444 (Full), tree for rays 246 to 299, prop views 175, relief cache 171, flora views 153.
- Frame on the card in the largest town at noon, from above, 17 people: 44 ms. Grass cells + cull 9.2, close range shadows 7.2, rebuild over
  time (FSR 4) 7.1, player and people 5.9, ground 4.3, caches + sea 3.2. At night (4 people outside): 35 ms. Not worked on yet.

## Compiled shaders (`pipes.rs`)

- Every pipeline is made with `render_pipe` / `compute_pipe` (trait `Keeps`), never with wgpu's own calls: so it is kept in `cache/<card>.bin` and does not have to be compiled at the next start.
  The file may be deleted at any time; a new driver starts it again. `NO_SHADER_CACHE=1` does without it. What takes longer than 0.25 s is named on the console.
- The big shaders of the scene are compiled on threads of their own from the first moment of the program (`Early` in main.rs), before a world is chosen: they know nothing of it. The ground
  is waited for at the very end of loading. Before 2026-12-20 everything else waited for it at 18 %.
- The driver does not hand out what is in a cache while it compiles into it: the two versions of the ground have files of their own, and saving runs on its own thread.
- **The driver puts every function in at every place it is called from.** The land worked out from scratch (`terrain_h`, 4400 expressions) stood in the ground 43 times, as what to do where the
  land cache ends: 264 000 expressions, 150 s to compile. Now the ground reads the window's height map there (`GROUND_OUT`): 91 000 expressions, about 40 s.
  `WEIGH="terrain inland" cargo test --release programs_weigh -- --nocapture` counts this without a graphics card and names the functions to blame (`WEIGH_FILE`, `WEIGH_AT` for other programs).
- Legs while a bag is fetched, set down or looked through (`bagmoves.rs` stooped, `bags.rs` step): knees turn through `act::swing` (`Bag::knees`), the feet come back to where the standing
  pose has them by now, and at the end of a movement the real elbow is handed on (`Bag::bow`). A held bag is moved aside by a leg at 5 m/s at the most (`strung.rs`).
- Hands count as busy (`Hands::idle`) until a bag that has just arrived is booked to them, one picture after its movement: orders wait until then. `hands_sacks` fails if a knee or a foot jumps.

### What has to fit together (found on 2026-12-20, after two changes had been merged)

- `Later` in main.rs sets up the big shaders; its settings belong to the shaders. `vs_tiles` (ground) makes **strips** of four corners, `fs_sky` is drawn **last** and only where nothing stands
  (`CompareFunction::Equal`). With the old settings the sky covers the whole land and half of every tile of ground is missing.
- What rays can hit comes as two lists, 120 the trees and 121 the people. Shaders that ask for one only: `landmap::bind` leaves the other out.
- The AMD driver keeps compiled shaders apart by the **name of the program**: a test started as another .exe does not warm up `treeworld.exe`. After changing a shader:
  `target/release/treeworld.exe looks out/one_look.txt` with the game closed (about 90 s, the ground alone 73 s); the next start of the game then takes the short way.
- SOFT=1 and RAYS=0 do not reach the ray tracing shaders, and no test looks at the picture: after work on shaders make that start and compare `out/look_start.png`.

### Small plants far away (2026-12-20; `flora.rs`, `floracom.wgsl`, `floraimp.wgsl`, `florabake.wgsl`)

- Every kind in `library/plants` gets its impostor at each start (0.2 s): 64 sides of 96 x 96 texels, colour and coverage, and at half the size normal, depth and petals. Kinds that
  flower have a second picture without blossom, kinds with `bare.rgba` one without leaves; the day of the year mixes them. A new plant needs nothing more than its folder.
- The plant is stretched until it fills a ball, so a flat heath and a tall reed both use their whole tile. The shade a plant has within itself is baked in (`fs_fdown`).
- Full mesh up to `fl_near` (9 times its radius, large shrubs 11 times and up to 60 m), then the impostor, at once for the view. `far.bin` (crossed cards) only casts shadows now.
- Where they stand: four grids, each with cells twice as wide as the one before. A wider cell shows the plant of one of its four finer cells, the very same one at the same place, so
  far away there are fewer, never others. Small ones reach 490 m, large ones 1240 m; each ends at a distance of its own, so no edge shows.
- Depth: the quad's own, its lower corners at the ground in front of it. No depth is written by the fragment shader, so what is hidden costs little. Two passes: cover, then light.
- Cost on the RX 7700S at 1286 x 724: 0.04 ms more for picking, drawing within 0.2 ms of what the crossed cards took.
- Seen from high up (100 m and more) the small ones are too thin on the ground to hide the soil.
- How many there are: `FL_KEEP` in floragen.wgsl (0.70 since 2026-12-20, the user wanted less; reeds and water plants are all kept) and `PLANT_KEEP` in propsgen.wgsl for the ferns
  and herbs among the debris. Constants, not sliders: one more row in `params.rs` makes every shader compile again.

## Places far from the start (2026-12-20)

- The world is 262 km wide and a 32 bit number is only 1 to 8 mm fine between 8 and 131 km. So everything seen is placed by its way **from the camera** (`g.vp_rel`, `g.cam_lo`, `to_clip`,
  `world_of`, `rel_at` in `common.wgsl`), and whatever repeats in fine detail counts from `g.org`, a place near the camera. A plain world coordinate is for looking things up only.
- What the processor simulates (people, bags, items, birds, cloth) counts from `world::org()`, which follows the player (`App::recentre` in main.rs). `to_abs` / `to_local` change between the two.
  Whoever keeps a place of his own from frame to frame needs a `recentre(by)` and has to be called there.
- `cargo test --release programs_are_sound` reads every shader without a graphics card, and compares the size of the shared blocks. `BINDINGS=1` lists what each entry point binds; compare that with
  the bind group by hand, nothing else does before the game starts.

## Flocks (2026-12-20; `flock.rs`, `flock.wgsl`)

- Only the leader of a flock is simulated (half a second at a time, on the processor). `place()` in `flock.wgsl` works out from a bird's number and the time alone where it is: cloud (swallows, robins),
  wedge (mallards, herons, storks), loose (gulls, ravens, macaws), circling (storks, eagles). Nothing is kept between frames. Up to 131,072 birds in 96 flocks.
- `cs_flock` sorts those in view into three lists by how many pixels they span: over 130 the middle mesh, over 30 the small mesh, both with 16 ready-made poses of a beat and one of gliding; below that a picture.
- The pictures are baked at each start on the processor (0.5 s for ten kinds): 64 sides x 8 moments of a beat + gliding, 32 x 32 texels, colour and normal. Birds are the same left and right, so half the
  directions are enough. `far.rgba` of the library is not used: it shows no bird from straight below.
- Which kinds fly where and when: `flies()` in `wild.rs`. `FLOCKS=0` starts without wild ones. They keep 14 m from the player and stay over the crowns; they do not land and cast no shadow yet.
- Tests without a graphics card: `flock_pictures` (`SHEET_OUT=file.png` writes one sheet), `flock_leaders`.

## Start (2026-12-20; `front.rs`, plan in `docs/START_FLOW_PLAN.md`)

- `Front` draws splash, start screen, settings and the page for a new world. Nothing of a world is loaded before Continue, New game or Load game: only the big shaders are compiled meanwhile. `App::begin` starts the
  loading on a thread of its own, `App::waiting` holds the loaded world until its story is told (`App::making`).
- `settings.txt`: size of the picture, share that is drawn, FSR, rays, full screen, splash, world. `--w`, `--h`, `--scale`, `FSR` and `RAYS` go before it. Size `0x0` is the window's own: loading waits
  until the window has kept its size for a quarter of a second. The targets are made once: a window that changes its size later shows the same picture stretched, until the next start. `SPLASH=0` skips the splash, `PLAY=1` goes straight into the world.
- `out/starting` exists from the beginning of loading until five seconds in the world. Still there at the next start: the last one broke, and nothing is loaded before the user has said how.

## FSR 4 (2026-12-20; `fsr.rs`, `motion.wgsl`)

- AMD gives FSR 4 out as two signed libraries only (SDK 2.4.0, `Kits/FidelityFX/signedbin`): `amd_fidelityfx_loader_vk.dll` and `amd_fidelityfx_upscaler_vk.dll`. They belong in `fsr/`. They may be given away with
  the game if AMD's licence text goes with them. Without them, with `FSR=0` or when the card refuses, `taa.wgsl` does the work as before. The console says which version runs.
- The card has to be opened with more than wgpu can ask for (8 and 16 bit numbers, integer dot products, derivatives in compute): `fsr::open` makes the Vulkan device itself and hands it to wgpu.
- Its commands may not stand in a recorder wgpu has written to: `Fsr::draw` sends off what there is, with FSR's own list behind it, and gives back a new recorder.
- It gets the drawn picture before bloom and tone curve, the depth (reversed, without an end), the movement of every pixel (people and birds by `trail.rs`, the rest from the camera) and the shift
  of the frame. Leaves in the wind have no movement of their own yet: the next thing to add if they smear.
- `FSR_CHECK=1` lets AMD's own checker complain in the console. F10 in the game switches between both ways.

## Skins (2026-12-20)

- The skins are `assets/humans/skin4k_*.bc7` with `skinrelief_*.bc5`: three ages, three origins, both sexes, painted by Humanoit's own skin shaders (`tools/humanoit/pictures.mjs`). The
  layout is ours (`tools/humanoit/layout.mjs`): Humanoit's own is 861 scraps that cut through the middle of our coarse faces, which showed as cracks. Head and neck are one piece in the upper half (72 dots
  per centimetre at 4096), cut open at the back under the hair; 18 pieces of body lie below. Every seam runs along an edge of the coarse mesh, because the engine refines the layout with the mesh.
  Nostrils, ears and mouth are darkened in the picture. Blush and rings under the eyes are painted too, so `colour()` in `human.wgsl` adds only a little of its own. The middle colour of each is set by hand to one typical of real skin (CIE Lab, at the top of that file). They are plain by nature: Humanoit paints no intimate detail.
- Light on skin and cloth goes through `bump()`. Its normal is made of screen steps squared, so the floor of its division has to be far below 1e-14: at 1e-12 everything went dark the nearer the camera came.
- Eyes come from its eye painter, teeth from its teeth builder (28 crowns and the gums, thinned from 81,000 to about 5,200 points).
