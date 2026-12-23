# Watchman

## 1. The job
Awake while the others sleep, paid by the village hall, until year 129. He walks the streets, answers whoever knocks after dark, and has to see a fire before the roof is alight. From year 130 the hall is a town hall and the title is gone. Without him a night fire is seen late, strangers walk in, whoever lies out in the frost stays there, and thieves are bolder. Nobody under 18 is taken on.

## 2. What turns up
All rates are guesses. A year in the whole land, years 101 to 129, all cards:
- **night round**: a season of nights (20 days of work), 4 a year in each place, more in big ones. About 130.
- **fire seen in time**: 0.0027 a year in each home, more in cold, worn or old people's homes and in a hard winter (2.5 times). About 5.
- **stranger at the gate**: 2 a year in each place, more in big ones, on the coast and after a failed harvest. About 80.
- **out in the cold**: somebody lies out on a winter night where it freezes: the old, the grieving, drinkers (4 times), in a hard winter (3 times). About 2.

One watchman to a village is a guess too. Berlin, a big city, had 160 watchmen and 10 sergeants in 1843 ([source](https://germanhistorydocs.org/en/from-vormaerz-to-prussian-dominance-1815-1866/night-watchmen-in-berlin-c-1840)). The try has 2 to 5 deaths for 100 night fires. England had 251 fire deaths in the year to March 2024 ([source](https://www.gov.uk/government/statistics/fire-and-rescue-incident-statistics-england-year-ending-march-2024/fire-and-rescue-incident-statistics-england-year-ending-march-2024)), about 1 for 100 house fires (the count of fires, about 27,000, is from memory).

## 3. What it does to people
- **Helped:** the family gets out and thinks well of him. Who is carried in out of the frost is a friend.
- **Not helped:** the house is damaged or gutted, the old and very young die first, the family fears fire, the town quarrels over a death. A thief gets in.
- **A bad watch:** somebody is got out of bed for nothing, or the town hears when they came home. Grudges.
- **The watchman:** pride in a glow seen; shame for a late alarm, deep if somebody burned. Chills, falls, blows in the dark (rarely deadly). He cannot sleep by day, and some drink: they are marked for it and are found asleep four times as often.
- **Who struck him:** ashamed, with a police record.

## 4. Threads
He asks: police officer (theft, brawl), herdsman (stray cattle), mason, carpenter, roofer (after a fire), doctor, healer, bonesetter, mayor (feud after a death), lawyer (whoever struck a watchman dead).
The police officer card reads how many watchmen a place has: with one, 6 thefts and 8 brawls come where 10 did. Others ask his works; without him the constable or fire fighter do them half as well.

## 5. Measured
`try_job.py` with all 41 finished cards: nothing that has to be changed. Years 101 to 150 (none after 129, so the numbers are low): 10 watchmen, busy 74 %. Rounds 134 a year: 60 % done, 6 % badly, 18 % by people themselves, 17 % not at all. Fires 4.7 (0.1 dead), strangers 76, out in the cold 1.7.
With the plumber alone: 17 watchmen, busy 71 %, 74 % of rounds done, 11 % not. With all cards the hall has many trades to fill.
To look at: the failed harvest (the report looks at every 20th year and met none; one year in thirty fails), and weariness, which nobody has.
- Emil Dahl, 38: "saw the glow at Halvar Fjeld's and got them all out", and the same year "saw the fire at Marit Forsberg's too late".
- Mairead Hogan, 58 to 61: "saw through a smooth talker at the gate and kept him out", "saw the glow at Conall Dunn's", "went past Kenneth Kearney in the dark and found them only on the way back".
- Esteban Vega, 44 to 53: twice "was found asleep on watch", then "saw through a smooth talker at the gate".

## 6. In the game
At nine he takes lantern and horn and bars the gate. He calls the hours, looks at doors, byres and chimneys, and at five goes to bed as the baker gets up. Heard: the call, the horn, "Fire!". Seen: a lantern moving, a man asleep in a doorway. When the dead walk he sees the first one at the door, and the gate question is "is this one bitten?"

## 7. What the rules cannot do yet
1. **A watch stops no fire.** The world's great fires come as often with or without one; only thefts and brawls of the cards know of him.
2. **No night.** `hours` change nothing; no work can happen "at night".
3. **Only somebody of the place.** With no free watchman, the next village's answers the gate.
4. **A stranger is nobody.** He cannot be the thief or be found dead.
5. **No fetching.** He cannot run for the midwife or healer in a case that is already there.
6. **No dismissal, no choice.** Found asleep he keeps the job; the old or lame are not preferred.
7. **No late watchman.** A night guard at works, stores or hospitals needs a title in `trades.rs`.
