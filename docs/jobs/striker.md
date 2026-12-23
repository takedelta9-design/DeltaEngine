# Striker

## 1. The job
The smith holds the iron and taps. The striker swings the sledge there. A wrong blow lands on a hand.
Years 1 to 119; in 120 the smithy becomes an ironworks. Without strikers chains are welded worse or stay broken and great pieces are not forged.

## 2. What turns up
All rates are guesses; a search found no figures for strikers. A case is a notable job, not the daily hammering.

| work | to | a year each | why |
|---|---|---|---|
| chain to weld | farms, herds, boats, woods, quarry, mine, pit, carters | 0.3 to 0.9 by size | chains break; a bad weld parts under load |
| heavy piece to forge | the same without herds, and mills | 0.3 to 0.9 by size | anchors, axles, mill spindles |

Cart tyres are on the smith's card (wheel to bind); the striker helps there, as at the plough and the shoeing.
Later, other jobs can still ask for chains. Smiths, metalworkers or fitters then do it half as well.

## 3. What it does to people
- **Helped:** they think better of the smithy.
- **Failed:** a chain parts, somebody under it dies or breaks a bone, and the striker carries that.
- **Nobody comes:** work stands still, a piece is carted from the next town, a roped-up chain slips.
- **The striker:** a wild blow (broken bone, quarrel, shame), hot scale (sometimes an eye), a spent arm, deafness, drink after the heat, and at last the news of the ironworks.

## 4. Threads
Asks for: bonesetter (bones before 90, a shoulder always), doctor (bones and burns from 90), police officer (brawl), charcoal burner, carter (fetch a piece), and itself (weld it again).
Asked by: the skipper (chain to weld).

## 5. Measured
`try_job.py` with the smith, smith's mate, metalworker and plumber beside it: nothing that has to be changed. To look at: nobody does it in years 251 to 300. Right for a job of the old days. The numbers below come from a copy of the program that prints every 50 years; it lives the same world.
- Strikers: 38 in years 51 to 100 (with smiths who do it on the side).
- Cases a year then: chain 97, heavy piece 73. 92 in 100 go well, 5 badly, 3 are not done.
- Busy 8 % of their days on these two; their help at the smith's works comes on top.
- Dead under chains: 0.12 a year, about 14 over all years. Small numbers, they swing.
- Dangers a year: wild blow 1.5, scale 0.8, spent arm 0.7, drink 1.2.
- Lame (0.3 or more) among strikers over fifty: 17 in 100, of all that age 1 (small sample).

Three from the runs:
- *Hazel Rowe, 37: under a load when a welded chain parts. Behind it: Walter Hale, a chain broke and had to be welded.*
- *Cormac Fallon, 63: the striker's sledge came down where the hand was. Behind it: Ewan Munro, brought the sledge down wrong at the anvil.*
- *Frank Thorne: at 39 heard that the new ironworks would have no use for a striker, at 45 was burnt by hot scale.*

## 6. In the game
- Morning: the bellows, the small tap of the smith, the heavy ring of the sledge, turn and turn.
- Noon: the striker drinks deep at the door, black to the elbows.
- Afternoon: a tyre goes on in the yard. A ring of fire, a hiss, steam, children at the fence.
- Evening: at the inn, talking too loud.
- When the dead walk: chains for gates and bridges, bars for doors. But the anvil is heard far off.

## 7. What the rules cannot do yet
1. **The client's kind of business.** A parted chain should set a boat adrift, drop a cage in a pit or send a wagon downhill. Needed: a fact `firm.kind` for `more`.
2. **Later.** A weld cannot fail a month after it is made. Needed: a delay on `need` and on effects.
3. **The two at the anvil.** Wild blows cannot depend on what striker and smith think of each other, and a smith cannot send away a striker he no longer trusts. Needed: a fact for that tie, and an act that ends somebody's job.
4. **The one beside me.** `mates` throws for each. It can hit two or nobody; in a one-man smithy always nobody. Needed: `who: "beside"`, the boss first.
5. **Giving up.** Nobody lays the sledge down for age. Some strikers are 70.
6. **The end of a trade.** A card cannot say that a machine took the work. A danger in years 100-119 stands in.
7. **Kinds of harm.** A lost eye and deaf ears are only lameness or a memory.
