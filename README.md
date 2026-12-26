# DELTAENGINE

**0.17.0 is the final update before 0.2. 0.2 is going to fundamentally shift the engine into a REAL game engine.**

A life simulation in a living modern city (since 2026-12-24, `docs/MODERN_CITY_PLAN.md`; before that a zombie survival game) with its own engine, written in Rust on wgpu (Vulkan). By DeltaWorx.
The folder and the program are still called `treeworld`.

- An endless forest world made by a simulation: plates drift, rivers and ice wear the land down, plants spread
- 50,000 people whose 300 years of families, jobs and sicknesses are worked out beforehand and can be read on the map. They live in houses you can enter, and talk
- 150,000 animals of 34 kinds that have lived through the same 300 years
- Physics-driven characters, bags and inventory, weather, birds and sea

`CHANGELOG.md` says what each version brought, `ENGINE.md` how it works, `PLAN.md` and `docs/` where it is going, `CREDITS.md` who has to be named.

## Run it

Windows, [Rust](https://rustup.rs), and a graphics card with Vulkan. `start.bat` builds the current source and opens the game; the keys are written at its top.
`creator.bat` opens the character creator.

It also builds on Linux, to check it: `sudo apt install pkg-config libasound2-dev fonts-dejavu-core`, then `cargo test --release`. Tests that need the folders below, or
a graphics card that is not there, say `SKIPPED` and why. `.github/workflows/checks.yml` does this on every push.

## What is not in here

The code builds without these folders, but **the game does not start without `assets/` and `library/`**. They stay on the PC because they are too big for an ordinary repository
or belong to somebody else. Keep a backup of them.

The people in `assets/humans/` come from [Humanoit](https://github.com/azakhary/humanoit). **`humanoit.bat` makes them**, once: it fetches Humanoit, asks you to accept Epic's
terms for its people, and puts bodies, skins and eyes in their place. The people from before are kept in `backup/`; `humanoit.bat back` brings them back.

| Folder | About | What it is |
| --- | --- | --- |
| `assets/` | 3 GB | ground and rock scans, people, skins, cloth, recorded movements, the first world |
| `library/` | 9 GB | trees, plants, birds, animals, furniture and things (`library/things`) |
| `fsr/` | 35 MB | AMD's two FSR 4 files |

`worlds/`, `saves/`, `cache/`, `out/` and `target/` are made by the game or the build and are not kept either.

## Folders

| Folder | What it is |
| --- | --- |
| `src/` | the game and the engine, with the programs for the graphics card (`.wgsl`) |
| `worldsim/` | the world and its people, worked out on the processor alone |
| `tools/` | scripts that turn downloads and models into what the game reads |
| `characters/` | saved looks and clothes |
| `docs/` | plans and notes |
