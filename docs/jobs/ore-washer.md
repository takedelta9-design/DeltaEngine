# Ore washer (year 6 to 199)

## 1. The job
The washer breaks, sorts and washes what comes up from a mine, in cold water. Early it is hammers, sieves and troughs by a stream. Later a water wheel drives stamps that crush the ore (hands are caught under them from year 50). After year 199 the game's mines have no washer. Without one the ore lies in heaps, the waste goes into the stream and nobody holds the pond bank. Fear of the mine does not keep anyone away: this work is above ground.

## 2. What turns up
- **ore to wash:** 13 a year for each mine, up to 8 times that for a big one. The miner and the mine captain ask for some more. The mine pays; a nearly broke one gets no help from outside.
- **foul stream:** 0.5 a year for each mine village, more where it is dry or crowded. New catch pits make it a quarter as likely for eight years; after a bad job it is twice as likely for four.
- **pond bank giving way:** 0.018 a year, more in wet land and stormy years. A bank just held or rebuilt is sound for eight years.
- **colour in the pan:** 0.12 a year for each mine. The washer sees where the ore runs, and can be wrong.
- **sunk in the slimes:** rare. Somebody sinks in the soft waste of a pond, children most often.

All rates and dangers are guesses. Two numbers were seen only as search results: dressers were up to half the workers in some Cornish copper mines, and about 1.2 % of modern tailings dams have failed.

## 3. What it does to people
- **Helped:** clean water, a pond that holds, a new gallery, a child pulled out alive.
- **Not helped:** fever, gripes, dead fish, a lost beast, mud in houses, drowning, a feud, a child who falls behind at school. A burst pond fouls the stream weeks later.
- **The washer:** stiff hands and chills, worse in a hard winter, a hand under the stamps, colic, drowning while digging out the pond: then nobody comes home. Pride in a find or a held bank, shame after a wrong one.
- **The mine:** good ore washed away, a fine for a foul stream, damages after a burst pond. A wrong reading costs it only when the gallery was driven.

## 4. Threads
Asks for: healer, doctor, bonesetter, apothecary (ointment), mine captain (new gallery), mayor (feud), laboratory assistant (from 165), lawyer (from 170), teacher, labourer (rubble), and its own "foul stream" after bad washing or a burst pond. The miner and the mine captain ask for "ore to wash".

## 5. Measured (`try_job.py`, nothing to change)
36 washers in years 151 to 200, busy 56 %. A year: ore to wash 300 (7 % not done), foul stream 6.5, pond bank 0.7, colour 1.5, slimes 1.5; about 40 dead in 300 years. With all finished cards: 29 washers, busy 56 %, ore 266 (21 % not done), about 15 dead. "To look at": the pond bank is rare on purpose.

Three lives (all finished cards):
- Felix Luna held the pond bank through the night at 30.
- Roman Vorel, 35, could not hold it, and the mud went into the houses.
- Gudrun Lind, 19, sent the miners after a lode that was not there.

## 6. In the game
At 6 they walk down to the floors. Hammers knock, the wheel creaks, the stamps thud, and the stream below runs red or grey. At 17 they walk home with raw hands. When the dead walk, a washer knows which water below a mine can be drunk, where the slimes swallow whatever steps in, and what a cut pond bank would wash away.

## 7. What the rules cannot do yet
1. **Downstream.** A foul stream stays in the mine's village. Needed: `"who": "downstream"` for effects and `need`.
2. **Whoever does a job here.** A poisoned beast or a silted mill race can only be asked for as one of that job's works, and none fits.
3. **A filling level.** A mark is on or off: a pond that fills year after year cannot be counted.
4. **This year's weather.** `more` knows storms and frost, not a wet year or a flood.
5. **Who is put to it.** The lame and the old were sent to the washing floors. `draw` knows only the five traits.
6. **The late washing plant** belongs to no job. "ore to wash" stops at 199; later "foul stream" and the pond fall to labourer, miner or machine operator (`near`).
