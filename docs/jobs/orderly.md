# Orderly

## 1. The job
From year 95, in hospitals. The lowest hands on the ward. They turn, lift and wash, hold whoever does not know where they are, and lay out the dead. Early there is straw, lice and a board down the stairs. Late there are bells, curtains and hoists. Without them people lie in their own wet, fall when they try to get up alone, get out of the window raging, and the dead lie among the living.

## 2. What turns up
| work | to whom, and what makes it likelier | a year at the end |
|---|---|---|
| patient to lift | somebody in a hospital town: old, lame, fever year. One case is a whole stay | 650 |
| raging patient | the old, drinkers, hot heads, fever years | 53 |
| newcomer to scrub | the poor and alone from bad houses, years 95 to 210 | 14 in years 101-150, 0 now |
| dead to lay out | a death in a hospital town: 17 of 100 in year 95, 55 from year 250 | 78 |

The share of deaths follows England, where 58 of 100 died in hospital in 2004. The other rates are guesses.
Dangers: the back (inside a lift, so the memory names the patient), blows from a raging one, a fever off the sheets, too many carried out, and the pockets of the dead.

## 3. What it does to people
Patients are washed, shaved, combed and talked to, or dropped, scalded, handled roughly, left in wet straw. One held too hard can die (rare): the orderly never gets over it and is accused. Families take both their hands, or remember the ring that did not come home. The orderly gets a bad back, fever, blows, sometimes drink (a drinker is 6 times likelier to rage), and sometimes pride: somebody carried for weeks walks out.

Back: US figures give about 2 muscle and back injuries with days off per 100 nursing assistants a year (BLS 2015). We have 4, as most years have no hoists (guess). A US survey found 35 of 100 nursing home assistants hurt by residents in a year. Ours: 9 of 100 are hurt badly enough to lie down.

## 4. Threads
Asks: doctor (broken bone, burn, high fever), nurse (wound to dress), head physician (plague on the ward), hospital porter (way to the mortuary, from 180), police officer (somebody missing, theft), lawyer (somebody accused), innkeeper (until 190) and barkeeper (from 190).
Asked by: none of the finished cards, so it has its own rates.

## 5. Measured
Years 251 to 300: 36 orderlies, busy 41 %. Lifts: 90 % well, 3 % badly, 1 % by themselves, 5 % not. About 0.3 dead a year from falls and holding down (small: it moved between 0.2 and 0.8 over the tries). Per 100 orderlies a year: back 4, blows 9, fever 2, numb 8, pockets 1.
`try_job.py`: nothing has to be changed. To look at: newcomer to scrub is 0 at the end because it stops in 210. `person.lame` and `person.weary` are 0 when this card is nearly alone. In a try with the other finished cards (an earlier version) the warning was gone, with 52 orderlies, busy 38 %.

Three of the lives:
- Enya Quinn, 29 years an orderly: "the night Finbar Breen wrenched a rail off the bed and swung it", "talked Mairead Ahern round without laying a hand on them", "saw Sorcha Madden walk out of the door after weeks of being carried", and years later "washed Sorcha Madden and could not bring themselves to draw the sheet up".
- Galina Sokol, 51: "felt the back give while heaving Daisy Miller up".
- Kaja Borg, 74: "seeing Olaf Holmberg carried out on a board with one arm hanging", "the ring that did not come home with Olaf Holmberg".

## 6. In the game
Six in the morning: buckets at the back door, a grey orderly walking home. Day: two voices count to three and heave. Evening: a shout from a window, somebody in a nightshirt in the street. Night: one lamp, a basin, a sheet drawn up.
When the dead walk: they can lift the hurt and tie somebody to a bed. They are alone with the newly dead, so they see the first one move.

## 7. What the rules cannot do yet
1. `at` looks only at the patient's own place. Nobody from a village is ever brought to the hospital nearby.
2. There is no "taken into hospital" and no "where somebody died". Patients are drawn by age and chance, the dead by their family's town. The age of the dead cannot be asked.
3. Nobody can lose the job. A thief of the dead stays on the ward.
4. `risk` and effects cannot ask how many hands came. Lifting alone is as safe as lifting in pairs.
5. A place cannot buy a hoist. The year stands in for it, the same everywhere.
6. One line cannot name both `{by}` and `{other}`: the second stays unfilled.
