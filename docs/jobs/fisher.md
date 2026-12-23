# Fisher

## 1. The job
Early: an open boat, a net and lines, out before light. Nobody knows the coast yet. In a winter gale the family waits on the shore. Late: engines, winches and weeks on far grounds; few die.
Without fishers the skipper goes alone or the boat lies on the beach, there is no fish on the table, and nobody puts out to a boat in trouble.

## 2. What turns up
| work | when | how often |
|---|---|---|
| day's catch | each fishing business; one case is some 11 days for three | 6 a year |
| boat in distress | only when asked: by a gale here, or by the skipper | 8 of 10 gales |
| the shoals come in | autumn; halved from year 190 to 280 | 0.5 a year |
| far grounds | from year 210, coast only | 0.6, later 1.2 a year |
| drowned to be found | after a death at sea | when asked |

Dangers: a gale (winter; more for the bold, the poor and the unskilled; rarer on rivers), over the side, hook and knife, worn by the sea, off the quay at night (more in grief, shame or a hot temper).

Numbers. US fishing today loses 114 of 100,000 a year, against 4 in all work ([NIOSH](https://www.cdc.gov/niosh/maritime/about/commercial-fishing.html), 2000-2017). Grimsby deep-sea men in 1963 lost 5.7 of 1,000 (seen only in a search result).
I found no rate before 1900. The aim of about 1 in 100 a year early is a guess. So are all the rates of work, rescue and injury. The days are set to keep fishers busy.

## 3. What it does to people
- **Helped:** a rescued person and the rescuer are bound for life. A family waited on the shore. A rescuer may die going out, and the saved one carries that.
- **Not helped:** people die at sea with no boat put out. A family gets angry. Without a body there is nothing to bury.
- **The fisher:** pride in a full boat or a child's first trip; fear after the water; guilt over one not reached; quarrels over fishing grounds; a hand in the winch; a back that gives out. Fear can make them leave the boat, and a death makes the family fear the sea (shared rules).

## 4. Threads
Asks for: net maker (torn nets, new net), skipper (boat to fit out, men to sign on), cooper, fish packer, deckhand, storekeeper (credit, also for a house that lost its wage), innkeeper, healer or doctor, bonesetter, joiner (coffin), stonecutter (gravestone), police (somebody missing).
Asked by: the skipper and whoever else has a boat in trouble.

## 5. Measured
`try_job.py`: nothing that has to be changed. Years 251-300: 161 fishers, busy 70 %. A year: 696 catches (84 % well, 12 % badly, 2 % not), 5.4 boats in distress, 31 shoals, 54 far trips, 6.6 gales, 13.5 torn hands, 6.2 worn bodies, 1.3 falls off the quay.

| per 50 years, from year 1 | 1 | 51 | 101 | 151 | 201 | 251 |
|---|---|---|---|---|---|---|
| fishers | 26 | 77 | 136 | 201 | 188 | 161 |
| gales per 100 fishers a year | 10 | 8 | 9 | 8 | 6 | 4 |
| dead per 1,000 fishers a year | 23 | 12 | 12 | 7 | 3 | 2 |

About 260 die in 300 years. The first column is few people and swings from run to run.

Three lives it printed:
- Year 28, Oisin Connolly, 42: was saved by Colm Lennox, who did not come back from it.
- Year 119, Ivan Dolezal, 51: held it against the skipper that Grigor Zima was out in such weather. Then he had nobody to bury, because the water kept him.
- Year 125, Viktor Golub, 52: the business went under. Behind it: lost Vesna Golub, who died going out to Wendy Hayward's boat in a gale.

## 6. In the game
3 to 5: lanterns on the quay, boats pushed out. Noon: empty moorings, nets drying. Afternoon: baskets of fish, gulls, the smell. A gale: people with lamps on the shore. Night: somebody unsteady along the quay.
Once the dead walk: a boat is a safe bed, fish is food without a field, and fishers can row people off where the roads are lost.

## 7. What the rules cannot do yet
1. When the one who does the job dies, `mates` and `boss` reach nobody, because death takes them off the business first. After a death overboard or in a gale the crew remembers nothing and no new hand is asked for. Only after a rescue does it work.
2. No crew of one trip. A gale is thrown for each fisher alone, so one night cannot take several boats. `mates` are the rescuer's, never those of who is in trouble.
3. The catch moves no food and no price. A bad year is only memories.
4. No boat or net as a thing that is owned, wears out and sinks.
5. No fact for "somebody came" (`worker.skill` stands in) or "the worker is dead" (`case.dead` counts all).
6. Words cannot differ by river or coast. A `need` keeps no words: a fever from bad fish is traced to "had the boat out after fish".
7. Floods are on no card.
