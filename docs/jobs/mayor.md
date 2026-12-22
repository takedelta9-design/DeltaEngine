# Mayor

## 1. The job
Early, the head of a village. They hear quarrels, hold the store, and go begging for money when the bridge rots. Late, they run a town hall with snow ploughs and forms.
Without one the troubles still come. Nine in ten bridges and school roofs are never paid for. Two feuds in three are left to fester. A hard winter is every home for itself.

## 2. What turns up
All rates and days are my guesses. I looked nothing up. The ranges of `more` are what the test world really has.

| work | how often a year | more often when | days |
|---|---|---|---|
| money for the school or the bridge | 0.25 a place | big town (x4), river (x1.6), late (x1.4) | 50 |
| feud in the town | 0.007 a home | hot head (x3), many idle (x2), full house (x1.5); rarer late | 8 |
| bad winter (in winter) | 0.15 a place | cold (x3), hills (x1.5); rarer late; none where the year averages 18 degrees or more | 40 |
| bread from the common chest (new) | 0.043 a grown-up | poor (x4), old, lame (x3), alone (x2); rarer at work and late; nobody with a year's earnings put by | 3 |
| whether to shut the road (new) | 0.4 a place with sickness | much of it (x2); never without | 15 |

Most places here are warm (two in three average 20 degrees or more), so a bad winter is rare and local.

Dangers, a mayor a year: sleepless 0.05, stones through the window 0.007 (far more with shame), accused over the common chest 0.005 (more if poor or soft), hurt on the road to plead 0.012 (more when old).
In a try that is 3.6, 1.7, 0.7 and 0.8 in a hundred mayors.

## 3. What it does to people
**Helped:** the street walks out to see what was built. A feud ends in peace. Nobody starves. But asking costs pride: "had to stand before the mayor and beg for bread". Late: "had to lay out every debt on the mayor's desk".
**Helped badly:** the work stands half built. A feud judged wrong ends in a brawl or a quarrel over land. A badly run winter brings hunger and fever, and "the mayor's friends ate" (late: "the mayor's own road was cleared first").
**Not helped:** nothing gets built. Drowned at the ford (only where there is a river), a blow in a feud, cold and want.
**The mayor:** pride, shame, shouting from both sides, stones, the accusation. Their own house hears it all. Shame makes stones more likely.

## 4. Threads
**Asks:** police officer, lawyer, engineer, labourer, accountant, carter, woodcutter, street keeper, technician, healer, doctor, bonesetter, storekeeper, apothecary's assistant.
**Is asked:** any card may ask for the three works in the roster. Those cards decide.

## 5. Measured
`try_job.py`, plumber the only other card: 156 mayors, busy 22 %. "nothing that has to be changed", nothing to look at.
A year (years 251 to 300): money 109 (13 % badly), feud 125 (17 %), winter 5.9 (20 %, 0.1 hurt), bread 57 (12 %), road 3.1 (22 %; it follows the sicknesses, years 201 to 250 had 16). Sleepless 5.6, stones 2.7, accused 1.1, hurt on the road 1.2.
In 300 years 21 died where no mayor came: 12 of cold, 6 at a ford, 2 of want, 1 in a feud.
The same works with no mayor at all (a test card under a title nobody has then), a year: 34 hurt, 1.5 dead.
Three lives it printed:
- **Britta Skov**, Eikedal, 17: "Grief: lost Bjorn Skov." Behind it: "Bjorn Skov, at the ford, where there should have been a bridge; and behind that: went after money for the school or the bridge."
- **Kenneth Rafferty**, Rosnagh: "Fear: what happened to Ruairi Rafferty." His son died "of want, with nobody to turn to", after he "had nothing left and went to ask the mayor for help".
- **Lily Cooper**, married to the mayor, year 89: "what the whole street said about Oliver Booth and the money" and "the night the stones came through the window".

## 6. In the game (for later)
8: unlocks the hall and counts the store. 10: walks a boundary with two neighbours who do not look at each other. 12: people wait on the step. 14: off to the county town to plead. 19: the meeting, shouting about dues. 21: a candle over the accounts; late, a telephone about the ploughs.
Heard: "Not a foot over my line." "And who pays for the bridge?"
When the dead walk: the mayor has the store key, knows who lives where, and can order the gate shut. A loved one is obeyed, a hated one is not. Old feuds decide who shares food.

## 7. What the rules cannot do yet
**Faults in the program, first.** About half of all tries end in one of them, whatever the card says. The numbers above are from one that passed.
1. A head of a business who is over 0.5 lame, or afraid enough of the job, crashes the run. `lives()` sizes `role` before `hearts()`; there `stop` and `heirs()` start a new spell; `roles()` reads past the end (`lives.rs:496`). Fix: size `role` after `hearts()`. The mayor card leaves no lasting harm and no fear of law, money or school, but other cards can.
2. `kill` dates a death without looking at what is already dated later that year. Then "remembered by the dead" fails, also from the plumber's scald alone. Fix: die no earlier than the last such day. Then give back a `kill` in the badly run winter (p 0.01) and on the road (p 0.015), left out for this.
3. A head who dies of a card gets an heir after `roles()`. In year 300 the check then says "work of those who have a card and no role". Fix: give roles again after that `heirs()`.
4. A `hurt` over 20 days writes a memory without asking the age, also to a child not yet born. Street hurts here stop at 20.
One try also failed with "who worked as a child or after death": a job begun three days after a death by the plague, with no card's hand in it.

**Missing:**
5. A place has no `client` and no `family`, and `undone` has no `worker`. Such lines reach nobody, and nothing says so.
6. A feud has one side. Needed: a second home, so both remember and hold the grudge.
7. No election and no dismissal. Needed: an effect "loses the post" and a fact `worker.name`.
8. A work changes nothing of the place: no bridge stands, no road stops a sickness, no dues leave a purse. Needed: things a place has (bridge, school, store) that works set and `more` reads.
9. A neighbouring mayor may be sent for. Needed: "only this place's own".
10. Every place has its own bad winter. Needed: one winter for the land.
11. `more` cannot ask about who is reached, so children in the street get grown-up memories.
12. `purse` is one's own, not the home's: somebody with nothing may live with somebody who has plenty.
