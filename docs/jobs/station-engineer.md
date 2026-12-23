# Station engineer

## 1. The job
The station engineer runs the power station and leads the people in it. The job begins in year 192. Early it is a loud hall, a hand on every switch and a coal heap watched by eye. Late it is gauges and a telephone at night. Without it there is no line into town, a shaking turbine runs on until the town goes dark, and nobody says no to a cracked boiler.

## 2. What turns up
- **power for the town** (once per place, only where a station is within a day): poles, the first switch, the first lamps. Some find a pole on their own ground.
- **turbine out of true** (about 1.4 a year per station, more for an old one).
- **boiler to pass as sound** (once a year per station): the signature that keeps the fire lit or stops it.
- **coal running short** (hard winters): the engineer shares out what is left, and somebody goes dark.
- **blackout**: by itself in frost and in the years of fast growth, and when the turbine, the coal, the boiler or a strike at the pit brings it.

All rates are guesses. One number to hold against the boilers: Hartford's records count about 365 boiler explosions in the USA in 1897. Here a station boiler bursts a few times in a hundred years.

## 3. What it does to people
The town sees lamps for the first time, and some will not walk under the wires. In a blackout children lie awake or sit round one candle, shops stand still, candles start fires, thieves come, and in late years the old die of cold. A boiler that bursts kills the people who feed it, and their families never forgive the one who passed it. The engineer is fetched out at night, eats away from home, takes flashes at the switchboard and grows hard of hearing. A dead mate under a turbine or a boiler is shame for years, and a lawyer.

## 4. Threads
Asks: electrician/light in the house, technician/line down, fitter/engine to put together, fire fighter/house fire, police officer/theft, colliery manager/pumps failing, fish packer/spoiled fish, baker/no bread in the morning, mayor/feud in the town, lawyer/quarrel over land and somebody accused, doctor/burn and broken bone. Asked by: colliery manager (a strike at the pit), and the stoker (a dead fire).

## 5. Measured
`try_job.py`: nothing that has to be changed. 50,766 alive at the end. There are only 4 power stations, so 4 engineers, busy 45 %. A year in 251-300: turbine 6.7, blackout 5.2, boiler 4.3, coal 2.9, power for the town 0.3 (it flags this as rare: it happens once per place). Dead a year: blackout 0.22, turbine 0.10, boiler 0.06.

Three it printed:
- Cormac Lynch, 50, never forgave Lucy Ashby: Lucy Ashby had passed as sound the boiler that burst and killed Callum Vidal (275).
- Nils Vinter, 69, lost Lena Sundberg, who died of cold while the town was dark; behind the blackout was a turbine out of true (271).
- Solveig Holmberg, 49, was cut off first when Signe Brandt shared out the last of the coal (297).

## 6. In the game
At six the hum starts at the edge of town and the shift walks in. At dusk the windows light street by street. In a blackout there are candles, doors open, and people walk to the station to ask. When the dead walk, the engineer is the one who can keep the lamps and the pumps running, and the lit station is heard and seen from far off.

## 7. What the rules cannot do yet
1. A station feeds a region. A blackout or a new line happens in one place only. Needed: a `need` for every place a station serves.
2. Power before the line: the electrician puts light into any house from 192, with or without a station. Needed: the electrician's work asking `place.mark/grid`.
3. A blackout cannot last: no number of days it goes on, and nothing that ends it.
4. The choice of who goes dark is chance. Needed: an effect picked by the engineer's traits among several.
5. A work to a `place` cannot reach the businesses of the place (mills that stand still), only people and their own jobs.
