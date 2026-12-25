# Handoff: the city groundwork, 2026-12-25

For the agent that goes on with this on the user's PC. Everything here was made in a cloud session without a graphics card and without `assets/`
and `library/things`. Read this first, then `docs/MODERN_CITY_PLAN.md` (the plan, section 1 is the heart), then the four files in `docs/handoff/`
(one per part of the work: maker, buildings, views, line), then `ENGINE.md`. **This file and `docs/handoff/` go before the merge into `main`.**

## What the user wants
A life simulation inside an open world city ("a sims style game, but more like gta 6 but sims"), split screen for two on one PC. In their words:
> idea is you start a lineage with a basic home and stuff spawn at home at the beginning of the game in olds-time and your goal is to get rich by any
> means leagal or illegally and have a child or someone you can change to if youu die to inheriet everything and if you dont have anyone you lose
> everything and spawn as a child time simulates until theyre an adult (21 years) and the world picks up and continues, remembering your previous lives.

**Now: only the groundwork.** "Vehicles, traffic, daily life, money and crime and All of it as one game: starting at home, shops, your household...
yeah we shouldnt even start that part yet just get the ground work ready and clean so development of the game from there is easy."

- In: zombies out, the growing city, streets, houses, walk-in shops, things that fit their year, two views and two players, the core of the family line.
- Not begun until the user says so, and kept out of `main`: cars, traffic, daily life, money and crime, the game as a whole. Their work is saved on
  the branches named below.
- **Shops and stores stay**: "shops and stores are alrasdy good", "and shoundt be removed", "we still do that". Walk in, see the goods, take them, as in
  `main`. There is no paying in `main`, and none is added now. No running shop may get lost through any change to the city.
- "no lets fix item placement to be in time era": whatever is placed anywhere has to fit the year.
- "send images as you go".
- At most **four agents at once**, reviewers included.

## Rules of the user
- Never open a picture that shows bodies or skin without asking. Dressed people and faces are fine, nobody undressed, ever. Animals, land, houses, streets
  and maps are fine. Nothing in `out/`, `assets/humans` or `characters` without asking.
- No downloads without asking: name the file, where it comes from, its size, its licence. Nothing about the user in any request to the outside.
- `assets/humans` and `assets/clothes` never go into the repository (Epic's terms).
- No sexual content, no cruelty to children, nobody under eighteen has a body in the game.
- Characters (bodies, movement, hair, clothes) belong to the user's other agents, who push to `main`. Fewest possible lines there; when merging, their
  version of that code stays.
- Only one agent in the live `src` at a time. Several at once broke the game before. So: a worktree and a build folder for each agent.
- Every saved state of `src` and `worldsim/src` has to compile, start.bat builds it.
- Short reports in plain words. Big steps are talked through first; what has to be decided is asked, not guessed. No scripts in the simulation, only causes.
- Starting the game on the PC: the old rule was "never start the game, never use the graphics card". Asked on 2026-12-25 "Can I run the tests on your PC in a
  separate folder, and start the game there for speed checks and pictures?", the user answered with their folder and "you can pull the lastest from all
  agents and do it there cause this is slow". Say so before the first start: the user or another agent may be using the card.
- Merging: "Just run the test here and merge when your done", "onece your done safely merge with main". The conditions are below. GitHub runs no checks
  at the moment (billing, only the user can mend it).

## Decided
By the user: one person, switchable within the household; two players anywhere in the city; zombies out completely; models by code and by their own agents, plus
free ones with a clear licence; rich by any means; the heir gets everything; without an heir all is lost, born again, 21 years pass, the world remembers.
Taken by us and told to the user, theirs to change: start in 1890; one life about 7 hours; no going back after a death; caught means years in prison, never
execution; the core of the family line counts as groundwork; two players on a card where full textures do not fit get half ones by themselves.

## Branches
| branch | what |
|---|---|
| `claude/wizardly-bell-sn1vab` f9f96dd | the tested base: `main` c6ec58b, zombies out, renderer for two views, streets, growing city, houses. Game 298 passed, 0 failed (72 SKIPPED for want of files or a card); sim 36/36; world 1890 36/36 |
| `claude/city-joined` | the base and all parts below joined. **It compiles (game and worldsim, with tests); no suite has run on it as a whole. Start here** |
| `claude/city-maker-5` | clean-up. sim 36/36, world 1890 36/36 on 324b6f8; world 2026 was made, its tests stopped after 12 of 36 (those passed): not a pass |
| `claude/city-old-games` | f6ee50d: old saved games (below). Compiles, **no test of it has run. Not in `city-joined`**: it conflicts there in `src/main.rs` and `src/saves.rs` with two players (keep `me.world_key`, put `people` into `Save::line` and `text`), and `strangers` and `settle` do not know the second player yet |
| `claude/city-shops` | walk-in shops in the new city, one table of years, painted doors beside the real ones mended. In work: **its shops test fails at shop 200 of 1960**, suites not run |
| `claude/city-views-2` | two views. Game 300 passed, 0 failed (74 SKIPPED) on afb928b; the comparison of the one-player picture with the base was not done |
| `claude/city-views-players`, then `claude/city-views-speed` | two players, then speed.bat. **Players: 15 of 95 tests failed on an older state (24ca73c), never compared with the base; `two_live_in_a_town` still fails.** Speed: only compiled |
| `claude/city-line-core` | core of the family line. World 1890 on 31c3ce0: 52 passed, **1 failed** (`asked_as_the_game_does`); the correction of that test (f0e96d4) has not run |

Resting, not for `main` now: `claude/city-cars` (#386), `claude/city-traffic` (#387), `claude/city-life` (#385), `claude/city-line-3`, `claude/city-wealth-safe`,
`claude/city-buildings-4`, `claude/city-views-3`, `-5`. `claude/city-all-safe` is a backup of everything and is never merged: it holds a change to empty shop
rooms that was taken back.

## Open, in this order
1. Set up: a worktree of its own beside the user's folder, not in it (`git worktree list` first: the user may have one named `DeltaEngine-city`). `assets`,
   `library` and `fsr` are needed there. **Do not simply link `assets`**: opening an old world with this version remakes its people inside
   `assets/world/<number>`. Copy `assets/world`, link the rest. (`main` makes such a world as it was again, byte for byte, tested.) A folder with links in it:
   remove the links first, then the folder, or the real files go.
2. Finish the four parts, see `docs/handoff/`. First run the whole game suite on the base f9f96dd and on `claude/city-joined` on the PC and compare: with the real files more
   tests run than in the cloud, and what already fails on the base is not the fault of a part. Then the line test, shops, two players.
3. Old saved games (`claude/city-old-games`). It also mends a fault in f9f96dd and `city-joined`, found by reading: the first start of a world from before the city shows no city, the second one should. `people.bin` goes from form PEO4 to PEO6, so old worlds get new people, and saves name people and houses only by number. Wanted: the game still
   loads; person, belongings, time and land stay; the people one knew and what one did there are forgotten, one line says so; a copy of the old file stays; no
   crash with numbers past the end. The user was told this and has not objected.
4. What only the PC can show: the 72 tests that say SKIPPED in the cloud; speed on the real card (AMD RX 7700S, 8 GB) for one and two players in the city of
   1890 and of 2026; the video memory against the calculated table in ENGINE.md; the things of `library/things` that have no years yet; the
   animals; shops and kitchens with the real models.
5. Merge into `main` when all of this holds: newest `main` merged in first and tested together, nothing of the other agents lost, no shop lost; sim, world 1890, world
   2026 and game on exactly that commit; no half-begun parts, no code nobody calls, no new warnings; ENGINE.md says how the parts hang together and where new ones
   go; this file and `docs/handoff/` removed. An ordinary merge; note the version of `main` before. What is not good enough stays out, and the user
   hears which and why.

## Questions the user has not answered
- Merge without two players first, or wait for all? Without an answer: wait.
- In 2026, 1292 of 1456 ground floors under flats stand empty. Turning them into flats cost running shops in 33 of 292 years and was taken back. Idea: more
  shops instead. Not part of the groundwork.
- Missing models: a cooker of today, a hand pump for the kitchen, an icebox, a modern sink with a tap. By the user's modelling agents, or free ones shown first?
- Does an old saved game matter enough to keep it exactly as it is?
- Later: children seen in families; born again by fate or by choice; a partner without a will as heir; the text of Epic's licence in the repository.

## How to test
- `cargo test --release --locked --offline` for the game, the same with `--manifest-path worldsim/Cargo.toml` for the simulation.
- Many simulation tests do nothing and count as "ok" unless `WORLD` names the folder of a finished world. Make one with the same version:
  `cargo run --release -- people <folder>` inside `worldsim/`, with `TODAY=1890` or `TODAY=2026` set. Run them for both years. It is proven that this finds the known crash of
  27048fc.
- `WORLD` has to be a copy of its own: a test that finds it unfinished or of an older form writes into it. `towns::` tests on one world disturb each other in one
  process; `towns_stand` alone passes.
- One `CARGO_TARGET_DIR` for each worktree. With one for two, cargo hands out the other one's program without a word. "It compiles" counts only with a line "Checking treeworld"
  or "Compiling treeworld" that names your own folder.
- SKIPPED is not passed: say which.
- `docs/handoff/findings-*.md`: what reviewers found. Most of it is mended; the four files say what is not.
