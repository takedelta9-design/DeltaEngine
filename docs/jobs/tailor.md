# Tailor

## 1. The job
The tailor cuts and sews one person's coat, worn for ten years. Early, the tailor also sits a week at a family's kitchen table and brings the talk of other houses. Late, coats come off the rail: the tailor patches and shortens. Without a tailor people freeze in worn coats and marry in borrowed clothes.

## 2. What turns up
| work | when | a year, years 251-300 |
|---|---|---|
| coat for the winter | autumn; money, cold, hard frost; not again for 9 years | 436 |
| wedding suit | 8 weddings in 10, later 1 in 4 | 78 |
| coat to mend | any time, more for the poor | 2283 |
| coat of the dead to make over | after a death | 31 (72 in years 151-200) |
| tailor at the house | winter, years 1-130, big homes, small places | 34, 106, 59 per half century |

From a search, not checked at the source: Great Britain had 152,672 tailors in 1851 (1 in 140 people); consumption was a quarter of the deaths of male tailors and weavers (City of London, 1855); 23 of 1000 tailors died in a year against 18 of all (Marylebone, 1856). The game has 1 tailor in 450 late, set by its cloth businesses. All rates, days and risks are guesses.

## 3. What it does to people
- **Helped:** warm; a bad shoulder that no longer shows; a coat to pay for later; grief eased by a dead one's coat; a child's week by the lamp; a friend, or a neighbour's ugly words.
- **Badly:** a coat like a sack, sleeves to the knuckles, a seam that splits at the dance.
- **Nobody comes:** a worn coat, fever after a hard frost, borrowed clothes. A few die of cold (2 to 10 in 300 years).
- **The tailor:** unpaid bills, most from the poorest and the richest; called a thief of cloth; nights of sewing when winter is early; the first coat cut alone; weak eyes, crooked legs, the cough, lice in old clothes, fire from the iron.

## 4. Threads
- **Asks:** healer or doctor, watchman or fire fighter, weaver (cloth for a spoilt length), storekeeper (credit when eyes fail), apothecary (ointment), itself (a bad coat comes back, a good wedding brings orders).
- **Is asked by:** herder (a coat after a good market), waiter (a tray tipped over a coat).

## 5. Measured
`try_job.py`: nothing that has to be changed. 113 tailors, busy 24 %. Done badly: coats 11 %, wedding clothes 12 %, mending 7 %. Dangers a year: eyes 1.6, legs 1.1, iron 0.9, cough 0.7, fever 0.2. Its three things to look at are right: house visits end in 130, and with only this card and the plumber's hardly anybody is lame or weary.
- **Victor Rocha** became a weaver at 34 and cut his first coat alone at 53. He spoilt Hugo Alvar's cloth, was never paid by Elena Olivares, lost his wife, sent a man to be married in a suit held by pins, and was asked back to the same kitchen table.
- **Cait Maguire**, 72, lost Ronan Lundgren: cold, on the road home, in a coat worn to threads, a new one just ordered. She was left afraid.
- **Galina Savic**, innkeeper, learnt over the tailor's needle what Klara Orlov said about her house.

## 6. In the game
From six a tailor sits cross-legged on a table by the window. At noon someone stands on a stool, full of pins. In autumn a candle burns far into the night. Early, the tailor walks to a farm with shears, iron and thread. Late, a small shop faces a window of coats off the rail. When the dead walk: sleeves a bite cannot pass, patched tents, and somebody who knows who has grown thin.

## 7. What the rules cannot do yet
1. A coat is no thing: it cannot be handed on, stolen or sold. After a death the dead one's age cannot be asked, so a baby's clothes are "made over" too.
2. A hard frost cannot find who has an old coat. Only who ordered one and got none suffers.
3. `when: wedding` comes after the wedding. Needed: some weeks before it.
4. Cloth is needed before the coat; a `need` only comes after.
5. Managing alone runs `done` without a worker, which names "somebody". No fact says "somebody came", so three works have no `alone`.
6. A `says` cannot hold both `{by}` and `{other}`: the second is printed as `{by}`.
7. Nobody owes: an unpaid bill is money gone, with no debt.
8. Ready-made is only a year, not a business that sells coats. A card cannot say how many tailors there are.
