# Smith

## 1. The job
The smith mends what a place works with: ploughs, shoes, cart wheels, gates, and with his pincers teeth. Early he leads
his own smithy. From 120 he is a hand at the ironworks: gates, ploughs, and picks and drills for those who dig and fell.
Without a smith the plough stays broken, the horse goes lame, the gang hacks with blunt picks and a bad tooth poisons
the blood.

## 2. What turns up
All rates are guesses. A smith also does the work of a mate or striker.
- **plough to mend**: each farm, 0.7 a year, spring. Fewer after 119. Behind a tractor shares still break.
- **horse to shoe**: farms, herds, carters, inns, 0.8 a year, until 209, rarer from 150, more in a hard frost.
- **wheel to bind**: all who keep carts, 0.2 a year, until 199. Three shrink a red-hot tyre on.
- **gate and hinges**: each home, 0.06 a year, more if worn or in a stormy year, less after 119.
- **tools to temper** (from 120): quarries, mines, pits, builders, woodcutters, 0.6 a year, up to twice if big. One case
  is a season's picks and drills, five days. Colliery and quarry smiths lived by this. From memory.
- **tooth to draw**: each grown-up, 0.02 a year, more with age, until 119. Old prints show smiths doing this.

## 3. What it does to people
- **Done well:** a good name, friends waiting at the forge, a tyre the street watches go on.
- **Done badly:** a share breaks, a nail lames a horse (paid for, or a lasting grudge), a tyre comes off on a hill.
- **Not done:** the business loses money. Late sowing, a horse that cannot work, a gang with blunt picks.
- **Bad harvest:** the smith waits for his money, and the smithy is the poorer.
- **The smith:** burns, a kick, a spark in the eye, an arm that gives out, early on a fire that takes roofs. One eye
  gone stays gone: burns and kicks come easier after.

## 4. Threads
Asks for: groom/sick horse, carter/wreck on the road, storekeeper/credit until payday, herdsman/stray cattle,
watchman/fire seen in time, mason/chimney to build, roofer/leaking roof, healer/herb drink, bonesetter/bone to set,
doctor/high fever, burn and broken bone. A spoilt job asks for itself again.
Asked by the farmer, ploughman (also when a tractor turns over), herdsman and miller.

## 5. Measured
`try_job.py` with all 41 finished cards beside it: nothing that has to be changed. To look at: nobody shoes, binds or
draws teeth in years 251 to 300, as meant.

| years | 1-50 | 51-100 | 101-150 | 151-200 | 201-250 | 251-300 |
|---|---|---|---|---|---|---|
| smiths | 8 | 22 | 47 | 106 | 117 | 96 |

- Cases a year, 51 to 100: plough 58, horse 191, wheel 56, gate 64, tooth 58. From 251: plough 122, gate 396, tools 299.
- Busy 15 % of their days from 251 (10 % by itself).
- Well / badly / not or by themselves, from 251: plough 90/9/1 %, gate 92/8/0, tools 88/9/4.
- About 16 die of it in 300 years (burns, kicks, teeth): 0.05 a year.
- A year from 251, per 100 smiths: 3 burns, 1 spark, 1 worn arm.

Three lives:
- Nessa Rennie, 43: waited till after harvest for Colm Lennox to pay for the iron. Behind it: the plough broke (27).
- Pearl Thorne, 59: picks that snapped at the first hard stone. Behind it: the picks and drills had gone blunt (147).
- Miguel Delgado, 36: a good horse lamed by a nail Charles Drake drove wrong. Behind it: a horse needed shoes (44).

## 6. In the game
At five the bellows, then the anvil. Forenoon: horses tied in the yard. On tyre day an iron ring glows outside, three
drop it on the wheel, steam, children. Late: a shift at the ironworks, a bundle of blunt picks by the door. When the
dead walk: spear points, door bars, hinges, shoes for the horses that get people away. But the hammer is heard far off.

## 7. What the rules cannot do yet
1. **No fact for the kind of firm.** A carter and an inn need shoeing equally often.
2. **No money later.** A bill cannot be paid late or never; only the till of the smithy can lose it.
3. **Fire stays at home.** `wear` cannot reach the neighbour's house, only all houses; a roofer is asked there.
4. **Tools do not travel.** A badly forged axe cannot raise the woodcutter's danger unless that card reads a mark.
5. **`done` also runs when people managed alone.** Then `{by}` reads "somebody".
6. **Teeth after 119** belong to nobody in the roster.
