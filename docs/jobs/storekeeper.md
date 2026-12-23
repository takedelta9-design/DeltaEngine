# Storekeeper (storekeeper, shop owner)

## 1. The job
Sells what a home cannot make, and decides who may pay later. Early: a scale and a slate. From 170 a shop owner with staff. After 200 less credit. Without the job a short week has no bridge: a home goes hungry or takes from a neighbour.

## 2. What turns up
Rates without a source are guesses.
- **week's shopping** (home, 0.3 a year): one case is a season's buying.
- **credit until payday** (person, 0.012 a year, and asked for by others): more for the poor, with children, without work, in a lean harvest. An open slate, no work or drink make a "no" likelier.
- **slate to settle** (new, 60 to 200 days after credit): pays, gets more time and is asked again, or is pressed.
- **run on the shop** (shop, 0.015 a winter): 20 times after a failed harvest, 4 times in a hard frost.
- **shop robbed** (shop, 0.05 a year): more in big or idle places, less with a watch or constables. Real burglary of retail premises: 8 to 11 in 100 a year (England and Wales victim survey, 2014 to 2021). Game: 11 alone, 8 with watch and constables.
- **Dangers:** wrenched back, lying awake over the slates, windows stoned when food is dear, rot and rats, fire.

## 3. What it does to people
- **Served:** eats till payday, now and then finds more in the basket, grieves a little less for a talk at the counter. Served badly: short weight, or a fever from bad stores.
- **Turned away:** shame, sometimes in front of the neighbours. A few then take from one. If nobody can be asked, the home goes short.
- **The keeper:** shares out the last sacks, or sells to whoever pays most and is hated. Trusts too much and loses money. Now and then dies under a thief's blow. By the sums, a shop loses about 4 days' takings a year to the card, so it ruins only a weak one.

## 4. Threads
- **Asks:** police officer, watchman, lawyer, mayor, banker, accountant, carter, shop assistant, storeroom hand, doctor, healer, bonesetter, innkeeper, barkeeper, teacher, carpenter, fire fighter.
- **Asked by** (credit): farmer, farm hand, herder, shepherd, fisher, deckhand, skipper, net maker, smith, miner, mine captain, colliery manager, bonesetter, master builder, innkeeper, mayor.

## 5. Measured
`try_job.py`, years 251 to 300: 533 people, busy 24 %. A year: shopping 5168 (5 % badly), credit 354 (17 %), slates 315 (11 %), runs 26 (23 %), break-ins 58 (21 %), backs 14, lying awake 12, windows 6, rot 10, fires 0.6. Nothing has to be changed. With the 41 finished cards: credit 636, slates 569, break-ins 42.
Keepers killed: 0.02 to 0.08 a year after 200, about 4 to 15 per 100,000. US sales counter clerks had about 11 (BLS, 1993 to 1997).

Three lives, with the finished cards:
- Lily Tanner, 46: had the boat out, tore the nets, was refused credit in front of the neighbours, and was then caught with what belonged to Thomas Thorne.
- Yuri Zelenka, 4: things went out of the house to pay the shop. Behind it: Radek Zelenka's slate, run up after torn nets.
- Kate Moss, shopkeeper: at 35 slept badly after a break-in, at 48 let Edith Ford run up more than could ever be paid, at 51 was struck down by a thief among the sacks.

## 6. In the game
At 6 the shutters come down. From 7 to 10 a queue for flour and salt, and the talk of the place. Noon: the scales and the slate book. Afternoon: a cart is unloaded. At 19 the shutters go up and the keeper sits late over the book. Once the dead walk, the shop is where the food is. The keeper knows what each cellar holds, and who was refused remembers it.

## 7. What the rules cannot do yet
- A slate belongs to no shop: `need` takes `other` along, not who did the work, so another keeper may collect.
- No sums: a mark is yes or no and `pay` is fixed. A debt cannot be added up or fitted to a purse.
- `risk` has no `more`: whether a debtor pays is done with `p`, so "done well" includes refusals.
- `pay` comes from the keeper's purse, not the till. An empty purse lends nothing, and nothing says so.
- `when: "broke"` cannot be limited to shops, so a closed shop's slates never fall due. A debt dies with the debtor.
- `other` is picked by chance or tie: a thief cannot be chosen for being hungry.
- No prices: a card cannot make flour dear.
