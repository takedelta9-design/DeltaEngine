# Tailor

## 1. The job
The tailor cuts and sews one person's coat, worn for ten years. Early, the tailor also sits a week at a family's kitchen table and brings the talk of other houses. Late, coats come off the rail: the tailor patches and shortens. Without a tailor people freeze in worn coats and marry in borrowed clothes.

## 2. What turns up
| work | when | a year, years 251-300 |
|---|---|---|
| coat for the winter | autumn; money, cold, hard frost; not again for 9 years | 411 |
| wedding clothes | years 1-114: 8 weddings in 10, for one of the two | none (22 in years 51-100) |
| wedding suit | from 115, for the man: 8 weddings in 10, later 1 in 4 | 79 |
| coat to mend | any time, more for the poor | 2439 |
| coat of the dead to make over | after a death | 33 (75 in years 151-200) |
| tailor at the house | winter, years 1-130, big homes, small places | 37, 104, 60 per half century |

From 115 the seamstress sews the bride's dress, so nobody gets two sets of clothes for one wedding.

From a search, not checked at the source: Great Britain had 152,672 tailors in 1851 (1 in 140 people); consumption was a quarter of the deaths of male tailors and weavers (City of London, 1855); 23 of 1000 tailors died in a year against 18 of all (Marylebone, 1856). The game has 1 tailor in 500 to 750 late, set by its cloth businesses. All rates, days and risks are guesses.

## 3. What it does to people
- **Helped:** warm; a bad shoulder that no longer shows; a coat to pay for later; grief eased by a dead one's coat; a child's week by the lamp; a friend, or a neighbour's ugly words.
- **Badly:** a coat like a sack, sleeves to the knuckles, a seam that splits at the dance.
- **Nobody comes:** a worn coat, fever after a hard frost, borrowed clothes. A few die of cold (2 to 10 in 300 years).
- **The tailor:** unpaid bills, most from the poorest and the richest; called a thief of cloth; nights of sewing when winter is early; the first coat cut alone; weak eyes, crooked legs, the cough, fever out of old clothes, fire from the iron.

## 4. Threads
- **Asks:** healer or doctor, watchman or fire fighter, weaver (cloth for a spoilt length), storekeeper (credit when eyes fail), apothecary (ointment), itself (a bad coat comes back, a good wedding brings orders).
- **Is asked by:** herder (a coat after a good market), waiter (a tray tipped over a coat).

## 5. Measured
`try_job.py` with the seamstress, the cutter and the 41 finished cards: nothing that has to be changed. 67 tailors, busy 33 % (with only this card: 102 and 26 %). Done badly: coats 8 %, wedding suits 7 %, mending 5 %. Dangers a year: eyes 0.7, iron 0.7, legs 0.5, cough 0.3, fever 0.3. It looks twice at works that end (house visits in 130, wedding clothes in 114), as meant.
- **Jack Gale**, 30, year 1: cut a first coat alone and saw it sit right on Adam Rowe.
- **Alva Kane**, 32: learnt over the tailor's needle what Dougal Casey said about this house.
- **Ulf Forsberg**, 60, year 100: died of cold on the road home in a coat worn to threads, a new one ordered.

## 6. In the game
From six a tailor sits cross-legged on a table by the window. At noon someone stands on a stool, full of pins. In autumn a candle burns far into the night. Early, the tailor walks to a farm with shears, iron and thread. Late, a small shop faces a window of coats off the rail. When the dead walk: sleeves a bite cannot pass, patched tents, and somebody who knows who has grown thin.

## 7. What the rules cannot do yet
1. A coat is no thing: it cannot be handed on, stolen or sold. After a death the dead one's age cannot be asked, so a baby's clothes are "made over" too.
2. A hard frost cannot find who has an old coat. Only who ordered one and got none suffers.
3. `when: wedding` comes after the wedding. Needed: some weeks before it. A work cannot see the partner either, so the suit is told apart from the dress effect by effect.
4. Cloth is needed before the coat; a `need` only comes after.
5. Managing alone runs `done` without a worker, which names "somebody". Only `worker.skill` (0 then) tells that somebody came, so four works have no `alone`.
6. A `says` cannot hold both `{by}` and `{other}`: both print the same name.
7. Nobody owes: an unpaid bill is money gone, with no debt.
8. Ready-made is only a year, not a business that sells coats. A card cannot say how many tailors there are.
