# Handoff: the living world (2026-12-20)

For the agents that build it. Read all of this before you touch anything. It says what is decided, what exists, which part is yours, and the rules of this machine.
**What** has to be built is in `docs/LIVING_WORLD.md`; this file says **how** to work on it.

## 1. What it is
`D:\Dev\test\treeworld` is a zombie survival game in Rust and wgpu (version 0.8.0). Each world is made once, before it is played: plates, rivers, climate, plants (`worldsim/src/life.rs`), then
300 years of people (`worldsim/src/people.rs`, `people/*.rs`): about 50,000 people with families, jobs at real businesses, sickness, towns, roads and houses. The houses stand in the game since 0.8.0 (`src/towns.rs`).

Next, animals, plants and every item join those 300 years:
- One step is half an hour: 48 a day, 5,256,000 in all. Whoever has nothing to do in a step is skipped.
- Big animals live one by one, with mother, father, herd, hunger and traits. Small ones (mice, insects, fish, rabbits and so on) are a number per patch of land.
- The land is in patches of 256 m. Every building has a bucket: how many of each of the 236 items it holds.
- Everything has a cycle: where it comes from, what uses it, how it ends. Seeds travel in fur and stomachs and stay where an animal dies.

### Decided by the user
- 300 years, the same as the people. Making a new world may take **up to 30 minutes** in all, which leaves room for about 150,000 big animals one by one.
- Animals can die out for good. Nothing puts them back.
- Every item needs a full cycle. The list of `LIVING_WORLD.md` has to be complete before things are built on it.
- None of this shows on the map. It is there for the game.
- The bird models stay. Other animals may be cubes until their models are in.
- Everything, the buildings too, belongs into the impostor system (pictures far away instead of meshes).
- The camera will be locked to an isometric view like Project Zomboid, with other controls; third person stays as a switch in the Debug menu.

### Decided (from the 3 formerly open questions)
1. **Outbreak:** Animals **cannot** catch the outbreak — only people.
2. **Fuel, plastic, rubber:** Keep coal-based recipes **and** add oil to world generation later (without breaking existing worlds).
3. **Player harvesting:** Obvious real-world drops (wood/bark/resin/nuts/fruit from trees, berries/herbs from plants, meat/hide/pelt/fat/bone/horn/gut/feathers from animals) — bare hands for foraging, axe for wood, knife + skill for cleaner/better meat & hide yields.

## 2. What exists
| what | where | state |
|---|---|---|
| The list: animals, birds, farm animals, trees, plants, crops, 236 items, 279 ways to make things, 14 new trades | `docs/LIVING_WORLD.md` | done, 0 gaps |
| The check of the list | `python docs/living_world_check.py` | run it after every change of the list: it has to say `0 gaps` |
| Speed test, a throwaway program with the right shape | `D:\Dev\test\treeworld-world\out\merge\lifespeed` (`src/main.rs`, `prep.py`, results in `runs/`) | measured, see LIVING_WORLD.md "How fast it runs" |
| 40 animal models, 31 wild and 9 on farms (GLB and FBX, 2048 textures, `stand_idle` and `walk`; chicken and goose without movements) | `D:\Dev\three-assets\<id>\out\<id>.glb`, status in `D:\Dev\three-assets\WORK_STATUS.md` | made by other agents; **the game cannot read them yet** |
| 10 bird models in the game's own format | `library/birds/<name>/`, format in `library/birds/FORMAT.md`, reader `D:\Dev\test\treeworld-world\library\gen\birds\src\mesh.rs` | in the game |
| 29 trees, 24 small plants, with climate, blossom, fruit, seed distance | `library/trees`, `library/plants` | in the game |
| People, towns, houses | `worldsim/src/people.rs`, `people/*.rs`, `people.bin` in every world folder; `src/towns.rs` | in the game |
| The plan of the people, of which this is step 5c | `docs/PEOPLE_PLAN.md` | |

Missing models: insects, earthworms, snails, wild bees, honeybees (the counted kinds may never need more than a far-off picture), movements for chicken and goose, all 236 items.
A viewer of the models runs at `http://127.0.0.1:8765/viewer/index.html` (a Python server on port 8765): do not stop it.

## 3. The parts, and who may do them at the same time
Parts A, B and D touch different folders and may run side by side. Part C changes the game itself: **one agent alone**, and only after the user has said yes to it.

### A. Land and wild animals in the world maker (`worldsim`)
- New module `worldsim/src/beasts.rs` and `worldsim/src/beasts/`. It runs as part of making a world, after the land, alongside or after the people. Also as a command for a world that exists already, like `worldsim people <folder>`: `worldsim animals <folder>`.
- Take the shape from `lifespeed/src/main.rs`: tiles of 16 x 16 patches (4 km) in four turns, so that no two tiles that touch run at once; a list per half hour of who acts; a random number made from the animal's id and the step (`Dice`), never a shared random generator. Then the result is the same with any number of threads. Keep it so: the same seed must always give the same world.
- The numbers of every kind come from the tables of `LIVING_WORLD.md`. Write a small Python script that turns them into a Rust table (`beasts/kinds.rs`), so that the list stays the one place where they are changed.
- Read the land as `lifespeed/prep.py` does: `height.bin`, `climate.bin`, `trees.bin`, `river.bin` (a river is where bits 12 to 15 are not 0), and `people.bin` for places, homes and businesses.
- The land has to limit the animals. In the test, without a limit 20,000 became a million in ten years; with a crude limit, wolves and lions died out. Find rules under which predators and prey hold each other, and where a kind dies out for a reason (hunted, no food, a hard winter).
- Write `animals.bin` into the world folder: every animal alive at the end, every patch with its counted kinds and its grass, and the year in which each kind died out where it did. Raise a number at the start of the file (`MAGIC`) whenever what is written changes.
- **Done when:**
  - `worldsim animals D:/Dev/test/treeworld-world/out/merge/people/c` runs through.
  - A report like the people's (`report` in people.rs) counts what does not fit and says "everything fits together": born minus died equals the change, every animal on land in exactly one patch list, no number below zero, no act after death.
  - The same hash with `RAYON_NUM_THREADS=1` and 16.
  - Measured on a quiet machine (no Blender running): at most 15 minutes for the 300 years with about 150,000 animals.
  - A short section in `LIVING_WORLD.md` says what is built and how it behaved.
- Nothing in the game changes in this part.

### B. The animal models into the game's own format
- The game reads no GLB or FBX. Write a converter in Python (`json`, `struct`, `numpy`, `PIL`; a GLB is a JSON part and a binary part) or a Blender script that runs on the processor. Do not download Python packages without asking the user.
- Write `library/animals/<id>/` in the way of the birds (`library/birds/FORMAT.md`): `animal.json`, `bones.bin`, `lod0.bin` `lod1.bin` `lod2.bin` (about 30,000, 5,000 and 500 triangles), `clips.bin` (`stand_idle`, `walk`), `albedo.rgba` `normal.rgba`, and `far.rgba` `far_normal.rgba` (pictures from several sides for the impostors).
- GLB skins have bind matrices; the bird format has none (no bone is turned in the modelling pose). Bake the bind pose into the mesh.
- Use the same orientation as the birds: +y up, +z forward, +x the animal's left, metres. Check that each animal has its real size (`kg` and height in `LIVING_WORLD.md`).
- Write `library/animals/FORMAT.md` and a check that reads every folder and proves it, like the birds' `check`.
- **Done when** all 40 are converted and checked, with pictures of each made on the processor and looked at.

### C. Animals, houses and the camera in the game (one agent alone, after the user says yes)
- Read `animals.bin` for the land around the player. Three levels of detail: far away only numbers, in the player's area the daily round, close by in full. Who has met the player remembers it.
- Draw them as cubes first, then with their models, and far away as impostors. The houses (`src/towns.rs`, `homes.wgsl`) also go into the impostor system.
- The isometric camera with new controls; third person as a switch in Debug.
- A new version: 0.9.0 in `Cargo.toml`, a few lines in `CHANGELOG.md`, small exact edits to `ENGINE.md`.

### D. Models of the items
The 236 things of `LIVING_WORLD.md`, the same way as the animals, into `library/items/<id>/`. First what a survivor finds in houses: tins and food, tools, weapons, clothes, bags, medicine.
Coordinate through `D:\Dev\three-assets\WORK_STATUS.md` as the animal agents did.

## 4. Rules of this machine and of the user
**The game**
- **Never start the game, and never any program that uses the graphics card**, not even without a window. When something has to be seen in the game, ask the user: they start it themselves. Checks without the card are fine: they are listed below.
- Before building, check whether the game runs (`tasklist | grep -i treeworld.exe`). If it does, do not build in the live folder, and keep the load low (`nice -n 19`, `-j 4`).
- `start.bat` builds whatever is in `src` and `worldsim/src` when the user starts the game. **Every saved state of those two folders has to compile.**
  - Work in a copy, for example `D:\Dev\test\treeworld-world\out\merge\work`. Copy the live `src` and `worldsim/src` into it first, because it is older than the live game.
  - When it is ready and checked, copy it into the live folder in one go.
  - Back up first, into `backup/src-<date>-v<version>`.
  - Before copying, compare the live files with what your copy started from, so that nobody else's change is lost.
- **Only one agent in the live `src` at a time.** Several at once broke the game before.
- The live folder is not a git repository. Do not stop programs you did not start.

**The user**
- Goes slowly and decides piece by piece. Big steps are talked through first. When something has to be decided, ask; do not guess.
- Tests the game themselves. They do not want piles of pictures and films, just code and a short report.
- **Never open a picture that shows people's bodies or skin** without asking first. Animals, land, plants, houses and the map are fine. Nothing in `out/`, `assets/humans` or `characters` without asking.
- **No downloads without asking**: name the file, where it comes from, its size. Nothing about the user goes into any request to the outside.

**The machine** (16 threads, 23 GB of memory, an AMD RX 7700S)
- Other agents may be running Blender at the same time. While they do, use at most 4 threads and do not measure speed: the numbers would be wrong.
- The clock sometimes jumps back. If a change has no effect, compare `date` with the time of the program; `cargo clean --release -p treeworld -p worldsim` helps.
- Python writes CRLF unless told otherwise: `open(p, 'w', newline='\n')`.
- Git Bash heredocs mangle backslashes, and very long Bash commands fail: write such files with the Write tool.

## 5. Checks
Build the tests apart from the game's own build: set `CARGO_TARGET_DIR=D:/Dev/test/treeworld-world/out/merge/target`, then run them from the live folder (they read `assets/`).
- `cargo test --release programs_are_sound -- --nocapture`: every shader of the game, without the card. Has to say `0 wrong`.
- `WORLD=<world folder> RAYS=0 FROM=x,z cargo test --release dry_run:: -- --nocapture`, then the same with `RAYS=1`: loads, enters, draws and saves a whole world on wgpu's stand-in device, without the card. **Never two at the same time.** Use a copy of a world (for example `out/merge/people/c`), not `worlds/...`.
- `WORLD=<folder> cargo test --release towns_stand -- --nocapture`: the houses and bridges.
- In `worldsim`: `cargo run --release people <folder>` has to end with "everything fits together".
- `python docs/living_world_check.py`: `0 gaps`.

## 6. At the end
Report in a few lines: what is built, where, what was measured, what is still weak, what the user has to decide or try.
