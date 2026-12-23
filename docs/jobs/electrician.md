# Electrician

## 1. The job
From year 192 the electrician brings light. Early it is a wonder that some fear. Late, every house hangs on it.
Without the job, faults stay in the wall: houses burn, people take shocks, families sit in the dark. **A mistake does not show at once.**

## 2. What turns up
| work | to whom | a year, 251-300 |
|---|---|---|
| light in the house | mostly new homes; early the rich and the towns first | 537 |
| faulty wiring | old, worn, crowded homes; poor or tinkering households | 257 |
| power cut at home | worn and full homes | 334 |
| old wiring to tear out | from 235, mostly old homes | 252 |
| lamps for the loom hall | cloth mills | 6 |
| cable down the pit | collieries | 1 |

The rates are guesses with a few checks. The US has 818,700 electricians for about 132 million households (BLS and Census, 2024): 1 for 160. Here it is 1 for 100.
US homes had 45,000 electrical fires a year (NFPA, 2010-14): about 7 for 18,000 homes. By its odds the card asks for about 6.

## 3. What it does to people
- **Helped:** the first evening with electric light, a street that comes to look, a sounder house.
- **Badly done:** the house is more worn, so faults come more often. Some burn. A few kill. Then the family blames the electrician by name, the electrician and their kin feel shame, and a lawyer is asked for.
- **Not done:** shocks, fires, burns, falls in the dark, children afraid of it, spoiled food, cold.
- **Electrician:** shocks (the bold take more), ladders, shoulders, dust in old walls (asbestos; Rake 2009), and the news that a house they wired years ago is burning.
  How often they die is a guess, far above today's 5.3 in 100,000 (BLS 2024), so that it happens at all.

## 4. Threads
**Asks:** fire fighter (house fire), doctor (burn, broken bone, worn lungs), lawyer (somebody accused), mill owner (loom hall fire), colliery manager (firedamp).
**Others can ask** for all three roster works. Town power is the station engineer's, lines and meters the technician's. **Stand in:** technician, fitter, mechanic.

## 5. Measured
"nothing that has to be changed". 50,567 alive at the end. 178 electricians, busy 26 % of their days. Almost nothing stays undone late.
Dead a year, 201-250 and 251-300: faulty wiring 0.14 and 0.04, shock at work 0.32 and 0.02, ladder 0.02 and 0.00.
Two lines stay "to look at", `who.age` for children: the check counts grown-ups only, but here it reaches the children of a home.
Three lives it printed:
- Kate Maguire, a plumber first. 226: a house she wired years before is burning. 230: "lit a house that had only known candles". 232: another burns. 234: dies of a shock at work, 44.
- Livia Pardo, joiner, later founder of a village. 195: takes a shock. 197: first evening with electric light at home. 199: dies of a shock at work, 46.
- Hugh Wright, a bricklayer first. 291, at 61: "somebody died of wiring they had passed as sound". 293: comes off a ladder.

## 6. In the game
07:00 off with ladder and coil. Morning: boots showing from a loft. Noon: tapping a wall, ear close. Dusk: a lamp goes on, the family stands looking.
Night, a knock: "it has all gone dark". One hears "who did this wiring?" and "don't touch that".
When the dead walk: gets a generator going, wires a lamp, a radio, a live fence. A botched job burns down a refuge. A lit window draws the dead.

## 7. What the rules cannot do yet
1. **Something that comes years later and remembers the job:** `"after": [3, 30]` on an effect, keeping the home, the worker and the "because".
   Now a bad job only wears the house, and "an old job burns" picks some house in the place. No story leads back to the job.
2. **Whether a home or place has power** (`home.light`, `place.power`). Now light can be put in twice, it comes before the first power station (year 204 in the last try),
   and faults and cuts can hit unwired homes (they are only made rarer by year).
3. **An effect only when people did it themselves**, like the fuse mended with a nail.
4. **The kind of business in an effect** (`firm.kind`), so one work for all firms could start the right fire. Shops, inns and hospitals are left out: six works at most.
5. **Loss without a worker:** money or food gone from a home. A spoiled cold box can only make angry.
