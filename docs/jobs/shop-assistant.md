# Shop assistant

## 1. The job
Serves at another's counter. Until year 169 the storekeeper's help, later the shop assistant with long shelves and fewer people who want serving. Without them the keeper serves alone, loads stay unpacked, the till loses, and nobody notices the old customer going grey.

## 2. What turns up
- **customer to serve**: a person's buying for a while, 7 in 100 a year. More for the old, alone and lame.
- **shelves to fill**: a shop, 3 loads a year, two people.
- **Dangers**: something missing, the legs, the ladder, sacks, a cough over the counter.

Rates and days are guesses, held against: about 4 in 100 hurt a year here, 3.5 in US retail ([BLS 2018](https://www.bls.gov/opub/ted/2019/rate-and-number-of-workplace-injuries-and-illnesses-in-retail-trade-increased-in-2018.htm)); shop weeks of 85 hours in the 1880s ([Commons](https://api.parliament.uk/historic-hansard/commons/1892/feb/24/shop-hours-bill-no-26)); over 70 in 100 British shop workers abused in words in a year ([Usdaw](https://www.usdaw.org.uk/latest-news/freedom-from-fear-survey-2025/)); own staff take 29% of what US shops lose ([NRF](https://www.asisonline.org/security-management-magazine/articles/2023/12/retail-theft/internal-theft-sours-retail-relationships/)).

## 3. What it does to people
- **Customer**: a tie. A lonely one's grief eases, a grey face gets the doctor. Or short weight, and their debts talked over the counter.
- **Street**: spoiled stock makes people ill. Before year 170 poison weighed out for flour can kill; from then on the rats and their poison are the storeroom hand's.
- **Assistant**: smiles through abuse, has nothing left for home, may be given the key.
- **Something missing**: found with it (shame, 15 days' pay, "a thief in the family", court from 170) or not (pockets turned out, watched for months). Suspicion sticks 8 years and triples the next time. A poor one who got more in the bag can bring it on. The new, the poor and the ill spoken of are asked first, more after a failed harvest, and less where storeroom hands have an eye on the goods.

## 4. Threads
- **Asks**: constable, lawyer (from 170), accountant, storekeeper (credit), storeroom hand (rats, from 170), doctor, healer, bonesetter.
- **Asked for by** (shelves): the storekeeper after a run on the shop or a break-in, and the storeroom hand after a delivery. None of the 41 finished cards.
- **Left to others**: shop robbed (storekeeper), thief at the counter and the till (cashier), doors that do not open (delivery driver).

## 5. Measured
`try_job.py` with the 41 finished cards and the four other shop jobs: nothing to be changed, nothing to look at. 919 people in years 251 to 300 (8 in the first fifty), busy 30%. A year: 2,530 customers, 2,940 loads, 17 times something missing, 22 bad legs, 11 backs, 5 falls, 23 coughs. About 6 die of it in 300 years.
- *Halvar Lundgren, 25: was found with goods from the shelf under their own roof.*
- *Jaroslav Urban, 20: had their pockets turned out for what they never took.*
- *Olga Bocharov, 85: was found guilty of what somebody else did. Behind it: was accused of a crime; Mira Ivanov had things taken from the house; had goods go missing from the shelves.*

## 6. In the game
Six: the step is swept, the shutters come down. Morning: up the ladder with a load. Then weighing, wrapping, first names; an old woman stays long. Noon: eats standing. Evening: a queue, a row about a price. After shutting the keeper counts twice, then looks at them.
When the dead walk: knows what is in the back room, who buys lamp oil and poison, who has not come in. The one once accused may be refused the key.

## 7. What the rules cannot do yet
1. **Nobody can be dismissed.** The one found out stays at the same counter. Needed: an effect that ends the worker's job, as "let go" does.
2. **`worker.boss` is always 0 in a danger's `more`** (the business is set after dangers are thrown). Keepers of small shops do this work too, so each accusing effect carries its own guard.
3. **A `need` cannot name who `other` is**, so the constable cannot be sent after an assistant who did take it.
4. **A theft from a business** has no work: the goods count as taken from the keeper's house.
5. **Hours are the same for 300 years.**
6. **Only the works named in the roster can be asked for**, so the storeroom hand cannot be sent to trace what this card finds missing.
7. **A customer has no shop of their own**: "the one who always served me" can only grow out of ties.
