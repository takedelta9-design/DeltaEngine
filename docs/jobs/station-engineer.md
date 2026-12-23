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
Asks: electrician/light in the house, technician/line down, fitter/engine to put together, fire fighter/house fire, police officer/theft, colliery manager/pumps failing, fish packer/spoiled fish, baker/no bread in the morning, mayor/feud in the town, lawyer/quarrel over land and somebody accused, doctor/burn and broken bone. Asked by: colliery manager (a strike at the pit), and the stoker (a dead fire). The pit's strike arrives only where the pit town has a station within a day, so it is seldom.

## 5. Measured
`try_job.py` with all 84 cards side by side: nothing that has to be changed, the world fits together, 51,437 alive at the end. 5 station engineers, busy 45 %. A year in 251-300: blackout 5.7, turbine 5.5, boiler 4.4, coal 2.8, power for the town 0.6. Alone it flags that last one as rare: it happens once per place. Dead a year: boiler 0.20, blackout 0.18, turbine 0.08, switchboard 0.02.

Three it printed:
- Nessa Nordahl, 49, died when a boiler burst; Dragan Marsh had been due to pass it as sound.
- Ralph Fisher, 71, died of cold in an unheated house while the town was dark, after a turbine ran out of true.
- Hilda Voll, 75, found her street dark so that others could have light.

## 6. In the game
At six the hum starts at the edge of town and the shift walks in. At dusk the windows light street by street. In a blackout there are candles, doors open, and people walk to the station to ask. When the dead walk, the engineer is the one who can keep the lamps and the pumps running, and the lit station is heard and seen from far off.

## 7. What the rules cannot do yet
1. A station feeds a region. A work to a `place`, and every `need` from it, stays in that one place. Needed: reaching every place a station serves.
2. A blackout cannot last: no state that holds for days and that the mending ends.
3. Coal is not a stock: burning does not use it up, so only chance and a strike make it run short.
4. `shut` and `till` from a work to a `place` go by way of the people reached. There is no "every business of the place".
5. Not a rule but another card: the electrician puts light into any house from 192, with or without a station (in one world the first lamp burnt 22 years before the first station ran). Their work would have to ask `place.mark/grid`.
