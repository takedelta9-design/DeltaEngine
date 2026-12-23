# Mayor

## 1. The job
Early, the head of a village. They hold the store and its key, settle quarrels, say who pays the dues, and go begging when the bridge rots. Late, they run a town hall with budgets, snow ploughs and hate mail.
Without one the troubles still come. Nine bridges or school roofs in ten are never paid for. Two feuds in three fester. Two hard winters in three are every home for itself.

## 2. What turns up
| work | a year | more often when | days |
|---|---|---|---|
| money for the school or the bridge | 0.12 a place | big town (x4), river (x1.6), later (x1.4) | 50 |
| feud in the town | 0.007 a home | hot head (x3), many idle (x2), full house (x1.5); rarer later | 8 |
| bad winter (in winter) | 0.15 a place | cold (x3), hills (x1.5); rarer later; never where the year averages 18 degrees | 40 |
| bread from the common chest (new) | 0.043 a grown-up | poor (x4), lame or old (x3), alone (x2); rarer at work and late | 3 |
| whether to shut the road (new) | 0.4 a place with sickness | much of it (x2) | 15 |
| dues to be shared out (new) | 0.1 a place | many idle (x2), big (x1.6) | 6 |

Dangers, a mayor a year: sleepless 0.05, enemies at the door 0.007 (far more with shame), accused over the common chest 0.005, thrown on the road 0.012 (3 in 100 of those die), paid the shortfall out of their own purse 0.02 (to year 150).

**All rates, days and chances are guesses.** Two numbers were looked up to hold them against. The frost of 1709 and the hunger after it killed about 600,000 of some 20 million in France, 3 in 100. A badly run winter here kills about 1 in 100 of a place, early. In 2022 France counted 2,265 acts against elected people, seven in ten threats or insults. That is at most 6 for each 100 mayors (some 35,000, from memory). Here 1 or 2 in 100 a year get trouble at the door.

## 3. What it does to people
**Helped:** children are taught in the new school. Two neighbours sit at one table again. A poor home is let off the dues. The poorest get bread, but asking costs pride.
**Helped badly:** the work stands half built. The loser of a feud swears to get even, and now and then somebody dies of a blow. The other side may carry the shame of it. The store is empty before the snow is gone, people freeze, and "the mayor's friends ate". The poor lose the cow while richer neighbours are let off.
**Not helped:** nothing is built. Drowned at the ford, cold and want, county men taking the dues.
**The mayor:** a strip of land taken for a road makes an enemy. Stones, later letters. The accusation. A winter people did not live through, with the store key in hand. The whole house hears it.

## 4. Threads
**Asks:** scribe then clerk (letters to the county), labourer, engineer, accountant, police officer, lawyer, healer then doctor, bonesetter, carter, woodcutter, street keeper, delivery driver, technician, watchman, storekeeper, apothecary's assistant.
The lawyer is asked when a blow in a feud kills and when the mayor is accused over the chest. Before 170 that court is another mayor standing in.
**Is asked:** any card may ask for the three works in the roster.
The other one in a case is one real neighbour, half the time somebody there is already something with. So friends get let off again and old enemies meet again.

## 5. Measured
`try_job.py` with the cards of mayor, police officer, watchman, lawyer and plumber together: 160 mayors, busy 13 %. "nothing that has to be changed".
A year (years 251 to 300): money 54 (13 % badly), feud 125 (19 %, 0.06 to 0.18 dead from run to run), winter 5.7 (23 %, 0.5 dead), bread 60 (12 %), road 4 (25 %), dues 22 (14 %). Sleepless 6.9, enemies 2.9, accused 1.1, thrown on the road 1.4 (0.06 dead). The road follows the sicknesses: between runs it was 0.1 to 9.
The same works with no mayor (a test card under a title nobody has then, only the plumber beside it): 3.0 die and 11 are hurt a year, against 0.6 dead with mayors. Years 151 to 200, winter alone: 4.5 dead against 1.1.

**To look at, and why it stays.** The `who.age` gates are said to change nothing. The check holds them against the ages of grown-ups only; the street has children in it. `person.lame` is 0 in this run because no card here lames anybody for good. The guide's table has it above that.

Three lives it printed:
- **Oisin Brogan**, mayor, 44 to 47: "came up short when the county asked for the dues", "found the store empty before the snow was gone", "got the money and saw it built", and then "had the store key in a winter that people did not live through".
- **Adela Fuentes**, 62: "had a field cut in two by Niamh Dunn for a road that was never finished", and a year later "was made by Niamh Dunn to pay the same dues twice over".
- **Elin Forsberg** came over the sea to Hallby in year 4. In year 5 she had a son, and "Dies of a blow struck in a feud between neighbours at 30".

## 6. In the game (for later)
8: unlocks the hall and counts the store. 10: walks a boundary with two neighbours who do not look at each other. 12: people wait on the step, one with an empty sack. 14: off to the county town to plead. 17: reads out who pays what. 19: the meeting, shouting. 21: a candle over the accounts; late, the telephone about the ploughs.
Heard: "Not a foot over my line." "Why him and not us?"
When the dead walk: the mayor has the store key, knows who lives where and can order the gate shut. One well spoken of is obeyed. The one turned away from the store remembers it.

## 7. What the rules cannot do yet
1. Nobody is voted out or dismissed. Needed: an effect "loses the post".
2. A work changes nothing of the place. No bridge or school stands, a shut road stops no sickness, no chest holds money. Needed: things a place has, which works set and `more` reads.
3. Nothing can be asked about `other` or about ties. Needed: facts `other.*` and `tie`, so that a friend is judged otherwise than an enemy.
4. The street can hold the mayor, so a street line cannot say `{by}`. Needed: a fact `who.worker`.
5. No fact says that somebody came. `worker.skill` 0.05 stands in, and drops the lines of a brand-new mayor. Needed: `case.helped`.
6. Each place has a winter of its own. Needed: one winter for the land.
7. A neighbouring mayor may be sent for. Needed: "only this place's own".
8. A mayor cannot pay from their own purse: `pay` skips whoever leads their own business. Needed: an effect on a purse.
9. A `need` without `who`, for a work of a home or a person, goes to the `other` of the case. Needed: a way to say "somebody else".
