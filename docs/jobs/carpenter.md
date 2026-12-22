# Carpenter

## 1. The job
The carpenter cuts and pegs the timber people live under and walk on. Early: adze, oak, pegs, neighbours on the ropes. Later: sawn wood and nails. The game has the title only up to year 184. Without the job houses stay half built, stairs and floors rot, ceilings come down and the old stop going upstairs.

## 2. What turns up
Rates are guesses. Cases a year in the whole land, years 101 to 150.

| work | when | a year |
|---|---|---|
| frame of a house | 1 new home in 5 of its own, more near woods; the master builder asks for more | 38 |
| rotten stairs | old, worn, wet homes | 48 |
| new floor | rich, worn, old homes | 48 |
| sagging beam | old, worn, wet homes | 14 |
| rail for old legs | people over 60, more if lame | 6 |
| rotten footbridge | places on a river, until the engineer comes (year 92); about 2 a year before | 0 |

## 3. What it does to people
- Done well: a family moves in under new beams. Those who hauled together like each other better. An old person gets upstairs again.
- Done badly: a house that never stands straight. A wall that falls on a helper, which the carpenter carries for life. A heaved floor. A footbridge that goes down.
- Nobody comes: a winter in half a house, damp, a fall on rotten stairs, a ceiling in the night.
- The carpenter: falls (about 5 in 100 a year, 1 in 1000 dies of one), adze cuts (10 in 100), a slipping beam, a back that gives out, stolen tools.

## 4. Threads
Asks the bonesetter (before 90) and doctor (from 90) for bones and wounds, the healer for wound fever, police for stolen tools, the roofer when a ceiling takes the roof, the joiner when a floor makes a door stick. A crooked frame can become a sagging beam.
The master builder, roofer and others can ask for frames, stairs and floors. Joiner, roofer and sawyer stand in (joiner and smith for the rail).

## 5. Measured
`try_job.py`, with the master builder's, mason's, roofer's and plumber's cards beside it: nothing that has to be changed. 50,103 alive. Carpenters by half century: 9, 24, 47, 65. Busy about a fifth in 101 to 150 (by hand: the report prints only the last 50 years). Then a year: 2.1 falls (0.08 dead), 4.4 cuts, 0.4 slipped beams (0.06 dead), 2.4 bad backs.
To look at: nobody does it in 251 to 300 (see 7). The roofers then do 95 % of the stairs and beams and 70 % of the frames, about 13 % badly.
With no other card, after 184 about 1 a year die on rotten stairs and 0.5 under ceilings.
Over 700 a year die in England of falls on home stairs (RoSPA, HSE report RR1228), about 0.6 for 50,000 people. I found no fall rate for carpenters of 1700 to 1880. I saw search summaries only, not the pages.

Three lives:
- Harald Nyberg of Hallby falls off a frame at 17 and again at 30, puts up a rail that comes away, raises a frame that leans from the first day, and dies in an accident at 37.
- Padraig Devlin takes over Popov Builders at 42, raises a frame for Nell Miller that leans from the first day, and dies in an accident at 48.
- Ciara Moran of Rosrona, 81, still carries what happened to Roisin Moran, who died under a wall that came down at the raising of Colm Pokorny's house.

## 6. In the game
At six a stone on the adze. By day mallet, long saw, boards slapping down. On raising day "heave", then a green bough on the ridge. At night a stair creaks and a beetle ticks in an old beam. When the dead walk the carpenter boards windows, bars doors, pulls out the stairs for a ladder, builds fences and lookouts, cuts bridges. Hammering brings the dead.

## 7. What the rules cannot do yet
1. No carpenter after 184: the late words of Builders in `trades.rs` have none. So no power saw or nail gun.
2. After a `kill` of the worker, `mates` and `boss` reach nobody. The card puts them above it, so they cannot depend on the death.
3. A work cannot wait for another: a frame needs no beams or planks first.
4. A raising cannot use neighbours as hands: one `other`, and no days saved.
5. Nothing comes years later: 1 in 17 British carpenters born in the 1940s, with over ten years' work before 30, get mesothelioma (Rake 2009).
6. Homes have no stairs or material: a hut gets rotten stairs, a stone house a frame.
7. `try_job.py` cannot measure an old job, and prints busy in millions of percent when only stand-ins work.
