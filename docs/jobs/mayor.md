# Mayor

## 1. The job
Early, the head of a village. They hear quarrels, hold the store, and go begging for money when the bridge rots. Late, they run a town hall with snow ploughs and forms.
Without one the troubles still come. Nine in ten bridges and school roofs are never paid for. Two feuds in three are left to fester. A hard winter is every home for itself.

## 2. What turns up
All rates and days are my guesses. I looked nothing up.

| work | how often a year | more often when | days |
|---|---|---|---|
| money for the school or the bridge | 0.25 a place | big town (x4), river (x1.6), late (x1.4) | 50 |
| feud in the town | 0.007 a home | hot head (x3), many idle (x2), full house (x1.5); rarer late | 8 |
| bad winter (in winter) | 0.12 a place | cold (x3), hills (x1.5); rarer late | 40 |
| bread from the common chest (new) | 0.005 a grown-up | poor (x4), old, lame (x3), alone (x2); rarer at work and late | 3 |
| whether to shut the road (new) | 0.02 a place | many ill (x10) | 15 |

Dangers, a mayor a year: sleepless 0.05, stones through the window 0.007 (far more with shame), accused over the common chest 0.005 (more if poor or soft), hurt on the road to plead 0.012 (more when old).

## 3. What it does to people
**Helped:** the street walks out to see what was built. A feud ends in peace. Nobody starves. But asking costs pride: "had to stand before the mayor and beg for bread". Late: "had to lay out every debt on the mayor's desk".
**Helped badly:** the work stands half built. A feud judged wrong ends in a brawl or a quarrel over land. A badly run winter brings hunger and fever, and "the mayor's friends ate" (late: "the mayor's own road was cleared first").
**Not helped:** drowned at the ford, a blow in a feud, cold and want.
**The mayor:** pride, shame, shouting from both sides, stones, the accusation. Their own house hears it all. Shame makes stones more likely.

## 4. Threads
**Asks:** police officer, lawyer, engineer, labourer, accountant, carter, woodcutter, street keeper, technician, healer, doctor, bonesetter, storekeeper, apothecary's assistant.
**Is asked:** any card may ask for the three works in the roster. Those cards decide.

## 5. Measured
`try_job.py`, plumber the only other card: 153 mayors, busy 24 %. "nothing that has to be changed", nothing to look at.
A year (years 251 to 300): money 110 (13 % badly), feud 124 (17 %), winter 16 (17 %, 1.1 hurt), bread 87 (11 %), road 4.6 (19 %). Sleepless 5.8, stones 2.8, accused 1.1, hurt on the road 1.3.
In 300 years 9 died where no mayor came: 6 of cold, 2 in feuds, 1 of want.
The same works with no mayor at all (a test card under a title nobody has then), a year: 36 hurt, 3 dead.
Three lives it printed:
- **Arvid Iversen**, Gronfors: "123 His son Sigurd dies of a blow struck in a feud between neighbours, 42 years old." Arvid carries: "Fear: what happened to Sigurd", and behind it "fell into a feud with the neighbours".
- **Arthur Hunter** led Kamopolje Hall from 60. Stones through the window (172), an empty store (175), a work built (176), accused (178), the road left open to a sickness (179), a half-built work (181).
- **Nessa Rafferty**, a spinner of 22 in the mayor's house: "Shame: what the whole street said about Rona Moran and the money." "Anger: the knocking at the door at every meal, always for Rona Moran."

## 6. In the game (for later)
8: unlocks the hall and counts the store. 10: walks a boundary with two neighbours who do not look at each other. 12: people wait on the step. 14: off to the county town to plead. 19: the meeting, shouting about dues. 21: a candle over the accounts; late, a telephone about the ploughs.
Heard: "Not a foot over my line." "And who pays for the bridge?"
When the dead walk: the mayor has the store key, knows who lives where, and can order the gate shut. A loved one is obeyed, a hated one is not. Old feuds decide who shares food.

## 7. What the rules cannot do yet
**Faults in the program, first:**
1. A head of a business who is over 0.5 lame, or afraid enough of the job, crashes the run. `lives()` sizes `role` before `hearts()`; there `stop` and `heirs()` start a new spell; `roles()` reads past the end (`lives.rs:496`). Fix: size `role` after `hearts()`. Seen four times with this card. It now leaves no lasting harm and no fear of law, money or school, but other cards can still lame a mayor.
2. `kill` dates a death without looking at memories already dated later that year. Then "remembered by the dead" fails by chance, also from the plumber's scald alone. 9 of my 18 tries failed so; the card as it is passes by the luck of the dice. Fix: die no earlier than the last memory. Then give back a `kill` in the badly run winter (p 0.01) and on the road (p 0.015), left out for this.
3. A `hurt` over 20 days writes a memory without asking the age, also to a child not yet born. Street hurts here stop at 20.

**Missing:**
4. A feud has one side. Needed: a second home, so both remember and hold the grudge.
5. No election and no dismissal. Needed: an effect "loses the post" and a fact `worker.name`.
6. A work changes nothing of the place: no bridge stands, no road stops a sickness, no dues leave a purse. Needed: things a place has (bridge, school, store) that works set and `more` reads.
7. A neighbouring mayor may be sent for. Needed: "only this place's own".
8. Every place has its own bad winter. Needed: one winter for the land.
9. `more` cannot ask about who is reached, so children in the street get grown-up memories.
