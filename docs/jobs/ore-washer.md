# Ore washer (year 6 to 199)

## 1. The job
The washer breaks, sorts and washes what comes up from a mine, in cold water. Early it is hammers, sieves and troughs by a stream. Later a water wheel drives stamps that crush the ore (hands are caught under them from year 50). After year 199 the game's mines have no washer. Without one the ore lies in heaps, the waste goes into the stream and nobody holds the pond bank. Fear of the mine does not keep anyone away: this work is above ground.

## 2. What turns up
- **ore to wash:** 13 a year for each mine, up to 8 times that for a big one. The miner and the mine captain ask for some more. The mine pays; a nearly broke one gets no help from outside. Where no washer comes, the miners often wash it themselves.
- **foul stream:** 0.5 a year for each mine village, more where it is dry or crowded. New catch pits make it a quarter as likely for eight years; after a bad job it is twice as likely for four.
- **pond bank giving way:** 0.018 a year, more in wet land and stormy years. A bank just held or rebuilt is sound for eight years. After the washers are gone, late banks give way a third as often.
- **colour in the pan:** 0.12 a year for each mine. The washer sees where the ore runs, and can be wrong.
- **sunk in the slimes:** rare. Somebody sinks in the soft waste of a pond, children most often.

All rates and dangers are guesses. Two numbers were seen only as search results: dressers were up to half the workers in some Cornish copper mines, and about 1.2 % of modern tailings dams have failed.

## 3. What it does to people
- **Helped:** clean water, a pond that holds, a new gallery, a child pulled out alive.
- **Not helped:** fever, gripes, dead fish, a lost beast, mud in houses, drowning, a feud, a child who falls behind at school. A burst pond fouls the stream weeks later.
- **The washer:** stiff hands and chills, worse in a hard winter, a hand under the stamps, colic, drowning while digging out the pond: then nobody comes home. Pride in a find or a held bank, shame after a wrong one.
- **The families of those the mud drowned** never forgive the mine.
- **The mine:** good ore washed away, a fine for a foul stream, damages after a burst pond. A wrong reading costs it, and shames the washer, only when the gallery was driven.

## 4. Threads
Asks for: healer, doctor, bonesetter, apothecary (ointment), mine captain (new gallery), mayor (feud), laboratory assistant (from 165), lawyer (from 170), teacher, labourer (rubble), and its own "foul stream" after bad washing or a burst pond. The miner and the mine captain ask for "ore to wash".

## 5. Measured (`try_job.py` with the newest cards of all jobs, nothing to change)
28 washers in years 151 to 200, busy 80 %. A year: ore to wash 286 (2 % not done), foul stream 8.2 (1 % not), pond bank 0.6, colour in the pan 1.2, slimes 0.8. About 18 dead by this card in 300 years. "To look at": the pond bank and the slimes are rare on purpose. The share of ore left unwashed moved between 2 and 26 % in the runs of this review, with the wait, the number of washers and the money of the mines.
- `138 Gunnar Rask, 17: saw Torsten Rask drawn out of the slimes alive. Behind it: Torsten Rask, sank in the slimes of a washing pond.`
- `84 Zora Krupa, 60: washed good ore away with the waste.`
- `155 Nina Holm, 36: by drowning in the slimes of a settling pond. Behind it: went under while digging out the settling pond.`

## 6. In the game
At 6 they walk down to the floors. Hammers knock, the wheel creaks, the stamps thud, and the stream below runs red or grey. At 17 they walk home with raw hands. When the dead walk, a washer knows which water below a mine can be drunk, where the slimes swallow whatever steps in, and what a cut pond bank would wash away.

## 7. What the rules cannot do yet
1. **Downstream.** A foul stream stays in the mine's village. Needed: `"who": "downstream"` for effects and `need`.
2. **Whoever does a job here.** A poisoned beast or a silted mill race can only be asked for as one of that job's works, and none fits.
3. **A filling level.** A mark is on or off: a pond that fills year after year cannot be counted.
4. **This year's weather.** `more` knows storms and frost, not a wet year or a flood.
5. **Who is put to it.** The lame and the old were sent to the washing floors. `draw` knows only the five traits.
6. **The late washing plant** belongs to no job. "ore to wash" stops at 199; later "foul stream" and the pond fall to labourer, miner or machine operator (`near`).
