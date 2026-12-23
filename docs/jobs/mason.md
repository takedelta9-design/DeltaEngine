# Mason

## 1. The job
Builds walls and chimneys and keeps the wet out. Early with stone, lime and a hod. Late with brick and cement, on safer sites. Without a mason houses get no walls, stay damp, and old walls fall on sleepers.

## 2. What turns up
Rates are guesses unless a source is named.
- **walls of a house**: a new house asks for them itself in 15 of 100 cases, the master builder for 4 in 10 of his. One set of walls a house. 25 days for two.
- **damp wall**: 11.5 of 1000 homes a winter, more if old, worn or wet and after a hard winter, fewer after year 180. With what others send, late that is about 3 % of homes. The English Housing Survey found damp in 4 to 5 % (2022 to 2024).
- **chimney to build**: 6 of 1000 homes (a tenth of that where a mason has built one in the last 60 years), and after 6 of 10 new walls until year 260.
- **leaning wall**: 1.6 of 1000 homes, far more when old and worn. Walls put up badly can lean years later.
- **cracked oven**: 8 of 100 bakeries a year.
- **well to line**: 5 of 100 places a year, until year 230.
- **Dangers**: falls, a worn back (four times as likely by 55; a US survey found back pain in 72.5 % of bricklayers), hands or an eye eaten by lime, stone dust, hard winters that stop work.

## 3. What it does to people
- Helped: a dry house, no smoke, a wall propped in time, bread, clean water.
- Not helped: the house wears, mould, fever, a wall that kills, a foul well.
- Done badly: the damp returns the next winter, or behind cement. A chimney catches fire or its fumes kill. A new wall falls on the family: the news, shame, a lost name. A wall put up badly is damp or leans years later, and the story leads back to the walls. A client pays for a crooked wall. (The quarrel over where a new wall stands is the master builder's.)
- The mason: proud of the first walls, shows them to the children. A fall ends in death, a broken bone or bruises. Back, hands and lungs wear. A fall may leave a fear of heights that ends the trade.

## 4. Threads
Asks: bonesetter, doctor, healer (falls, fallen walls, damp, foul wells, lungs), apothecary (hands), watchman and fire fighter (chimney fire), baker (no bread), roofer and metalworker (where damp comes from), carpenter (rotten floor), joiner (door after propping), labourer (rubble), stonecutter (doorway).
Asked: the master builder for walls. Many others ask for damp walls, the fire fighter, smith and watchman for chimneys.

## 5. Measured
`try_job.py` with all finished cards beside it: nothing that has to be changed. Years 251 to 300: 163 masons, busy 30 %. A year: 575 damp walls (10 % badly), 186 walls (21 % never built, mostly for want of money), 96 chimneys, 66 leaning walls, 8 ovens, 1.7 falls, 4.1 bad backs, about 0.1 dead.
- Robert Wright of Bradbourne began at 16, fell from a scaffold, lost an eye to lime, and died in another fall at 17.
- Harald Skov, 32: a wall that was propped in time. Behind it: it began to lean, and behind that the walls had gone up six years before.
- Ema Pavlov, 75: the wall that was propped and moved again. Behind it: walls put up eight years before.

Left in "to look at": well to line, 0 a year. Right, the last wells are dug in year 230.

## 6. In the game
At 7 lime is mixed. All day the trowel rings and a hod goes up a ladder. At noon bread on the wall. In frost the site stands quiet with half a wall.
When the dead walk: bricks up doors and windows, walls a yard, knows which wall will not hold, lines a well inside the walls.

## 7. What the rules cannot do yet
1. No home knows who built it. `after` brings the damp or the lean back, but whoever is near is sent, and `after` is ten years at most.
2. A home has only age, wear and the marks cards set: nothing says stone, brick or timber, or whether an old house has a chimney.
3. Work asked for cannot wait out the frost. `place.warm` is a yearly mean and frost is by region, so warm places get hard winters too.
4. No effect takes money from a purse without giving it to somebody: a winter without wage is only a feeling.
5. A place has no walls. Nothing is safer because a mason walled it.
