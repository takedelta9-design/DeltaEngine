# Buildings, shops, years of things: where it stands (25 Dec 2026, 18:45 UTC)
**Branch `claude/city-shops`** (never pushed by me, no pull request): two commits on f9f96dd, which was `claude/wizardly-bell-sn1vab` then.
- afadfd4 "wip: Shops ...": the ground floor of every shop building with sales room, store room, street door, goods, taking.
- d7694aa "wip: One table of years ...": `src/times.rs`, everything that places things asks it, railings along all water, unused code gone.
`claude/city-buildings-4` rests on purpose: flats, stairs, lifts, offices. Do not merge it. #382 and buildings-2 (streets, facades) are merged long since.

## Works, and which test showed it
On d7694aa itself only the shops test was run (it fails, see below). The others ran on the state one small edit earlier (since then only `passable` in houses.rs changed, for shops of the city): 39 passed, 1 failed, of times, houses, shops, stands, facades, downtown, kit, streets, inside, stores, rooms, homely, programs_are_sound. On a software driver, without a graphics card and without library/things.
- Painted doors beside the real ones: mended (`bays` in facade.wgsl). `facades::the_card_counts_the_same_windows` asks the card and the code about 224,950 bays, all kinds of building, 1740 to 2026: the same.
- Years: `everything_has_its_years`, `everything_fits_its_year` (900 houses, 26 trades, 1750 to 2026, every kitchen has a fire), `the_table_is_sound`, `stands::streets_have_what_their_year_has`.
- Shops of 1800, 1850, 1890, 1920 (696 shops): in from the street, every room, goods that fit the sign within reach, taken and saved, every counter with room on both sides.
- Counters stand before wall shelves (`selling`), racks in rows only from 1925 (`racks`), both in houses.rs. Seen in pictures of 1890 and 2026. The checks of curtains are straight again (finish.wgsl).

## Fails, or was not run
- `houses::shops::tests::one_walks_in_and_takes_something`: 1960, shop 200 (Cloth): nobody gets in at all. In 1800 the same words meant a street thing before the second door of a double shop. Later shops of 1960 and all of 2026 were never reached by this test.
- With a world of 2026 (WORLD=): `towns::a_city_has_its_own_houses`: 48 houses outside the city stand on the spot of another; the book has up to 7 new homes at one place (founded day 109205), so the cause is in worldsim's people/homes. `towns_stand`: one pair of houses in one another at (-27150, -16989). Whether the base fails there too was not tried.
- NOT RUN on this branch: the whole game suite, sim, world 1890. worldsim/ is unchanged. afadfd4 alone was only compiled, its tests never ran.
- Draws, triangles and memory were not counted again after the railings.

## Open, in this order
1. Shop 200 of 1960: print `c.stands.all` within 3 m of its door in that test; doors are kept free in `stands::stands` (list `doors`, 1.3 m each side) only along the lot's own street. `behind`, `area`, `signals`, `names`, `yard` do not ask that list.
2. The rest of 1960 and 2026 in the same test, then both suites and world 1890, then the pull request against `claude/wizardly-bell-sn1vab`.
3. New pictures (shops 1890 and 2026, kitchens) with the real things; so far things are boxes. The table of years in ENGINE.md, "When things were in use".
4. Places on a street without ground of the city: in the newer cities 7 and 6 of 60,000, in an older one 55. One stands on the land, mostly 0.3 to 1.1 m lower, once 2.8 m at water, and always gets out. Nobody falls through. Not mended.
5. The drop of 1.9 m at (167.4, 144.2) in land 4711 of 1800, and other quays: railings stand along all water now (`stands::rails`), except where a house does. Still 94 of 139,257 square metres there (438 of 1.28 million in 2026) that one gets into and not out of, all in river beds under quay walls; how one gets in past the railing is not known. Nobody can swim or climb over 1.35 m: a slope or steps would mend it.
6. 19 walks of about 28,000 end under the edge at water, 5 where a pavement ends (`streets.rs` tests): not mended, counted before the railings.
7. Motorway bridge: none built. In the cities I looked at every street ends before the motorway, and `City::faults` in worldsim names one that crosses. If maker's bridges (3c6002c) come in, streets.rs must be looked at.

## Second review of #382, what is still open of its 22 findings
- 4: after `downtown::change` grass map, physics and rays are still those of the old city. Nothing calls it yet.
- 18: the camera's lowest height (main.rs) and things pressed through the ground (stage.rs) still ask the bare land.
- 22: a street over a motorway on the level: see 7 above. 13 and 15: the walks of 6 above. 11: 95 m2 of pavement on roadway in five plans.
- 3, 16 (shadows with rays), 5 (sound of steps), 6 (brown rim), 19 (rails): changed, only read again. Need an eye and an ear on the real card.
- 1, 2, 8, 9, 12, 14, 17, 20: mended, by test. 7, 10, 21 came with buildings-2.

## Models the library has none of (also in ENGINE.md)
Cooker of today (the iron range stands in 2026 too), hand pump, icebox, modern sink with tap; milk can and carton, wooden tub, loose hay, carton box, corner stones.

## Things without a year, with the real library/things
`cargo test --release times:: -- --nocapture` in the folder that has `library/things`: `everything_has_its_years` fails and prints each name without a line in `TIMES`. Here it said SKIPPED for the catalogue and only checked names in the code and docs/LIVING_WORLD.md, so expect some. Add a line per name: first year, when rare, when gone, why. Unsure by about 20 years: wall clock, duffle bag.

## Traps
- A test with WORLD= WRITES into that folder if the world is unfinished or its files are missing. Use a copy.
- The rules of windows are twice: `bays`, `hole` in facades.rs and facade.wgsl. Change both.
- Layout of village houses follows from their number; changing `passable` or `furnish` for them moves furniture in saved games. My stricter rules hold for city shops only (`panes.is_some()`).
- Tests that need a made-up land run themselves again in a process of their own (`look::by_hand`): read the inner output for the real failure.
- Lines outside my files: main.rs, saves.rs (year of a touched house), stage.rs, folk.rs, weather.rs.
