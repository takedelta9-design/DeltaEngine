# People and civilization

Agreed with the user on 2026-12-20, piece by piece; slowly, because it gets large. How the built part works: ENGINE.md, "People".

## Decided
- Everybody is a person with a record, nobody only a number
- 300 years from the first settlers to modern times, **then the outbreak** (it is a zombie survival game). Ruins, graves and survivors have a real past
- A few settled regions with wilderness between them, one of them near the start
- Three levels of detail: far away season by season; in your area by daily routine; near you in full. Who has met you keeps what they remember
- It is to be seen while a world is made

## Order of work
- [x] 1. People, families, lineage, places, paths; on the map while a world is made; a page to read everybody's life (2026-12-20)
- [x] 2. Work and trade: 24 wares, prices of every place, 25 kinds of business that open, hire, are handed on and go broke; trades that fit the time (2026-12-20)
- [x] 2b. Sickness from person to person, with who gave it to whom: the engine the outbreak will run on (2026-12-20)
- [x] 2c. The map in the game (M): everybody, every business, every sickness, over all the years (2026-12-20)
- [x] 3a. Friends and feuds: who likes whom follows from work, neighbours, school and character (2026-12-21, 0.9.0)
- [ ] 3b. Wants and needs, what people know of each other, feuds that lead to something: now part of `LIVES.md`, with every profession, houses, money and memory
- [x] 4. The outbreak in the simulation: who bit whom, who flees where, which towns fall (`risen.rs`)
- [ ] 4b. The same while the game is played, and what is left behind
- [x] 5. Places in the game: every home and business stands in the world, with streets, paths and bridges, none of it in a river or on one another (2026-12-20, 0.8.0)
- [x] 5b. Rooms, stairs, furniture, doors that open, things to find (2026-12-21, 0.9.0)
- [ ] 5b2. Fields, fences, graves
- [x] 5c. Animals in the same 300 years (2026-12-21, 0.9.0; `ANIMALS.md`)
- [ ] 5c2. Plants and items in the same 300 years (`LIVING_WORLD.md`)
- [x] 6. Meeting them: routine, talk, and falling back into the plan of the day when you leave (2026-12-21, 0.9.0)
- [ ] 6b. Bodies from lineage: children look like their parents

## What the user wants
(2026-12-20: the map belongs into the game, the web page is only an extra; jobs "behind real businesses"; viruses have to spread for real.)
Civilization starts after the land is made, like Dwarf Fortress: 50,000 people or more, each with name, family, lineage, personality, wants, needs, job, friends, enemies and a
record of their life. A timeline of the whole world. Boxes as placeholders for homes. Paths that come from use. A thought-out economy. Everybody is simulated roughly until the
player meets them and falls back into the rough state when the player leaves.

## What others do (read on 2026-12-20)
- Dwarf Fortress: most of the population is only a number per place; a small share are "historical figures" with events, family and relationships
  (dwarffortresswiki.org, Historical figure). Adams' four principles: do not overplan, break the system down, do not overcomplicate, follow the real world (Game AI Pro 2, ch. 41).
- S.T.A.L.K.E.R.: full behaviour within about 150 m, a coarse one for everybody else (interviews with Iassenev, gamedeveloper.com).
- Talk of the Town / Neighborly: only the big events of a life are simulated, only a share of the days, the rest is filled in; hundreds of people, 100 years and more (Neighborly, CoG 2022).
- Economy: Doran and Parberry: farmers, miners, refiners, woodcutters, smiths; everybody has an idea of the price and corrects it after each trade; who goes broke takes up the job that
  pays best. 200,000 updates a second on one PS3 core. One market only: several markets joined by slow trade routes are named as open work. Tiny differences in arithmetic
  change the outcome, so the order of calculation has to be fixed if a seed is always to give the same history.
- Paths: Helbing's trail model: walking wears a trail, worn ground draws more walkers, unused trails fade.

## What our world offers (measured, seeds 42 and 129825)
68,700 km2, of it 40,600 km2 land. Flat and mild enough for fields (slope under 10 %, 5 to 27 C on average): 5,900 to 6,900 km2, rain not yet looked at.
50,000 people in villages of 150 are about 330 villages: one every 4 km if they share the good land.

## Open questions
How many should survive the outbreak (the game begins on its first day); whether there were wars. (Whether the simulation goes on while the game is played: yes, decided 2026-12-22, see `LIVES.md`.)
