# Midwife

## 1. The job
She is fetched at night and stays until the child is there. She learns by sitting beside mothers, not at school. Her hands can carry childbed fever to the next mother. From year 90 she is one of the hands of a doctor's practice; a midwife of the card is 25 or more when taken on.
Without her more mothers and newborns die.

## 2. What turns up
- **birth**: every real birth, for the mother. When nobody comes, three in four manage alone.
- **hard birth**: 1 birth in 10, more for a first child and from 30 on. It comes out of the birth, so nobody has both done to them twice. Alone it rarely ends well.
- **mother in fever**: about 1 birth in 80, more in times of sickness and after a bad birth. Whoever has it may pass it to other mothers of the place who gave birth that year.
- **child without a mother** (added): the program lets 1 mother in 100 die at birth; somebody is fetched for the newborn. About 1 to 2 a year, none late.
- **Dangers**: a fall in the dark (more in a hard winter), weeks without a whole night, a poisoned hand.

The rates above are guesses. Known: Martha Ballard in Maine attended 816 births in 27 years; 5 mothers died, 14 children were born dead. England about 1700 lost 10 to 13 mothers in 1000 births, Britain today about 0.13. In Vienna in the 1840s fever killed about 10 in 100 mothers on the doctors' ward, under 4 on the midwives'.
Through the card a birth costs a life, mother's or child's, about 2 to 4 times in 100 early and 1 in 600 or less late.

## 3. What it does to people
**Helped**: the family thinks well of her.
**Not helped, or badly**: a torn mother, anger, fear of the next child, a dead child or mother. A mother in fever can die however well she is nursed. A death in childbed may bring talk of the evil eye or a feud. Who caught the fever from her hands holds it against her.
**Her**: pride in a child turned in time. Shame for a newborn or a mother she lost, told apart. A second one within two years, and she may be afraid for years and give up. Weary from the nights, and then she fails more. Her family finds her never at home.

## 4. Threads
She asks: healer (evil eye), mayor (feud), head physician (operation), apothecary, bonesetter and doctor (her own broken bone). Healer, nurse and doctor stand in for her. She asks for no coffin, gravestone, cradle or birth entry: a real death or birth is what calls those jobs.

## 5. Measured
The last try, with all finished cards beside it. `try_job.py`: nothing that has to be changed.

| | years 1 to 50 | years 101 to 150 | years 251 to 300 |
|---|---|---|---|
| midwives | 2 | 37 | 298 |
| births / hard births / fevers a year | 29 / 3 / 1 | 167 / 22 / 5 | 712 / 106 / 2 |
| dead a year, mothers and newborns | 1.0 | 3.2 | 0.9 |

Late: births 95 % well, hard births 81 %; busy 7 %. To look at: busy little (the houses set her number), and no motherless child late (mothers no longer die).
Alone with the plumber, beside the same card where hardly anybody can pay (private copy): dead a year 2.4 for 1.1 (years 1 to 50), 13 for 4.3 (years 101 to 150).
Lives:
- **Luis Amaro** takes over his mother's healing house in year 126. He turns a child that lay wrong, does not turn one in time in 141, loses a second one within two years in 142, and dies of a fever at 60.
- **Victor Peralta** opens a practice in 127. In 146 he does not turn one child in time and saves another that lay wrong. He drowns at 52.
- **Iain Lynch** takes over a practice in 158, does not turn a child in time in 170, has a mother die under his hands in 174, and dies of drink at 36.

## 6. In the game
At two at night a man beats on her door. At six there is water on the fire and the husband is sent out. At noon she sleeps in a chair. At dusk she looks in on last week's mother. When the dead walk she knows who is with child, who cannot run and where a baby cries. She can stop bleeding.

## 7. What the rules cannot do yet
1. Who dies at birth by the program never sends for anybody; only the child left behind does.
2. A first child on the way is not seen: nothing comes before the birth.
3. A job cannot ask for sex or own children. Men are midwives.
4. A `need` cannot go to her own next mother: fever goes to mothers of the place who gave birth this year, and a mark cannot be shorter than to the year's end.
5. `worker.skill` of whoever stands in reads 0, like nobody at all.
