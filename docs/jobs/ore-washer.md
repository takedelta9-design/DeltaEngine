# Ore washer (year 6 to 199)

## 1. The job
The washer breaks, sorts and washes what comes up from a mine, in cold water. Early it is hammers, sieves and troughs by a stream. Later a water wheel drives stamps that crush the ore (hands are caught under them from year 50). After year 199 the game's mines have no washer. Without one the ore lies in heaps, the waste goes into the stream and nobody holds the pond bank. Fear of the mine does not keep anyone away: this work is above ground.

## 2. What turns up
- **ore to wash:** 13 a year for each mine, up to 8 times that for a big one. The miner and the mine captain ask for some more.
- **foul stream:** 0.3 a year for each mine village. More where it is dry or crowded.
- **pond bank giving way:** 0.022 a year for each mine village, more in wet land.
- **colour in the pan:** 0.08 a year for each mine. The washer sees where the ore runs, and can be wrong.
- **sunk in the slimes:** rare. Somebody sinks in the soft waste of a pond, children most often.

All rates and dangers are guesses. Two numbers were seen only as search results: dressers were up to half the workers in some Cornish copper mines, and about 1.2 % of modern tailings dams have failed.

## 3. What it does to people
- **Helped:** clean water, a pond that holds, a new gallery, a child pulled out alive.
- **Not helped:** fever, gripes, dead fish, a lost beast, mud in houses, drowning, a feud, a child who falls behind at school.
- **The washer:** stiff hands, chills, a hand under the stamps, colic, drowning while digging out the pond. Pride in a find or a held bank, shame after a wrong one. Bad washing is fined.

## 4. Threads
Asks for: healer, doctor, bonesetter, apothecary (ointment), mine captain (new gallery), mayor (feud), laboratory assistant (from 165), lawyer (from 170), teacher, labourer (rubble), and its own "foul stream" after bad washing. The miner and the mine captain ask for "ore to wash", so this card's own rate went down from 15 to 13.

## 5. Measured
`try_job.py`: nothing has to be changed. Washers, by fifty years: 3, 11, 24, 36, then none. In years 151 to 200: ore to wash 292 a year, foul stream 8.8, pond bank 0.6, colour 1.0, slimes 1.1; about 0.2 dead a year; busy about 55 to 65 % (worked out by hand). With the other three mine cards the washers are busier (ore to wash about 310 a year for 30 of them).

A test copy that kept washers to year 300 gave: ore washed well 84 %, badly 5 %, not at all 9 %; pond bank held 85 %, burst despite them 15 %.

"To look at": no washers in years 251 to 300 is meant. The child `age` ranges look dead to the tool, which samples only grown-ups; children do appear.

- **Harry Sawyer**, washer at 16. At 29 reads a new lode in the pan, at 32 holds the pond bank all night, at 34 cannot close his hands for weeks.
- **Siobhan Campbell**, miner who takes over the mine. At 58 has the colic that comes of the ore, at 59 reads a new lode, at 63 holds the pond bank.
- **Ailbe Lennox**, mine captain who washes too. At 48 reads a new lode, at 51 drowns digging out a settling pond.

## 6. In the game
At 6 they walk down to the floors. Hammers knock, the wheel creaks, the stamps thud, and the stream below runs red or grey. At 17 they walk home with raw hands. When the dead walk, a washer knows which water below a mine can be drunk, where the slimes swallow whatever steps in, and what a cut pond bank would wash away.

## 7. What the rules cannot do yet
1. **Downstream.** A foul stream stays in the mine's village. Needed: `"who": "downstream"` for effects and `need`.
2. **Whoever does a job here.** The miller's race silts up, the herder's cattle drink, the fisher's catch dies. Needed: `"who": {"at": "Mill and bakery"}`.
3. **Something that stays in a place.** A pond fills, a stream stays poisoned. Needed: a number per place that cards change and read in `more`, like `home.wear`.
4. **This year's weather.** `more` knows mean rain, not a wet year or a flood.
5. **Who is put to it.** The lame and the old were sent to the washing floors. `draw` knows only the five traits.
6. **A wage from the business.** Firm work is paid from the leader's own purse, or with `dues` by nobody (used here).
7. **The late washing plant** belongs to no job. "ore to wash" stops at 199; later "foul stream" and the pond fall to labourer, miner or machine operator (`near`).
