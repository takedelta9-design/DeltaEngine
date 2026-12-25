# The city the world simulation makes (lane "maker"): where it stands (25 Dec 2026)
My files: `worldsim/src/{city.rs,city/,people.rs,main.rs}`, `worldsim/src/people/{town,roads,grows,settled,street,trades,living,keep,page,book,fires}.rs`. ENGINE.md says how they hang together ("Where the next thing goes").
Base: `claude/wizardly-bell-sn1vab` at f9f96dd. It holds all of #381, #384, city-maker-3 and -4: one city that grows from 1727 to any year and lives on while it is played.

## Branches with something new, both on f9f96dd
- **`claude/city-maker-5`, 324b6f8. Finished, pushed, no pull request yet.** Only a clean-up, 4 files: `worldsim/src/household/` and `worldsim live` (a stand-in) are out, and the unread field `Book::links`. It also has 290a4f1 (empty shops become flats) and 324b6f8, which takes exactly that back.
- **`claude/city-old-games`, f6ee50d. WIP, not pushed.** Saved games from before the city: `src/saves.rs`, `src/main.rs`, `src/towns.rs`. Compiles with 68 warnings, as many as the base. NO test of it has run.

## Shown by tests
- 324b6f8: suite sim 36 of 36; world of 1890 made and tested 36 of 36, nothing skipped.
- World of 2026: on 78de70c (city-maker-2, in the base) 34 of 34. On 324b6f8 the world was made and "everything fits together", but I stopped its tests after 12 of 36 (those 12 passed): NOT a pass, run it again.
- City-maker-4 (bd48bda): 1890 lived on to 2026, all 36 tests on that world.
- The game suite: the coordinator had 298 of 298 on f9f96dd. NOT run on 324b6f8, nor did I compile the game with it (nothing in `src/` names what was removed).

## Open, in this order
1. Run world 2026 on 324b6f8, compile the game, then the pull request for city-maker-5.
2. Finish city-old-games. Needed before anything goes to main: people.bin goes from form PEO4 to PEO6, so old worlds get new people, and a save names people and houses only by number.
   - `saves::people_of(world)`: the mark (form, first and last year, people, homes) from the first 20 bytes of people.bin. A save writes it as the line `people ...`.
   - `towns::ready` makes the people anew if it must, before anything of a save is used. `Save::strangers`: no mark or another one: known, deeds, falls, houses are forgotten.
   - `Save::settle`: furniture of the old houses and what is in it goes, loose things inside a building (`towns::built`) go, the others lie on the ground, what is carried stays. `settle` in main.rs then puts the player in the open (`towns::outdoors`).
   - The loading thread hands the save back (`LoadedWorld::save`, `anew`); the line `saves::ANEW` is shown after the first picture. `Save::put` first copies a file written for other people to old1.txt.
   - Numbers past the end: by reading, the simulation bears them (`fall` in fallen.rs uses `get`, deeds are only compared). The second test asks it.
   - To do: run `saves_from_before_the_city` (needs nothing) and `saves_into_a_city` (needs assets, library, and WORLD=folder: once a world of today, once a COPY of one from before the city, it is remade in place). Then the game suite. Then once by hand with a real old save.
   - Mind: games saved with f9f96dd in a new city have no mark either, so they too lose whom the player knew, once. My choice, not asked for: furniture with its contents goes.
3. **Fault in f9f96dd, mended only in city-old-games:** `towns::load` read the city before an old world got its people. On the FIRST start of an old world there is no city, and its people should get single houses instead; the second start is right. Found by reading, not seen. Until then: start such a world twice.
4. The empty ground floors: the user has been asked. Do nothing before the answer. Numbers below.

## Empty shop rooms (land 4711, f9f96dd)
- Under flats: 1292 of 1456 empty in 2026, 584 of 690 in 1890. Shop houses wholly empty: 104 of 155 and 29 of 52. Market hall in 2026: 10 of 10 rooms.
- With 290a4f1 (after 6 years empty a flat when one is needed, shop houses down after 9): 15 of 158 and 68 of 181 empty, the rest flats; shop houses 21 of 93 and 18 of 40.
- Running shops, before / after (shop, baker, inn, doctor, chemist = all): 1890: 43 22 17 17 5 = 104 / 43 21 21 14 5 = 104. 1950: 57 29 41 55 8 = 190 / 58 27 46 53 14 = 198. 2026: 69 29 86 148 14 = 346 / 73 30 89 146 14 = 352.
- But year by year fewer in 33 of 292 years (worst 1835: 48 / 44), 5 of them since 1850. The rule is that running shops never get fewer, so it went out. It touched only empty rooms; the history after it is another one. One land only.
- If the user wants it: keep some rooms empty in every quarter with shops (the player may want one), and a test that no room with a business is touched. Code: `shop_to_flat` in city/build.rs, `fades` in city/renew.rs, both in 290a4f1.

## Known faults of the city (land 4711, 2026), none asked about by a test
- About 23 % of rooms in offices and towers empty, 20 % in hotels. 4 street names lie in two pieces that do not touch ("Old Road" in 5, 1890).
- About 100 buildings have another one between their door and the street. Railway crosses streets on the level. Motorway and railway end some 4 km out. No building site where a house is replaced.
- Good: every door faces its street, no address twice, nothing doubled, nothing on parks, water or rails.
- Unused: `yard_places` in laid.rs (only traffic's resting work calls it), `Water::salt` in water.rs is never read.
- No such jobs yet: lecturer, paramedic, dentist, hairdresser, receptionist, journalist, drivers, judge, cleaner, courier, priest, musician. Farms, mines and boats have no room in a building.

## Traps
- A world for tests: folder with height, river, climate, trees, rock .bin; run `worldsim people <folder>` with TODAY=1890 (or 2026) from a folder that has `../library`. Then `cargo test --release --locked --manifest-path worldsim/Cargo.toml` with WORLD=folder and LIBRARY=library. Without WORLD 7 tests do nothing and still say ok.
- Whoever changes what a `Room`, `Home` or `Firm` holds raises the number of living.bin (`LIVING` in people/keep.rs) and of people.bin (`MAGIC` in people.rs); the same world made in one go or lived through must stay the same.
- Dice only through `Sim::dice(what, key, year)`: any number of threads, the same city. `next_of(person, with, day)` for heirs; `has_time(person)` before somebody gets another job.
- Years: `book::ad` is the year people say, `book::year` counts from 1727. 1890 is the usual start.
- Never join `claude/city-all-safe`: it is a backup and still has 290a4f1 without its taking back.
- Beside this note, if they came along: maker-see.py <city.bin> (doors, empties, names), maker-shops.py and maker-every.py <world> <world> (shops by trade and year; paths at their top must be changed).
