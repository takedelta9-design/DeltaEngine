# Views: two halves, two players, speed (state of 2026-12-25, 18:45 UTC)
Engine: Rust + wgpu 30. No graphics card here: pictures came from a software driver with stand-in textures, no time was measured, nothing ran on Windows.

## Branches (each contains the one before; base `claude/wizardly-bell-sn1vab` = f9f96dd). All is committed, there are no wip commits.
- `claude/city-views-2` **afb928b**: two views in one picture (`src/view.rs`, `Renderer::split`, `frame_two`). On GitHub, no pull request yet.
- `claude/city-views-players` **e610733**: two players (`src/seat.rs`, `src/two_test.rs`). Not on GitHub.
- `claude/city-views-speed` **f0144e1**: `speed.bat`, `src/speed.rs`, shadows of what stands still are kept (`near.rs`, `towns.rs`, `downtown.rs`). Not on GitHub.
- `claude/city-views-3` **d6178e1** (players + driving, `ride.rs`): GitHub has only the old 968f327. `claude/city-views-5` d2a76b5 (pace of the clock, pages): on GitHub, on an old base. Both rest for later.
How it is built: ENGINE.md, "Views", "Two views in one picture", "Two players".

## Finished, and what showed it
- views-2, afb928b: suite of the game 300 passed, 0 failed, 4 ignored. 74 say SKIPPED (no asset files here): those are not passes.
- `view::tests::two_halves_are_two_pictures`, share of pixels more than 8 of 255 off. Forest, 2 km apart (before d3cbaa8): same camera twice 0 %, half against a picture of its own 0.01 %,
  second camera 0.08 %. Village, 11 km apart (d3cbaa8): 0.06 %, 0.10 %, 0 %. Not repeated on afb928b, where the cascades became shared with rays on.
- `view::tests::what_a_second_eye_takes` (code of 56fef82): the memory table below.
- players: `two_live_in_a_town` (e610733) now gets through door (1.06 rad), sitting down and getting up, then **fails**, see below. The other tests of `two_test.rs` passed in an earlier state (24ca73c + print lines).
- speed and views-3: `cargo check` with tests passes, 72 warnings on speed. Nothing more.

## NOT shown
- **One player's picture against f9f96dd: not done**, neither rays off nor a walking camera. It was running when the work stopped; no pair of pictures exists. It was the condition for the pull request of views-2.
- Night, and one half over the other (`OVER=1`); two halves in a street of the city.
- players: no suite; `view::tests::two_fit_or_not` was only compiled; the restart with half textures was never run.
- speed: `treeworld speed`, `speed::speed_table` and the kept shadows were never run on this state. Kept shadows could stand still or go stale: look at them.
- Windows: window, real controllers, resizing, focus lost, a controller pulled out, FSR with two contexts, the AMD driver.

## Open, in this order
1. views-2: `treeworld looks <list> --w 320 --h 180` built from f9f96dd and from afb928b, on the same PC. A list line is `name x up z yaw pitch sun`, up counts from the ground. Eight steps over 60 m from
   `300 1.7 -900 40 -4 38` towards `338.6 1.7 -854 48 -4 38` (caches that scroll), and the same with `RAYS=0` (cascades). One program differs from itself a little: run each twice. No people in the pictures.
2. Then push and pull request to the base branch, never to main. Drafts pr2.md, pr3.md, pr4.md exist only here in `city/work-views` (marks ONEPLAYER, NIGHT_*, RESULTS are still to be filled).
3. players: `two_live_in_a_town` (`src/two_test.rs:253`) panics "nobody about, 0 people" at 12:24. Not known whether the old test world has nobody on its day (15 June 1890) or `Folk` brings nobody with two
   players. Run `folk::tests::town_lives` on f9f96dd and on players in one world: it failed on players ("somebody is there to talk to"), f9f96dd was not tried.
4. players, 24ca73c, 80 passed and 15 failed with stand-ins; besides those two: folk `days_pass`, `out_of_the_ordinary`, `beaten_to_death`, `walls_hide`; keys_test `sticks_break`, `sticks_pile_up`,
   `leap_into_a_hill`; moving_test `feet_and_arms`, `into_people`, `jumps_back`, `leaps_up`, `stumbles`, `lands_and_goes_on`. **Never compared with f9f96dd.** `moving_into_people` may be mine (`bump` in `npc.rs`).
5. players: suite, pull request. Then speed: `speed.bat`, near shadows by picture (`near.rs`, `Homes::cast` in `towns.rs`, `Eye::cast_houses` in `downtown.rs`), suite, pull request.
6. Not built: smaller land and relief caches for each half, about 590 MB less, ground coarser from 65 m on. FSR, grass and people in full are untouched and cost most.

## Memory of the card, MB (textures full / half). Only the first line was seen on a card (RX 7700S); the sums are CALCULATED
| | full | half |
|---|---|---|
| one player, 1080p, before the streets | 6280 | 4430 |
| 2560 x 1440 (+53), city of 2026 (+159; 1890: 100) | 6490 | 4640 |
| second view (+1159: land cache 604, relief 179, plants 59, near sun 50, grass 34) | 7650 | 5800 |
| farther than 7.1 km apart (+559) | 8210 | 6360 |
FSR's second context, Windows and other programs come on top. To measure on the RX 7700S (8 GB): close the game, `speed.bat` (about 6 minutes, writes `out/speed.txt`: ms, slowest of 100, card, CPU, GB, parts of the
picture), then `speed.bat --w 2560 --h 1440`. FSR's own memory is not in its GB: look at the task manager too. Known before: 44 ms downtown at noon with one player. Aim: 16.6 ms for one, 45 pictures a second for two, under 7 GB.

## Half textures for two players on small cards (players: `view::room`, `view::fits`; `asks_for_two` in `main.rs`)
When the second one is asked for and the sum does not fit, `textures = half` is written to settings.txt, the game saves, starts again (`TWO=1`), the second one joins after 1 s and a line says why. It stays at half until set
back. The 1200 MB for FSR, Windows and others in `fits` is a guess: correct it after measuring.

## Known faults and limits
- The way of the split holds until the next start. Houses and yards load a few pieces for each half, so one half can be a step ahead. Things roll as bodies only near the first player.
- d3cbaa8's message calls the garden trees the cause of a difference between the halves. That is wrong; the mend itself is right.

## Traps
- `write_buffer` takes effect at the next submit: the first half must be submitted before the second is written. What an eye keeps between pictures needs `Own`/`Bound` (ENGINE.md), else one half flickers.
- The view tests need assets/, library/ and a world: `EYES="x up z yaw pitch;..."`, `SUN`, `OVER=1`, `FRAMES=40` where there are houses, `SIZE`, `WORLD=<folder>`, `TEXTURES=full`. Run them one at a time.
- House doors open by walking into them, not by E. One sits down only when facing the seat.
- People, clothes and motion files belong to other agents: fewest lines. Shops stay. Mixed line ends (CRLF in stage.rs, act.rs, npc.rs, near.rs and others): keep them.
