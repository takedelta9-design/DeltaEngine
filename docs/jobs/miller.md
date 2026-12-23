# Miller

## 1. The job
The miller grinds the grain and keeps a share, so he is trusted or suspected. He also keeps a dam, a wheel and a room full of dust.
The job lasts from year 1 to 129. From 130 on the game calls the business a bakery.
Without him, families grind by hand, bread fails and nobody is at the sluice when the pond rises.

## 2. What turns up
| work | a year | more likely |
|---|---|---|
| grain to grind (6 days) | 0.6 a home | big home |
| mill stream dry, summer | 0.08 a place with a mill | dry, warm, river |
| flour grows dear, winter | 0.035 a place with a mill | cold, large |
| mill pond over its banks, spring | 0.05 a place with a mill on a river | rain, hills |
| dust fire | 0.014 a mill | old mill, dry air, grief |

Dangers to each miller: called a thief 0.035, stones run dry 0.02, gears, mill race and lungs 0.012 each.
All rates are guesses. Looked up: the old English toll was one part in sixteen (a law of the 1200s). One essay counts a water mill for 382 people in Galicia about 1800 (not checked). Investigators put the 1872 fire at Tradeston mills, Glasgow, down to a spark from the stones.

## 3. What it does to people
- **Served well:** flour, a better opinion of the miller, friends made in the queue. Flour on trust in a lean winter is remembered.
- **Served badly or not at all:** grit, sour flour, another family's meal, hunger. Quarrels over water. Grain held back till it is dear. Flooded houses, burnt mills.
- **The miller:** pride in honest measure. Anger and shame when called a thief, and the family hears it too. Long nights, a cough, the gears, the race, the sluice, the fire.

## 4. Threads
The miller asks the stonecutter (mill stone), miller's hand (dressing), baker (no bread), carter, mason, carpenter, smith (sluice gate), banker (after a fire, from 82), bonesetter, healer, doctor, police officer, mayor and teacher (hungry child).
Others may ask for his three works; the farmer sends the farm's own grain to him after a harvest. His own dry stones can start a dust fire. Miller's hand and baker help out.

## 5. Measured
`try_job.py`: nothing has to be changed. 50,810 people live at the end.

| a year, while there are millers | 1-50 | 51-100 | 101-129 |
|---|---|---|---|
| millers | 15 | 40 | about 72 |
| grindings | 185 | 482 | about 990 |
| dry stream, lean winter, flood, fire | 2.9 | 9.3 | about 17 |
| dead of race, gears, flood, fire (some are neighbours) | 0 | 0.04 | about 0.1 |

The last column is worked out from the tool's line for 101 to 150, of which only 29 years have millers. A miller is busy about a third of the days (my own sum). The death odds are set so
that a few in a hundred millers die at the work in a life of it; that is a guess. The tool gives shares only for years 251-300. In a trial copy where bakers counted as millers, these went
well: grinding 97 in 100, stream 84, lean winter 85, flood 92, fire 90.

Left to look at. "Nobody does it in 251 to 300" is right. "who.age hardly ever changes anything" is right to keep: it keeps small children out of memories, and the script samples only grown-ups.

Lives it printed:
- Konrad Orlov gave out flour on trust in a lean winter (year 98), was known for giving honest measure (99) and got the sluices open in the night (101).
- Magda Popov, 20, died in a dust fire at Marco Olivares's mill (128). Emilia Nieves, 62, carries what happened.
- "Svetlana Zima, 22: lost the water from the meadows when Vesna Sadov dammed it for the mill."

## 6. In the game
Dawn: the sluice goes up, the wheel creaks. Morning: carts, sacks, a queue and talk. Evening: a white miller counts sacks. Night: a lantern while there is water.
When the dead walk: a stone house with grain, a mill race as a ditch, power without fuel, dust that can be lit.

## 7. What the rules cannot do yet
1. **A miller never comes to his own mill.** In a work for a business its head is the client, so only other millers or hands fight his fire.
2. **No miller after 129.** Roller mills and their blasts have nobody. Calls for his works then go to bakers.
3. **No toll in kind.** A price is days and costs. A share of the grain, and getting rich by it, cannot be said.
4. **No harvest or weather of the year.** A lean winter and a dry summer come by chance, not after a blight or drought. The farmer cannot ask for `flour grows dear` after a lost harvest:
   it is not among the works the roster promises.
5. **No flour store or price of bread.** A stopped mill only asks the baker and leaves memories.
6. **No wind.** A windmill cannot be told from a water mill.
7. **A crowd cannot act.** It cannot break or burn a mill.
