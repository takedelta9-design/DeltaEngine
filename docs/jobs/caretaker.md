# Caretaker

## 1. The job
From year 160 a larger school has somebody who keeps the building: stove or boiler, coal and ash, windows, cellar, keys.
Without one the stove goes out in a frost, teachers mend windows, rats stay under the floor, and nobody sees the child who does not go home.

## 2. What turns up
- **school heating**: two frosts a winter for a school, more in a hard one, none where it is warm. Cold rooms make children ill. A school left cold can be shut.
- **broken window**: two a year for a school, more in gales and big schools. A bad pane breaks again and the same caretaker comes back to it. Left open, it lets things into the cellar.
- **something in the cellar**: about one school in two a year, more with rain, a river, age. Rats, a sleeper, bottles, noises. A school cat makes it rarer.
- **child who will not go home** (added): ages 6 to 14, far more after grief or fear, or from a bad or crowded home.

All rates are guesses.

## 3. What it does to people
- Helped: children thaw at the stove. A child gets a place by the boiler, less grief and a friend. A tramp gets soup.
- Not helped: fevers, rats, a child alone who falls behind.
- The caretaker: ladder, boiler, back, the dust of old pipe wrapping that reaches the lungs 10 to 30 years later, the only key when money is missed, things seen that were not meant to be seen. A stove let out, talk about a child's home or the missing money can cost the work.
- A death at the boiler or off the roof leaves the head ashamed, the staff with what they found, and a family that does not forgive.
- About 8 injuries a year for 100 caretakers. School custodians in Vancouver had 12.2 per 100 full-time in the school year, 7.0 in summer (2011, from a search summary, not the paper). Deaths are a guess: a few in fifty years.

## 4. Threads
- Asks: doctor (burn, broken bone, deep wound, high fever, weak heart, worn lungs), mayor (school money), teacher (hungry child, child that falls behind), head teacher (child who does not come), police officer (quarrel at home, somebody missing), barkeeper, storeroom hand, accountant, lawyer.
- Asked by: teacher (school heating).

## 5. Measured
`try_job.py` with 94 cards, years 251 to 300: 197 caretakers, busy 15 %, nothing that has to be changed, 50,750 alive. A year: 139 frosts, 682 windows, 124 cellars, 33 children. Ladder 5.6, boiler 2.2, back 10, lagging 2.8, seen too much 18. Deaths 0.06 a year.
US districts plan one custodian for 225 to 325 pupils. The game has more caretakers than that; a card cannot change their number.
- Milena Rafferty, 63, year 295: "had sent Karel Dobrev up on to the school roof." Behind it: Karel Dobrev fell off a ladder.
- Maeve Rossi, 54, year 299: "was turned out of the work, though nothing was ever proved." Behind it: saw something at the school that was not meant to be seen.
- Wendy Barlow, 7, year 161: "had the whole street talking about home, after Inga Jensen had seen too much."

## 6. In the game
At five a lamp in the cellar, the shovel on coal, the first smoke of the day. At eight the swept step. By day putty and ladder. At four a child still by the boiler. At seven the round with the keys. When the dead walk: every key to the biggest building, the coal, and which child has nobody at home. Nothing of this is built.

## 7. What the rules cannot do yet
1. A business has no `wear`. A window never mended or a bad boiler does not harm the school building. Needed: `wear` and `firm.wear` for businesses.
2. A `need` for a home goes to somebody's home. So a fire from the school boiler or a theft from the school cannot be asked for.
3. No `who` for "the pupils of this school". `street` and `all` with an age filter only reach children of the school's own place.
4. `other` cannot be picked by facts (a parent, somebody poor and alone). `more` can only drop the one who was picked.
5. Nobody can hold a secret and tell it later. "Saw too much" can only act at once.
