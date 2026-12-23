# Electrician

## 1. The job
From year 192 the electrician brings light. Early it is a wonder that some fear. Late, every house hangs on it.
Without the job, faults stay in the wall: houses burn, people take shocks, families sit in the dark. **A mistake does not show at once.**

## 2. What turns up
| work | to whom | a year, 251-300 |
|---|---|---|
| light in the house | mostly new homes; early the rich and the towns first | 536 |
| faulty wiring | old, worn, crowded homes; poor or tinkering households | 309 |
| power cut at home | worn and full homes | 353 |
| old wiring to tear out | from 235, mostly old homes | 249 |
| lamps for the loom hall | cloth mills | 6 |
| cable down the pit | collieries | 2 |

The rates are guesses with a few checks. The US has 818,700 electricians for about 132 million households (BLS and Census, 2024): 1 for 160. Here it is 1 for 100.
US homes had 45,000 electrical fires a year (NFPA, 2010-14): about 7 for 18,000 homes. By its odds the card asks for about 6.

## 3. What it does to people
- **Helped:** the first evening with electric light, a street that comes to look, a sounder house.
- **Badly done:** the house is more worn, so faults come more often. Some burn. A few kill. Then the family blames the electrician by name, the electrician and their kin feel shame, and a lawyer is asked for.
- **Not done:** shocks, fires, burns, falls in the dark, children afraid of it, spoiled food, cold.
- **Electrician:** shocks (the bold take more, and a mate who sees it takes fright), ladders, shoulders, dust in old walls (asbestos; Rake 2009), and the news that a house they wired years ago is burning.
  How often they die is a guess, far above today's 5.3 in 100,000 (BLS 2024), so that it happens at all.

## 4. Threads
**Asks:** fire fighter (house fire), doctor (burn, broken bone, worn lungs), lawyer (somebody accused), mill owner (loom hall fire), colliery manager (firedamp).
**Others can ask** for all three roster works. The master builder asks for light in a new house, on top of this card's own, so some new house is wired twice; the roofer asks for faulty
wiring after a bad roof, the plumber after a burst pipe nobody mends. Town power is the station engineer's, lines and meters the technician's. **Stand in:** technician, fitter, mechanic.

## 5. Measured
With the fire fighter, street keeper and plumber beside it: "nothing that has to be changed", 50,924 alive at the end. 190 electricians, busy 24 % of their days. Almost nothing stays undone late.
Dead a year, 201-250 and 251-300: faulty wiring 0.14 and 0.10, shock at work 0.18 and 0.00, ladder 0.06 and 0.02. Such small numbers jump from try to try.
Two lines stay "to look at", `who.age` for children: the check counts grown-ups only, but here it reaches the children of a home.
Three lives it printed:
- Bruno Cabral: takes a shock at 51 (205); at 59 a house he wired years before is burning; at 62 he "lit a house that had only known candles"; at 63 he "found the charred wire before it took the house".
- Carmen Bellini: takes a shock at 32 (198), hears of a burning house at 40, dies of a shock at work at 43.
- Kathleen Carey, 56: "somebody died of wiring they had passed as sound. Behind it: Mairead Carey, the wiring at home sparked and smelled of burning." (268)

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
6. **Who dies has no work any more,** so `mates` and `boss` below a `kill` reach nobody: nobody at work can mourn the one the current took, or blame themselves for sending them.
