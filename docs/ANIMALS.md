# Animals: 300 years of wild, farm and bird life

`worldsim animals <folder> [years]` or `beasts::make(dir, watch)` runs them over a world that has its land and its people. They leave
`animals.bin` (about 20 MB) and `animals_years.csv` (every 10 years a line for each kind: alive, born, and what the others died of).
34 kinds live one by one, 21 small kinds (mice, fish, insects, chickens ...) are a number in every patch of 256 m.
Nothing keeps a kind alive and nothing puts one back.

## How it runs
- Steps of half an hour. Every animal knows when it acts next (about once a day), until then it is skipped.
- Tiles of 4 km take turns, so two that touch never run together. A tile goes on for 4 and then 3 days. Once a week everybody is counted.
- Chance comes from the seed, the number of the animal and the time: the same seed gives the same file on any number of threads.

## The rules
- **Room**: each kind has a density for good land, less where it is too cold, too hot or too dry. The fuller it is, the fewer are born, the more fall ill
  and the more move away. Hunters have only as much room as the game can feed, and less when the game gets rare.
- **Food**: snow and drought make the time lean, some years far more than others. Who finds nothing lives on its reserve, then starves.
- **Hunting**: wolf, lynx, lion, bear, crocodile and eagle take what they see within 500 m, the young, old and sick most easily. A pack shares the kill,
  foxes, ravens and others eat the rest. Small prey can not be caught to the last one.
- **Young**: a season for each kind, one mate from nearby, best not of her own blood (young of close kin are weaker). Mother and father are written down,
  traits are inherited. The grown young leave for a place with room, food and others of their kind. Storks are away in winter, bears sleep through it.
- **Death** leaves meat, then soil, and the seeds the animal carried.
- **People**: hunting grows with the people within 12 km and with bows, muskets, rifles. Hunters that take cattle may be shot for it.
- **Farms**: the first animals come by ship, new places take some from the old one. As many are kept as the people want (`HEADS`), the rest is slaughtered.
  Who has too few or no male buys from the nearest place.
- The numbers are in `gen_kinds.py` (`TUNE`, `HEADS`, `SMALL`), which makes `kinds.rs` out of LIVING_WORLD.md.

## What came out (year 300; none of the 34 kinds died out in any of the three worlds)
| | 108079 | 127439 | 129825 |
|---|---|---|---|
| alive: year 0 / 100 / 200 / 300 | 84,699 / 118,501 / 142,444 / 149,968 | 79,359 / 107,953 / 134,107 / 148,299 | 71,114 / 117,214 / 140,173 / 154,240 |
| wild, farm | 104,352, 45,616 | 93,876, 54,423 | 99,933, 54,307 |
| wolf, lynx, brown bear, lion | 212, 148, 186, 61 | 143, 86, 86, 136 | 164, 159, 165, 35 |
| red deer, roe deer, wild boar | 10,199, 11,089, 9,040 | 6,790, 9,578, 6,073 | 7,464, 8,956, 6,653 |
| moose, reindeer, ibex | 1,088, 3,135, 2,980 | 600, 4,690, 3,425 | 429, 6,491, 4,918 |
| gazelle, zebra, elephant | 14,983, 14,265, 1,847 | 13,270, 19,851, 2,005 | 15,506, 14,979, 1,887 |
| fox, badger, crocodile | 4,406, 5,858, 2,039 | 3,215, 3,360, 1,686 | 3,977, 3,961, 1,857 |
| cattle, sheep, pigs | 9,201, 11,434, 9,211 | 10,877, 13,409, 11,827 | 10,695, 12,989, 12,190 |
| deer, boar, moose, ibex for each wolf or lynx | 104 | 136 | 108 |
| gazelles and zebras for each lion | 479 | 244 | 871 |
| of the dead of these prey, killed by hunters: north, savanna | 23 %, 27 % | 20 %, 39 % | 22 %, 19 % |
| seconds for 300 years on 8 threads (busy machine, nice 19) | 526 | 455 | 579 |

Checked: 12 years with 1 and with 7 threads give the same files, byte for byte; every line of the tables adds up; `animals.bin`, read by a separate
script, has the same numbers as the table.

A whole new world on 12 threads (4711, 2026-12-21): land 300 s, people 20 s, animals 446 s, 750 s together. All 34 kinds alive in year 300, 147,146 animals.

## What is weak
- Lions are few and could die out on another seed: down to 22 (108079, year 250), 27 (129825, year 50). Only these three seeds ran for 300 years.
- The total goes over 150,000 for some decades: 161,000 in 108079 around year 290.
- The first 10 years are a shock: the animals start out evenly spread, and red deer, zebras and gazelles fall by 11 to 24 % before they settle.
- "Something else" (illness, accidents, first weeks) is the largest cause of death for most kinds. It is a fixed share, not a real sickness.
- Hardly any big game is left within 8 km of a town of 400 or more in year 300.
- Rivers are no barrier, nobody drinks, and hunters only see what is in their own 4 km tile.
- The densities are tuned until the numbers hold, they are not measured ones.
