# Findings for pull request #381, checked by a second reader

### docs/LIVES.md still describes the removed code as if it were there
docs/LIVES.md:437 (small, yes)
What goes wrong: Somebody who reads LIVES.md to work on deaths (lane 7 has to) is told that `By::Risen` exists and may be used, that a save line can say `killed|bitten`, and that the 30/45/60 day figures come from the rules of `risen.rs`. After this pull request the first does not compile, the second is thrown away when a save is read, and the third file is gone. ENGINE.md was cleaned, this file was not. Unlike PLAN.md, LIVES.md has no line at the top saying it is out of date.
Sceptic: Checked at origin/claude/city-maker. Line 366 cites the rules of `risen.rs` (deleted), line 437 offers `By::Risen` (the enum is now `enum By { Stranger }`), and line 441 says a save line can hold `killed|bitten` (`fall()` in src/saves.rs returns None for "bitten"). LIVES.md has no note that it is out of date, while PLAN.md has one. Only a document is wrong; no program behaves wrongly.
Fix: In docs/LIVES.md delete the `By::Risen` sentence (437), write `killed` instead of `killed|bitten` (441), and drop the paragraph at 366 or mark it as past. The other old plans can wait.

### "All 29 tests of worldsim pass" does not say that 6 of them do nothing without a world, among them the one this pull request changes
worldsim/src/people/sane.rs:156 (small, yes)
What goes wrong: Run as in CI (no WORLD variable), `a_death_leaves_a_gap` returns on its first line and counts as passed. The same goes for the four other tests in sane.rs (lines 8, 27, 92, 412) and `people_talk` in folk.rs (line 400). They print nothing, not even SKIPPED. The pull request edits the body of `a_death_leaves_a_gap`, the only test that runs the changed part of fallen.rs, and its text does not say whether it was ever run with a world. It mentions the skipping for the tests of the game only.
Sceptic: The six tests (sane.rs lines 8, 27, 92, 156, 412 and folk.rs line 400) begin with `let Ok(w) = std::env::var("WORLD") else { return }`, so without WORLD they pass silently. The author's script for this pull request (pr1.sh) sets no WORLD, so `a_death_leaves_a_gap`, whose body was edited, never ran there. The reviewer reports that it passes with a world; I did not repeat that run. The code change itself only takes out one branch of an enum. What is incomplete is the statement.
Fix: Add one sentence to the pull request text: 6 of the 29 need WORLD=<folder>, and `a_death_leaves_a_gap` was run with one and passes. No code change.
