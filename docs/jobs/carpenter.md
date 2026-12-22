# Carpenter

## 1. The job
The carpenter cuts and pegs the timber people live under and walk on. Early: adze, oak, pegs, neighbours on the ropes. Later: sawn wood and nails. The game has the title only up to year 184. Without the job houses stay half built, stairs and floors rot, ceilings come down and the old stop going upstairs.

## 2. What turns up
Rates are guesses. Cases a year in the whole land, years 101 to 150.

| work | when | a year |
|---|---|---|
| frame of a house | about 1 new home in 2, more near woods; lower this if the master builder asks for every house | 49 |
| rotten stairs | old, worn, wet homes | 64 |
| new floor | rich, worn, old homes | 58 |
| sagging beam | old, worn, wet homes | 20 |
| rail for old legs | people over 60, more if lame | 7 |
| rotten footbridge | places on a river, until the engineer comes (year 92) | 1 |

## 3. What it does to people
- Done well: a family moves in under new beams. Those who hauled together like each other better. An old person gets upstairs again.
- Done badly: a house that never stands straight. A wall that falls on a helper, which the carpenter carries for life. A heaved floor. A footbridge that goes down.
- Nobody comes: a winter in half a house, damp, a fall on rotten stairs, a ceiling in the night.
- The carpenter: falls (about 5 in 100 a year, 1 in 1000 dies of one), adze cuts (10 in 100), a slipping beam, a back that gives out, stolen tools.

## 4. Threads
Asks the bonesetter (before 90) and doctor (from 90) for bones and wounds, the healer for wound fever, police for stolen tools, the roofer when a ceiling takes the roof, the joiner when a floor makes a door stick. A crooked frame can become a sagging beam.
The master builder, roofer and others can ask for frames, stairs and floors. Joiner, roofer and sawyer stand in (joiner and smith for the rail).

## 5. Measured
`try_job.py`, with none of the cards above: nothing that has to be changed. 50,622 alive. Carpenters by half century: 13, 36, 75, 91. Busy about a fifth in 101 to 150 (by hand: the report prints only the last 50 years). Then a year: 3.7 falls (0.08 dead), 7.6 cuts, 0.6 slipped beams (0.04 dead), 5.1 bad backs.
To look at: nobody does it in 251 to 300 (see 7). Nobody is lame in so small a world.
After 184 this card alone lets about 1 a year die on rotten stairs and 0.6 under ceilings. With stand-ins for joiner, roofer and sawyer they do those jobs, 13 % badly, and almost nobody dies.
Over 700 a year die in England of falls on home stairs (RoSPA, HSE report RR1228), about 0.6 for 50,000 people. I found no fall rate for carpenters of 1700 to 1880. I saw search summaries only, not the pages.

Three lives:
- Alba Marino opens her own builders. At 25 she sends Luisa Torres up a frame that was not yet pinned. At 29 she dies in a fall from a frame herself.
- Tove Thorsen raises a wall that comes down on a neighbour. A year later her back gives out.
- Linnea Hedlund raises a frame that leans, builds a footbridge the whole place walks over, falls off a frame and will not go up high again.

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
