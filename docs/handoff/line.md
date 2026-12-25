# Handoff: the family line (lane "line")

One of the real people in the books of the world is played; when they die, an heir goes on with all they had; with nobody left one is born again 21 years later in the same world. Core and a text game exist. The game window knows nothing of it. How it works: ENGINE.md, "The family line".

## Branches
- `claude/city-line-core`, tip `f0e96d4` (wip). Only local when this was written; the coordinator pushes it. Contains `claude/wizardly-bell-sn1vab` as of `f9f96dd`. No pull request yet; base has to be `claude/wizardly-bell-sn1vab`.
- `f0e96d4` against `31c3ce0`: one test corrected, one phrase in the text game ("hardly knows you"). It compiles; NO test has run on it.
- `claude/city-line-3`, `6325435`, pushed: older, larger, unfinished state. Resting, see the end.

## Finished, and what showed it
- `31c3ce0`: 17 tests with the filter `lineage` pass on a small made-up world (one more, `asked_as_the_game_does`, only said SKIPPED there: it needs a world).
- `31c3ce0`: all worldsim tests with a real world (land 4711, until 1890): 52 pass, 1 fails (next section).
- `4eaac12`: a world nobody plays in, against `bd48bda` without the line (land 11): people.bin, lives.bin, city.bin the same to the byte, until 1890 and until 2026.
- `4eaac12`, land 11, 60 years by simple rules, 8 ways (4 of them on `4633841`): 0 things wrong. Only three different lines came of the 8.
- `5f52dd4`: the whole game compiles (`cargo check --tests`). Later commits: only worldsim was compiled.
- Four faults that playing showed, repaired, each with a test. With the faults put back, each test failed as it should:
  - no warning of a death in the same year: `there_is_a_warning`
  - purse read 0 in the year of one's death: `a_purse_gives_nothing_away`
  - employed until 97: `nobody_is_employed_for_ever`
  - "it cost" named sums nobody paid: `what_it_cost_was_paid`

## The failing test
`asked_as_the_game_does` (tests.rs:543 on `31c3ce0`): `next_stop(day + 6)` was to name a death the player themselves sent for day + 5. Cause, from reading the code: `next_stop(from)` looks forward from `from` and works the year out with the acts before that day only, so the test asked for something already past. A fault of the test, I think, not of the core. `f0e96d4` asks from stop to stop instead. Everything in that test after this line (heir takes over, put away and read again, born again, family book) has NEVER run in a real world.

## Not tested
- `f0e96d4` at all. The suites `sim` and world until 2026 on any of the last commits. The game's own tests with this branch.
- The byte comparison after `4eaac12`: `5adea38` (living.rs) and `3eb2bd2` (work.rs) touch shared files. New baseline would be `f9f96dd`.
- Two players in a real world; anything on Windows; more than about 135 years of one line.

## Open, in order
1. In `worldsim/`: `cargo test --release lineage -- --nocapture --test-threads=1` with `WORLD=<folder of a made world>` and `LIBRARY=<repo>/library`. Repair `asked_as_the_game_does` if it still fails.
2. Whole worldsim suite without a world, with one until 1890, and once until 2026; the byte comparison again.
3. Pull request. Name in it: the four faults with their tests, the known faults below, and the lines outside `lineage/`, `people/fallen.rs`, `people/lives.rs`: people.rs, living.rs, keep.rs, homes.rs, work.rs, book.rs, sane.rs (all in `people/`), main.rs.
4. One played game as text, at most 80 lines, from 1890 over a death with an heir and one without. Not written. On land 11 Julia Esteves dies alone in 1924, Kirsten Conti (born 1925) goes on in 1947; still missing is a marriage with children and a death of hers with an heir.
5. The window (not begun, belongs to the game as a whole): src/ calls nothing of this yet.

## What the game will call (`Played`, worldsim/src/lineage/line.rs)
begins, goes_on, keeps (start, load, save) | morning (instead of `Living::book`; gives the book, warnings, refusals) | does, would (an act; would it work, else why not) | after (who inherits) | goes_on_as (take another heir) | next_stop, goes_to, waits (let time run) | tells, grew_up, family_book. Acts: `What` in acts.rs; a new one is a line there, its word in `Display` and `FromStr`, an arm in `Sim::act`. `line.now[player]` is Plays, Waits or Unborn; it is a list of one or two, keep it so. Each call works out a whole year (about a second or more): never in the frame.

## To play it
In `worldsim/`: `cargo run --release -- line <folder of a world> play`, then `help`. Worlds made before this must be made anew (`LIVING` in keep.rs went up): `TODAY=1890`, then `cargo run --release -- people <folder>`, or `-- <seed>` for a new land. `library/` and `worlds/` are not in git.

## Known faults
- The books of the world as a whole do not add up (no ledger); the line's own payments do.
- Of a couple, the first grown-up listed in the home pays everything: one can stay at 0 crowns for decades beside a husband who saves.
- Pay is not shown as pay: the purse is what is left after rent and bills, spread over the year, so later bills shift it a little.
- A business counts as its till plus half a year's pay per head: rich on paper within a few years, and it cannot be sold.

## Traps
- Nothing here may throw dice or write anything when nobody is played (`a_world_nobody_plays_in`).
- `then` is the whole finished year. Whatever is shown of a day must not be read from its end: two of the four faults were that.
- After an act, work out again with `a_year(.., day + 1)`; `until` also settles deaths.
- `worldsim line` looks for `../library` from the current folder, or `LIBRARY`.

## Stays out for now
All on `claude/city-line-3` and the `claude/city-wealth*` branches: crimes, prison, ways to money (`lineage/deeds.rs`, `habits.rs`), loans and debts, the ledger, wards, selling firms, and the window part in `src/`. line-3's last test run was 11 of 15, its repairs never ran. Do not merge either into core; take pieces over. A ledger joins on at `moves_money` (acts.rs), `purse_on` (mod.rs) and `bequeaths` (will.rs).
