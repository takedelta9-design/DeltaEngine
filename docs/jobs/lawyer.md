# Lawyer

## 1. The job
Speaks for people before the law and puts on paper what is whose. The title starts in year 170. Nobody else has these troubles, so they start in year 1, with a scribe or a mayor standing in, half as well (the deeds only from 170). Without this job the accused is hardly heard and a quarrel over a field is settled at the fence. Nobody under 23 is taken on.

## 2. What turns up (a year, years 251 to 300, all cards)
- **estate to settle** (new), 214, about one death in two. Started by a death: the chance is 4 in 100 for a young heir, up to 32 in 100 from 45, more with money. Whoever had it is heir for a year. Guess.
- **will that is contested**, 17, about 4 of 100 deaths, only for an heir. More with money, a hot head or muddled papers; fewer among the old and warm. England and Wales have an estimated 10,000 contests a year, about 2 of 100. Mine also counts fights without a will.
- **quarrel over land**, 77, in spring: small places, hot heads, where farmers are; rare where the line has been set. Guess. (In India about 8 of 100 murders are over land, 2022.)
- **somebody accused**, 118: young, men, poor, angry; three times as often with a police record, twice who drinks. Most are sent by other cards.
- **deed to a house**, 301 (from 170). Started by a new house, chance 4 in 10, more with money. Guess.

Costs are high on purpose.

## 3. What it does to people
Helped: an accused walks home, or gets off lighter if they were caught in the act. A will leaves a winner and a loser. A boundary that was set holds for twenty years.
Badly: costs eat the inheritance, a verdict, a police record, a feud. A deed drawn wrong is fought over years later; what was never settled comes back between the same two.
Not helped: found guilty unheard, children fall behind, the gallows (rare after 170, none after 265). A boundary fight can kill, and the killer is accused.
The lawyer: pride or shame, nights over papers, drink (and is marked a drinker), threats from the loser, rarely death, or the dock over a client's money. In US surveys 18 of 100 lawyers were threatened in one year and 21 of 100 drank harmfully (2016). The card has fewer (4 and 2 of 100), only what stays in memory.

## 4. Threads
Asks: police officer, mayor, scribe, teacher, barkeeper, doctor, accountant.
Reads "caught in the act" and "police record" (police officer, mayor, watchman) and who drinks.
Asked by: police officer, mayor, watchman and others for the accused; many for land. The innkeeper's funeral meal asks for a will: it goes through only for an heir.

## 5. Measured
`try_job.py` with all 41 finished cards: nothing that has to be changed. 80 lawyers, busy 37 %. Done well: estates 89 %, wills 67 %, land 69 %, accused 56 %, deeds 73 %. 22 of 100 accused cannot pay (11 with the plumber alone): the others send the poor. About 0.1 die a year over land.
To look at: weariness, which hardly anybody has.
- Emil Fjeld: at 59 "was found guilty", at 63 "found nothing but muddle in the papers after Nils Fjeld", then "was cut out of a will and could do nothing".
- Sven Hansen, 51: "got off lighter than they had feared. Behind it: was accused of a crime; behind that: Sunniva Golub had things taken from the house; behind that: sheep went missing from the flock".
- Mira Zeman, lawyer, 61 to 66: "got Isaac Parker cleared of a charge", "let an estate melt away in costs", "the threats of Harry Webb after a lost case".

## 6. In the game (not built)
At 8 the lawyer walks to the office with papers. At noon voices rise in a house with drawn curtains. In the afternoon two neighbours shout over a hedge. At night one window is lit. When the dead walk, deeds are worth nothing, but somebody must settle who gets the food and speak for whoever the camp wants to throw out.

## 7. What the rules cannot do yet
1. Pick the other side from the family. After a death `other` is the dead, so the will is a second work, and its other side is any grown-up.
2. Move money, a house or a field between the two sides. No fines or damages.
3. No prison and no striking off.
4. A `tie` with `other` in `undone` is refused, so an unheard feud cannot sour.
5. `dues` from a year on (legal aid).
6. `mark` with `for` 0 takes effect only the next year: an heir asked for twice in one year goes to law twice.
7. End a marriage, or say who has a field.
