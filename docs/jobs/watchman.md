# Watchman

## 1. The job
Awake while the others sleep, paid by the village hall, until year 129. He walks the streets, answers whoever knocks after dark, and has to see a fire before the roof is alight. From year 130 the hall is a town hall and the title is gone. Without him a night fire is seen late, strangers walk in, and whoever lies out in the frost stays there.

## 2. What turns up
All rates are guesses. A year in the whole land, years 101 to 129:
- **night round**: a season of nights (30 days of work), 4 a year in each place, more in big ones. About 330.
- **fire seen in time**: 0.004 a year in each home, more in cold, worn or old people's homes. About 10.
- **stranger at the gate**: 2 a year in each place, more in big ones and on the coast. About 180.
- **out in the cold**: somebody lies out on a winter night where it freezes, mostly the old and grieving. About 4.

One watchman to a village is a guess too. Berlin, a big city, had 160 watchmen and 10 sergeants in 1843 ([source](https://germanhistorydocs.org/en/from-vormaerz-to-prussian-dominance-1815-1866/night-watchmen-in-berlin-c-1840)). The try has 2 to 5 deaths for 100 night fires. England had 251 fire deaths in the year to March 2024 ([source](https://www.gov.uk/government/statistics/fire-and-rescue-incident-statistics-england-year-ending-march-2024/fire-and-rescue-incident-statistics-england-year-ending-march-2024)), about 1 for 100 house fires (the count of fires, about 27,000, is from memory).

## 3. What it does to people
- **Helped:** the family gets out and thinks well of him. Who is carried in out of the frost is a friend.
- **Not helped:** the house is damaged or gutted, burns, the old and very young die first, the family fears fire, the town quarrels over a death. A thief gets in.
- **A bad watch:** somebody is got out of bed for nothing, or the town hears when they came home. Grudges.
- **The watchman:** pride in a glow seen; shame for a late alarm, deep if somebody burned. Chills, falls, blows in the dark (rarely deadly). He cannot sleep by day, the house must creep, some drink.

## 4. Threads
He asks: police officer (theft, brawl), herdsman (stray cattle), mason, carpenter, roofer (after a fire), doctor, healer, bonesetter (burns, chills, wounds, bones), mayor (feud after a death), fire fighter (from 130). Others may ask his three works; without him the constable or fire fighter do them half as well.

## 5. Measured
`try_job.py`: nothing that has to be changed. Yearly averages (none after 129, so the last column is low):

| years | 1-50 | 51-100 | 101-150 |
|---|---|---|---|
| watchmen | 5 | 17 | 23 |
| night rounds | 35 | 146 | 190 |
| fires (dead) | 1.2 (0.04) | 5.1 (0.14) | 5.9 (0.10) |
| strangers | 20 | 83 | 107 |
| out in the cold | 0.5 | 1.7 | 2.3 |
| his own dangers | 1.2 | 5.4 | 6.3 |

"Busy" is printed only for years 251-300. A copy of the card with counting works showed that a watchman did 65 to 75 of 100 rounds. Computed from that: busy 60 % at first, then 75 to 80 %.

Lives it printed:
- "what happened to Nikola Zorin. Behind it: lost Nikola Zorin; and behind that: Nikola Zorin, in a fire that was seen too late; and behind that: Petra Marek, a fire broke out at home in the night."
- Malachy Moran, watchman, 45 to 50: "went past Kathleen Rennie in the dark and found them only on the way back", "carried Una Kerr in out of the frost", "took to the bottle to get through the nights".
- Carmen Monti, 31 to 37: "was set upon on the night round", "was on watch the night somebody burned at Alberto Delgado's", "took to the bottle".

The "to look at" are right: nobody after 129; the two age ranges are about children and the check reads only grown-ups; a try without other jobs has hardly anybody weary, but watchmen are.

## 6. In the game
At nine he takes lantern and horn and bars the gate. He calls the hours, looks at doors, byres and chimneys, and at five goes to bed as the baker gets up. Heard: the call, the horn, "Fire!". Seen: a lantern moving, a man asleep in a doorway. When the dead walk he sees the first one at the door, and the gate question is "is this one bitten?"

## 7. What the rules cannot do yet
1. **A watch prevents nothing.** Thefts, brawls and the world's great fires come as often with or without one; a card can only add trouble when it fails. Needed: a fact like `place.watched`, read by `more` and the great fires.
2. **No night.** `hours` change nothing; no work can happen "at night".
3. **Only somebody of the place.** With no free watchman, the next village's answers the gate.
4. **`need` cannot choose.** From a place it takes any grown-up: stray cattle may land on a smith.
5. **A stranger is nobody.** He cannot be the thief or be found dead.
6. **No fetching.** He cannot run for the midwife or healer in a case that is already there.
7. **No dismissal, no choice.** Found asleep he keeps the job; the old or lame are not preferred.
8. **No late watchman.** A night guard at works, stores or hospitals needs a title in `trades.rs`.
