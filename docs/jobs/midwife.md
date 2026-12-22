# Midwife

## 1. The job
She is fetched at night and stays until the child is there. She learns by sitting beside mothers, not at school. Her hands can carry childbed fever to the next mother. The title ends in year 90; later nurses and doctors do her works.
Without her nobody is saved, torn or blamed.

## 2. What turns up
- **birth**: a mother with a child born that year, 0.65 a year, about as many cases as births. 8 in 100 go badly. Three in four manage without her.
- **hard birth**: about one birth in ten. Alone it rarely ends well.
- **mother in fever**: 1.5 in 100, more in times of sickness. Bad births lead to it, and whoever sat with one mother may carry it to others.
- **Dangers**: a fall in the dark, weeks without a whole night, a poisoned hand.

The rates above are guesses. Known: Martha Ballard in Maine attended 816 births in 27 years; 5 mothers died, 14 children were born dead. England about 1700 lost 10 to 13 mothers in 1000 births, Britain today about 0.13. In Vienna in the 1840s fever killed about 10 in 100 mothers on the doctors' ward, under 4 on the midwives'.
The program already kills 1 mother in 100 at birth, so the card adds few: about 0.5 mothers and 0.7 newborns in 100 births.

## 3. What it does to people
**Helped**: the family thinks well of her. A first child asks for a cradle.
**Not helped, or badly**: a torn mother, anger, fear of the next child. A death brings a coffin, a grave, talk of the evil eye or a feud.
**Her**: pride in a child turned in time. Shame for one she should have saved, or for fever "on her hands". Fear after a death, and she may give up. Weary from the nights, and then she fails more. Her family finds her never at home.

## 4. Threads
She asks: joiner, clerk, stonecutter, healer (evil eye), mayor (feud), head physician (operation), apothecary, bonesetter. Healer, nurse and doctor stand in for her.

## 5. Measured
- Years 1-50 and 51-100: 5 and 12 midwives; births 31 and 91 a year, hard births 4 and 12, fevers 2 and 5; dead 0.5 and 1.7. Busy about a tenth of their days (my sum, not the tool's).
- Years 251-300 with stand-in nurse and doctor cards: 90 in 100 births and 65 in 100 hard births go well, 0.8 dead a year. Without them 1.8. 50,500 alive at the end.
- 8 of 10 cases fall on a woman with a child born that year (of 40 looked at).
- To look at: nobody does it in 251-300 (see 7.1). `who.age` 1 to 1.05 picks babies; the check samples only grown-ups.

Lives:
- **Linnea Hedlund**, healer in Hallby, saves a child and mother at 52 and is told at 59 that the fever came in on her hands. The land hears that half of Hallby was born to her.
- **Luis Alvar**, twice broke, opens a healing house at 52. At 56 he chooses too late between mother and child and cannot forget it.
- **Danilo Pavlov** chooses too late, later saves both, then loses a newborn he should have saved.

## 6. In the game
At two at night a man beats on her door. At six there is water on the fire and the husband is sent out. At noon she sleeps in a chair. At dusk she looks in on last week's mother. When the dead walk she knows who is with child, who cannot run and where a baby cries. She can stop bleeding.

## 7. What the rules cannot do yet
1. No midwife after year 90: she is only an early word of the Healer's house (`trades.rs`). Add "midwife" to the late hands of the Doctor's practice or Hospital.
2. A work cannot start from a real birth (`births()`). The card reads "has a child and is full of joy". Other joys can set it off, mothers get none or two cases, and a first child on the way is not seen.
3. Who dies at birth by the program never sends for anybody. `births()` should ask the card instead.
4. The child of this case cannot be named. A death at birth reaches any baby of the year in that home.
5. A job cannot ask for sex, age or own children. Men and girls of 18 are midwives.
6. A `need` cannot go to her own next mother, so fever goes to a neighbour. Deaths cannot be counted across cases.
