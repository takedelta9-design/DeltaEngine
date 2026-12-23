# Mayor

## 1. The job
Early, the head of a village. They hold the store and its key, settle quarrels, say who pays the dues, and go begging when the bridge rots. Late, they run a town hall with budgets, snow ploughs and hate mail.
Without one the troubles still come. Nine bridges or school roofs in ten are never paid for. Two feuds in three fester. Two hard winters in three are every home for itself.

## 2. What turns up
| work | a year | more often when | days |
|---|---|---|---|
| money for the school or the bridge | 0.12 a place | big town (x4), river (x1.6), later (x1.4); less once a bridge stands (x0.6) | 50 |
| feud in the town | 0.007 a home | hot head (x3), many idle (x2), full house (x1.5), one not ended (x3), drink (x1.5); rarer later | 8 |
| bad winter (in winter) | 0.052 a place | the harder the winter (x6, the same for a region), cold (x3), hills (x1.5); rarer later; never where the year averages 18 degrees | 40 |
| bread from the common chest (new) | 0.043 a grown-up | poor (x4), lame or old (x3), a failed harvest (x2.5), alone (x2); rarer at work and late | 3 |
| whether to shut the road (new) | 0.4 a place with sickness | much of it (x2) | 15 |
| dues to be shared out (new) | 0.1 a place | many idle (x2), big (x1.6) | 6 |

Dangers, a mayor a year: sleepless 0.05, enemies at the door 0.007 (far more with shame), accused over the common chest 0.005, thrown on the road 0.012 (3 in 100 of those die), paid the shortfall out of their own purse 0.02 (to year 150).

**All rates, days and chances are guesses.** Two numbers were looked up to hold them against. The frost of 1709 and the hunger after it killed about 600,000 of some 20 million in France, 3 in 100. A badly run winter here kills about 1 in 100 of a place, early. In 2022 France counted 2,265 acts against elected people, seven in ten threats or insults. That is at most 6 for each 100 mayors (some 35,000, from memory). Here 1 or 2 in 100 a year get trouble at the door.

## 3. What it does to people
**Helped:** children are taught in the new school. A bridge stands for 45 years and nobody drowns at that ford. Late, street lamps go up: fewer thefts and brawls under them. Two neighbours sit at one table again, and the anger cools. Dues well shared fill the store for four years: a hard winter then kills fewer. The poorest get bread, but asking costs pride.
**Helped badly:** the work stands half built. The loser of a feud swears to get even, and years later the same two are at it again. Now and then somebody dies of a blow: who struck it has a police record. The store is empty before the snow is gone, people freeze, and "the mayor's friends ate". The poor lose the cow while richer neighbours are let off.
**Not helped:** nothing is built. Drowned at the ford, cold and want, county men taking the dues.
**The mayor:** a strip of land taken for a road makes an enemy. Stones, later letters. The accusation. A winter people did not live through, with the store key in hand. The whole house hears it.

## 4. Threads
**Asks:** scribe then clerk, labourer, engineer (checks a new bridge), accountant, police officer, lawyer, healer then doctor, bonesetter, carter, woodcutter, street keeper, delivery driver, technician, watchman, storekeeper, apothecary's assistant, and itself (the feud that comes back).
**Leaves for others:** a bridge and street lamps on the place (the police officer reads the lamps), "police record" and "caught in the act" on who struck a deadly blow (the lawyer reads them). Before 170 the court is another mayor standing in.
**Reads:** who drinks. **Is asked:** any card may ask for the three works of the roster; many finished ones do.

## 5. Measured
`try_job.py` with all 41 finished cards: nothing that has to be changed. 160 mayors, busy 14 %. A year (years 251 to 300): money 37 (14 % badly), feud 150 (20 %, 0.2 dead), winter 7.5 (21 %, 0.8 dead), bread 262 (12 %, most asked by other cards), road 12, dues 22. With the plumber alone: bread 56, winter 6.5.
The same works with no mayor (a test card under a title nobody holds before year 151): years 101 to 150, 3.0 die a year of them against 0.8 with mayors; winter alone 2.5 against 0.8.
To look at: `person.lame` and `person.weary` (hardly anybody has them), and the failed harvest (the report looks at every 20th year and met none; one year in thirty fails).
- Owen Fisher, 58 to 60: "saw the money run out with the work half built", "had the store key in a winter that people did not live through", "was shouted at by both sides of a feud".
- Beatriz Cabral, 68: "found the store empty before the snow was gone. Behind it: had a hard winter to bring the whole place through; behind that: a neighbour's grain ran out before spring".
- Karel Dragov, 56, year 78: "walked dry over the new bridge the first morning. Behind it: Alexei Dobrev went after money for the school or the bridge".

## 6. In the game (for later)
8: unlocks the hall and counts the store. 10: walks a boundary with two neighbours who do not look at each other. 12: people wait on the step, one with an empty sack. 14: off to the county town to plead. 17: reads out who pays what. 19: the meeting, shouting. 21: a candle over the accounts; late, the telephone about the ploughs.
Heard: "Not a foot over my line." "Why him and not us?"
When the dead walk: the mayor has the store key, knows who lives where and can order the gate shut. One well spoken of is obeyed. The one turned away from the store remembers it.

## 7. What the rules cannot do yet
1. Nobody is voted out or dismissed. Needed: an effect "loses the post".
2. A shut road stops no sickness and no chest holds money: a mark is only read by cards.
3. Nothing can be asked about `other` or about ties. Needed: facts `other.*` and `tie`, so that a friend is judged otherwise than an enemy.
4. The street can hold the mayor, so a street line cannot say `{by}`. Needed: a fact `who.worker`.
5. A neighbouring mayor may be sent for. Needed: "only this place's own".
6. A mayor cannot pay from their own purse: `pay` skips whoever leads their own business. Needed: an effect on a purse.
7. A `need` without `who`, for a work of a home or a person, goes to the `other` of the case.
8. `mark` with `for` 0 takes effect only the next year.
