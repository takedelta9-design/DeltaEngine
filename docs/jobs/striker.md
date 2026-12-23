# Striker

## 1. The job
The smith holds the iron and taps. The striker swings the sledge there. A wrong blow lands on a hand.
Years 1 to 119; in 120 the smithy becomes an ironworks. Without strikers chains are welded worse or stay broken and great pieces are not forged.

## 2. What turns up
All rates are guesses; a search found no figures for strikers. A case is a notable job, not the daily hammering.

| work | to | a year each | why |
|---|---|---|---|
| chain to weld | farms, herds, boats, woods, quarry, mine, pit, carters | 0.3 to 0.9 by size, more in a hard frost | chains break, cold iron most; a bad weld parts under load |
| heavy piece to forge | the same without herds, and mills | 0.3 to 0.9 by size | anchors, axles, mill spindles |

Cart tyres are on the smith's card (wheel to bind); the striker helps there, as at the plough and the shoeing.
Later, other jobs can still ask for chains, but the works end at 119.

## 3. What it does to people
- **Helped:** they think better of the smithy.
- **Failed:** a chain parts, somebody under it dies or breaks a bone, and the striker carries that. A link may open again
  weeks later. A cracked piece is paid back, or resented.
- **Nobody comes:** work stands still and the business loses money, a piece is carted from the next town, a roped-up
  chain slips.
- **The striker:** a wild blow lands on the master's hand (bone, quarrel, shame), hot scale (sometimes an eye), a spent
  arm, deafness, drink after the heat, and at last the news of the ironworks. An older hand with a spent arm may come to
  fear the sledge and lay it down. A lost eye, deafness and drink are marked and make the next wild blow likelier.

## 4. Threads
Asks for: bonesetter (bones before 90, a shoulder always), doctor (bones and burns from 90), police officer (brawl),
charcoal burner, carter (fetch a piece), and itself (weld it again). The mark `drinks` is one other cards can ask about.
Asked by: the skipper (chain to weld).

## 5. Measured
`try_job.py` with all 41 finished cards beside it: nothing that has to be changed.
- Strikers: 36 in years 51 to 100 (with smiths who do it on the side).
- Cases a year then: chain 111, heavy piece 77. 82 and 81 in 100 go well, 5 and 6 badly, 13 are not done (5 or 6 of them
  cannot pay).
- Busy 8 % of their days on these two; their help at the smith's works comes on top.
- Dead under chains: 0.12 a year, about 16 over all years. Small numbers, they swing.
- Dangers a year: wild blow 1.2, scale 0.7, spent arm 0.4, drink 0.8.

Three from the runs:
- Svea Lundgren, 49: the striker's sledge came down where the hand was. Behind it: Klaus Forsberg, brought the sledge down
  wrong at the anvil (77).
- Grace Mercer, 57: knew the sledge had grown too heavy for them. Behind it: could not swing the sledge from dawn to dark
  any more (115).
- Katya Horvat, 27: under a load when a welded chain parts. Behind it: Roman Moravec, a chain broke and had to be
  welded (11).

## 6. In the game
- Morning: the bellows, the small tap of the smith, the heavy ring of the sledge, turn and turn.
- Noon: the striker drinks deep at the door, black to the elbows.
- Afternoon: a tyre goes on in the yard. A ring of fire, a hiss, steam, children at the fence.
- Evening: at the inn, talking too loud.
- When the dead walk: chains for gates and bridges, bars for doors. But the anvil is heard far off.

## 7. What the rules cannot do yet
1. **The client's kind of business.** A parted chain should set a boat adrift, drop a cage in a pit or send a wagon downhill. Needed: a fact `firm.kind` for `more`.
2. **Harm cannot come later.** `after` delays only a `need`; a death under a chain still falls on the day of the weld.
3. **The two at the anvil.** Wild blows cannot depend on what striker and smith think of each other, and a smith cannot send away a striker he no longer trusts. Needed: a fact for that tie, and an act that ends somebody's job.
4. **Giving up** works only through fear or lameness. There is no plain "too old".
5. **The end of a trade.** A card cannot say that a machine took the work. A danger in years 100-119 stands in.
6. **`worker.boss` is always 0 in a danger's own `more`.** It works only in what comes of something.
