# Police officer

## 1. The job
A constable is a neighbour with a staff; a police officer does the same work later, by car and with a gun. Without them a thief is rarely found, a fight runs until somebody stays down, and the lost have only their own people to look for them.

## 2. What turns up
| work | to whom, what makes it likelier | a year at the end |
|---|---|---|
| the round to walk (from 130) | every place; bigger ones more often | 1,276 |
| theft | homes; money, towns, no work, later years; fewer where officers, a watchman or street lamps are | 478 |
| brawl in the street | grown-ups; young, men, hot, angry, drinkers, towns; fewer under an eye | 281 |
| somebody missing | over two; children, the old, grief, shame, drink, woods; the old wander off again | 135 |
| quarrel at home | two or more at home; temper, poverty, grief, drink, worn house; it comes back | 362 |
| sudden death (new) | started by every violent death; the closest one is called on | 57 |

Dangers: hurt taking somebody up, worn down by the round, money to look away, shot somebody (from 130). From 215 the round also stops reckless drivers: young, bold, with money, drinkers. Sometimes it ends in a crash. Until 129 the watchman walks the streets, so the officer's own round begins at 130.

Looked up: England and Wales have 2.4 officers per 1,000 people; about 2 homes in 100 were burgled in a year (2017); about 8 officers in 100 are hurt by an assault a year; the UK has some 170,000 missing people a year, under 1 in 100 found dead. All other rates and days per case are guesses, the shootings too.

## 3. What it does to people
- **Helped:** things come back, the missing come home, the officer is thought well of, anger cools.
- **The thief:** caught, more often young, poor and out of work. Ashamed, at odds with the victim, sometimes a quarrel at home. A police record for 15 years: caught again, they go to court far more often.
- **The wrong one:** anger, shame, fear of the law, trouble at home. Whoever has a record is suspected first.
- **Who killed:** carries it, has a record, stands accused.
- **Not helped:** lies awake, goes after the thief, a winter of shouting, or dies in the open.
- **The officer:** a split head, being called to the dead, quarrels at home, shame over money taken or a life lost, sometimes pride.

## 4. Threads
Asks for: bonesetter or doctor, healer or doctor, lawyer (before 170 the mayor stands in), mayor, watchman, fire fighter (wrecks), street keeper, innkeeper, barkeeper. It asks for itself too.
Reads: how many officers and watchmen the place has, street lamps (mayor), who drinks. Leaves: "police record" and "caught in the act", which the lawyer's court reads.
Asked by: many finished cards, for the four works of the roster.

## 5. Measured
`try_job.py` with all 41 finished cards: nothing that has to be changed. 200 officers, busy 22 %, about 2,600 cases and 0.8 dead a year (years 251 to 300). Police shoot somebody dead about once in 25 years. With the plumber alone: 184 officers, busy 25 %, thefts 619 (no watchman and no lamps there).
4 officers per 1,000 people is more than in England and Wales.
- Petar Parker: at 17 "was beaten with a stick by Hugh Ostberg", at 24 "was stopped by Alma Molina for driving like a fool", at 25 "was taken up over Ronan Lynch and has not forgiven it".
- Sven Hansen, 51: "got off lighter than they had feared. Behind it: was accused of a crime; behind that: Sunniva Golub had things taken from the house".
- Konrad Zelenka, 40: "was called to where Alexei Zeman lay dead. Behind it: ... Alexei Zeman, swept off the deck in a gale the boat should never have sailed into".

## 6. In the game
Morning: the round, a word at a door. Midday: asking in the shop who was seen. Evening: between two men outside the inn. Night: a knock with bad news, a search with lanterns. Once the dead walk: knows every door and who lives behind it, holds the lock-up keys and a gun, is called first and bitten first.

## 7. What the rules cannot do yet
1. Theft takes no money: no effect moves days' pay from the client to `other`, and a bribe pays nothing.
2. Nobody is locked up: no days gone that are not illness. A record cannot make somebody harder to hire.
3. `other` cannot be picked by facts. The card can only make the catching likelier for the poor and young.
4. `violent death` includes every `kill` of any card, so a worn lung or a fever that a doctor lost calls the police too.
5. No fact for the tie between worker and `other`, so knowing the thief from school cannot soften the officer.
6. Nothing reaches the family of `other` but a `need` for their home, and `undone` allows no `tie`.
7. The street can hold the officer: a street line with `{by}` then reads "somebody".
