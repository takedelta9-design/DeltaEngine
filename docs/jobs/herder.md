# Herder (herder, stock farmer)

## 1. The job
Hay in summer, and in autumn to market with every beast the loft cannot feed. Early that is a walk to town and a purse carried home, late a big byre, a slurry pit and a buyer who sets the price.
Without the job there is no cattle plague, empty loft or bad market.

## 2. What turns up
Every work happens to a herd business, so the herder sees to their own herd, and what is lost comes out of its till. A year in the whole land, years 251 to 300. The rates are guesses.
- **autumn market** and **winter fodder**: one of each for each herd (313 and 315). A good market adds a little to the till, a bad one takes more.
- **hay rotting in the rain** 22: more in wet places and where the harvest failed.
- **cattle plague** 2.5 (6 in years 151 to 200), Herds and Farm, more in larger places. A farm that has had it is left in peace for eight years, until new beasts are bought. The model is rinderpest: Dutch waves in 1713-20 and 1744-65, up to 90 % of a herd.
- **herd to restock** 5.3: only after a loss. Bought from another breeder, paid out of the till and the purse.
- **bull to choose** 19. A badly chosen bull is remembered at that farm for six years.

## 3. What it does to people
- The herder: money, shame after a bad market, grief after a plague or a starved winter, pride in the best price and in a herd built up again. A herd that loses more than it earns goes broke: with the four herd cards about 1 herd in 12 ever does, 1 in 40 before.
- A failed harvest makes most herds of the region buy fodder dear.
- The family remembers the empty byre, the thin winter and the nights over the debts. Herdsmen drag dead cattle and are charged by the new bull.
- Dangers for 100 herders a year: a hard winter loses beasts 1.7 (mostly in the hardest years, many herds at once, rarer where warm), sleepless over debts 2.9 (mostly the poor and the indebted), mouldy lungs 1.9, crushed 1.4, robbed on the way home from market (to year 190). Slurry gas is on the herdsman's card.
- Few die: under 0.1 a year. British farming had 8 in 100,000 (2024/25, HSE).

## 4. Threads
- Asks for: farm hand, herdsman, carter, tailor, innkeeper, barkeeper, storekeeper, banker, scribe, police officer, watchman, fire fighter, mayor, healer, bonesetter, doctor, lawyer.
- The herdsman, the farmer and others ask for cattle plague and winter fodder.
- The herd's bull: a bad one makes the herdsman's "bull loose" and "caught by the bull" likelier.
- Itself: the market brings the plague home, a plague goes on to another herd of the place weeks later, sickly bought beasts bring it again.

## 5. Measured
`try_job.py`: 312 herders, busy 36 % of their days, 50,576 people at the end, nothing that has to be changed. Its "to look at" lines are about `place.harvest`: failed harvests are too rare to show in its sample. With all finished cards: 299 herders, busy 34 %.
- Malachy Grady, 33, year 297: "had to buy hay dear from Gudrun Ivanov. Behind it: got the winter fodder in."
- Sigrid Petrov, 12, year 261: "the plague that nobody could stop among the cattle. Behind it: Niall Mercer, fought a cattle plague; and behind that: drove the herd to the autumn market."
- Lada Sokol, 44, year 155: "crushed by a beast in the pens. Behind it: was crushed against the rails by a frightened beast."

## 6. In the game
A lamp in the byre at five. Early: beasts driven out past the houses, the whole crew at the hay in June, watching the sky, the autumn drove with dogs and shouting, the herder coming home at dusk with a purse.
Late: lorries at the yard gate at six, silage carts, the slurry tanker. In a plague: a rope across the lane and smoke from a pit.
Once the dead walk: the herd is meat and milk, and its noise draws them. The herder can move beasts quietly, knows the walled pasture, the hay a winter takes and a sick beast.

## 7. What the rules cannot do yet
1. **Spread.** `need` stays in its place. A plague cannot go down the road to the next village.
2. **`risk` takes no `more`.** A wet or hungry year cannot make the work itself go worse.
3. **Till when nobody can pay.** A `till` on `undone` of a nearly broke business ruins it for certain, so everyday works have none.
4. **One throw, one follow-up.** `so` and `else` go on from the last line that stands by itself, so a choice cannot hang on a choice.
5. **Beasts on the map.** The game has cattle. A plague kills none and a market moves none.
