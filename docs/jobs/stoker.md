# Stoker

## 1. The job
The stoker feeds the fire at the power station, from year 192. Early it is a shovel, a heap of coal, a red door and ash by the barrow, shift after shift. From about year 232 machines feed the grates and the stoker watches them, rakes and clears. Without stokers the fire dies, the needle falls and the town goes dark.

## 2. What turns up
- **boiler to fire** (about 24 spells a year per station, a shift of six): the daily work, one spell of it as one case.
- **ash to clear** (about 14 a year per station).
- **flues to scrape** (2 a year): a cold boiler that somebody has to crawl into.

The rates are guesses, set so the fire takes most of a shift. An inventor's estimate that machine stoking cut the labour by three quarters (quoted in Scientific American) is why the days fall to less than half late.

## 3. What it does to people
A bad fire or a missing shift darkens the town. The ash greys the neighbours' washing, poor families pick warm cinders off the heap, and a child can step where it still glows. The stoker is licked by the flame, goes down in summer heat (a few die), coughs black, loses their back to the shovel and can be buried when the coal in the bunker slides. Some crawl into a flue and do not come out. A mate digs for them by hand. Whoever falls asleep on the coal is found by the engineer and may be put out of the station.

## 4. Threads
Asks: station engineer/blackout, doctor/burn, worn lungs and broken bone, mayor/feud in the town, lawyer/somebody accused. Nobody asks for the stoker's works.

## 5. Measured
`try_job.py` with all 84 cards side by side: the world fits together, 51,437 alive at the end. 75 stokers, busy 38 %. A year in 251-300: boiler 112, ash 64, flues 9. Dead a year: heat 0.10, bunker 0.04. Alone there are 21 stokers, busy 93 %: how many take it up depends on the other jobs at the station.

Three it printed:
- Helga Westergaard, 53, held a full head of steam through the coldest night anybody knew.
- Gloria Vargas, 35, went under when the coal in the bunker slid.
- Jaroslav Volkov, 73, picked warm cinders off the station's ash heap for the stove at home.

## 6. In the game
At six the shift goes down black into the red, and comes up black at six. You hear the shovel and the clang of the door, and smell coal and wet ash. Carts of clinker go to the heap, where people with sacks wait. When the dead walk, the stoker is the one who keeps the light on, and nobody else can stand the heat for long.

## 7. What the rules cannot do yet
1. Coal as a stock: the station does not run out of it by what is burnt. Only a chance brings "coal running short".
2. Shifts: the fire needs somebody day and night. A work is only so many days, and a card cannot say it must never stop.
3. `hands` cannot change with the years. Machine stoking can only shorten the days, not the shift.
4. A card cannot say how many a station needs: who takes up the job follows the work of all jobs there.
