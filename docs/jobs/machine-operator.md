# Machine operator

## 1. The job
From year 200 the mine has machines, and somebody to run them: rock drills, crushers, belts, later loaders. Early it is about 1900: dry drills, bare belts, no earmuffs. Late it is about 2000: water on the drill, locks on the switches, a cab. The noise, the dust and the shaking stay with a person for life. Without this job the miners drill by hand, a jammed crusher stands, and the mine loses money.

## 2. What turns up
All rates are guesses. They are set so that an operator is busy three days in four.

| work | how often |
|---|---|
| drill to run | 3.6 a year at a small mine, up to 18 at a big one; 30 days for two |
| jammed machine | 2 to 8 a year by size; fewer late, double after a new machine, more in hard frost |
| new machine below | once in about 8 years at each mine, twice as often at a rich one |
| caught in a machine | only when a hand goes into the belt; urgent, two people |

Dangers: a hand in the rollers, dust off the drill, going deaf, white fingers, backing the loader into a mate (from year 215). Deaf people get caught, and run others down, more often.

Real numbers behind the dangers:
- US mines lost 329 in 100,000 a year in 1911-15 (CDC) and about 30 in 2000 (NIOSH).
- Half of metal miners have damaged hearing by 50 (NIOSH 2001-103).
- A quarter of machinery accidents are in repair work, and conveyors are among the worst (NIOSH).

These come from search summaries. The pages were not opened.

## 3. What it does to people
- **The operator.** Gets caught, loses hearing and feeling in the fingers, coughs. Can be killed by the belt, or by a charge left in the rock. Can kill: throws the switch with the helper inside, or backs over one of the shift. That shame does not leave quickly.
- **The one who is caught.** Waits while somebody takes the rollers apart, and is tied to that person after.
- **At home.** Family hear the cough through the wall, or say everything twice.
- **The mine.** A drilled face pays, a stopped crusher costs. A death brings a lawyer, anger at home, and men who will not go down.
- **The others.** A new machine "does the work of six". There is anger, sometimes a brawl.

## 4. Threads
It asks: doctor (`broken bone`, `deep wound`, `worn lungs`), lawyer (`somebody accused`), mine captain (`men who will not go down`, `bad air below`, `new gallery`), miner (`cave-in`), fitter (`engine to put together`), machinist (`worn bearing`), engineer (`engine that fails`), police officer (`brawl in the street`), barkeeper, innkeeper, storekeeper.

No finished card asks for its works. Miners, fitters and mechanics stand in when no operator is free. A miner's roof fall stays the miner's.

## 5. Measured
`try_job.py`, this card with the plumber's only, years 251 to 300: "nothing that has to be changed", nothing to look at. 35 operators, busy 77 %. 50,590 people live at the end.

| a year | cases | done well | badly | by themselves | not |
|---|---|---|---|---|---|
| drill to run | 121 | 81 % | 5 % | 4 % | 10 % |
| jammed machine | 73 | 52 % | 7 % | 17 % | 24 % |
| new machine below | 4.4 | 84 % | 11 % | 1 % | 4 % |
| caught in a machine | 0.9 | 79 % | 7 % | 7 % | 7 % |

Of 100 operators a year, late: 2.5 catch a hand, 1.3 get the dust, 1.9 go hard of hearing, 1.6 get white fingers. Deaths are very few and swing from run to run: about 3 to 5 in 1,000 a year before year 250, 0.5 to 1.5 after. A belt started with somebody inside is kept rare (4 in 1,000 jams done badly), so that it is one cause among several.

Three lives it printed:
```
211  Rocco Morales, 37: dies when the belt was started with them inside it. He leaves 4 children.
211  Lea Marino, 37: threw the switch with Rocco Morales still inside the machine.
     A year later she won the drilling match at the summer fair.
235  Lily Miller, 65: waited with an arm in the rollers while Moira Clancy took them apart.
237  Moira Clancy, 43: stopped the rollers and got Manuel Wright out.
216  Karin Madden, 50: could no longer feel a button well enough to do it up.
221  Karin Madden, 55: was the first at the mine to run the new machine.
```

## 6. In the game
Six: the compressor starts and the whole village knows the shift is down. Morning: the drill thuds under the floor of the nearest houses. Noon: one of them eats apart and talks too loud. Afternoon: the crusher stops, the yard goes quiet, somebody runs for help. Four: they come up grey, hands still buzzing. Evening: at the inn somebody asks twice what was said.

When the dead walk: the operator can start an engine and clear a jam. A running drill draws the dead, as a lure or a mistake. A deaf one is a bad night watch, and white fingers are slow at reloading.

## 7. What the rules cannot do yet
1. A `need` carries no cause. The doctor cannot know it is drill dust or a crushed hand, so the risk is anybody's and nobody loses fingers. Either a `need` carries the cause, or the doctor's card reads a mark such as `person.mark/dust`.
2. No machine takes a job away. No effect lets somebody go or changes how many hands a mine wants.
3. The family of a killed mate cannot be reached. `family` and `kin` are the worker's. The widow cannot turn on the driver.
4. No job can make one mine safer. The metalworker's `guard for a machine` is not in the roster, leaves out the Mine and sets no mark.
5. The coal pit has no machine operator. Its hands are miners and hoist operators (`trades.rs`), so nobody runs a coal cutter.
6. `p` is thrown for each of the `mates`, so "one mate did it" cannot be said. The switch memory uses `crew`, and is lost when no helper was free.
