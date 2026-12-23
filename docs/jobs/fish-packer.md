# Fish packer

## 1. The job
Guts, salts, ices and boxes the catch in a cold shed, in shifts that follow the boats. From year 200 (knife, salt, barrels) to cold rooms, filleting machines and lorries. Without them the catch rots and bad fish goes out unchecked.

## 2. What turns up (all rates are guesses)
- **fish to pack**: 4 a year for each fishery, fewer in a stormy year, 3 people, 8 days. The fisher and deckhand ask for it too.
- **big run of fish** (added): every second autumn for each fishery, 5 people, 6 days.
- **spoiled fish**: 0.3 a year for each fishery. More where it is warm or there is no money for ice, under half once cold rooms come. Badly packed or unstowed catches add to it.

All three are the boats' own work (`dues`): done even when money is short.

## 3. What it does to people
- **Packed well**: the catch is saved, the crew grow close. **Badly**: a lot turns. **Not at all**: it rots on the quay.
- **Bad fish gets out**: of six in the place some are sent to the doctor, others lie ill, never both. Now and then one dies, mostly the old.
- **After a death**: the packer is ashamed, some cannot go on, the skipper is accused. Short of money, a skipper has turned fish washed and sold.
- **The fishery**: a condemned lot, a lost run and a leaking ice machine cost money.
- **The packer**: fish bones that fester (a doctor or days at home), hands that stop closing, a cough from the reek, gas from the ice machine, the filleting machine, wet floors, more so in a hard winter. The young are told they stink. A few are the fastest in the shed.

**Real numbers.** US seafood processing had about 6.7 injuries and illnesses for 100 workers a year, 2011 to 2017 ([NIOSH](https://www.cdc.gov/niosh/maritime/about/seafood-processing.html), read only as a search summary). The card gives about 9 (own estimate). Asthma is found in 2 to 8 of 100 who work with bony fish (search summary of a review); the cough here takes 1 of 100 a year. Deaths from fish are more common here than today, so that they are met: about 1 in 200,000 people a year, before what the doctor's fevers add.

## 4. Threads
- **Asks**: cooper for barrels (until 250), loader for lorries (from 225), doctor (fever, broken bone, deep wound, worn lungs), lawyer after a death, fitter when the ice machine leaks.
- **Asked by**: the fisher (fish to pack) and the deckhand (fish to pack, spoiled fish).

## 5. Measured (years 251 to 300)
Tried with the skipper, fisher, deckhand and net maker and the other finished cards: nothing has to be changed. 77 packers, busy 48 %. A year: fish to pack 540 (58 % done well, 3 % badly, 27 % by the crew themselves, 12 % not), big run 48 (20 % not), spoiled fish 61 (28 % not), 23 ill and 0.26 dead of it. Of 100 packers a year: cut 1.6, hands 1.8, cough 1.0, machine 0.7, gas 0.2.

Three lives:
- Mabel Maclean starts at 17 and at 18 passes a box of fish that makes people ill. At 20 she is told that she stinks of fish, and packs more boxes in a shift than anybody.
- Dino Lima, a cook, comes to the shed at 18, catches a hand in the filleting machine at 33 and begins to wheeze at the smell of fish at 45.
- Marco Reyes, a packer at 16, has the fishery at 31. At 50 he lets fish go out that nobody has looked at. At 52 he stands at the trough through the big run on two hours' sleep a night.

## 6. In the game
At four the shed lamps burn: shovelled ice, knives, talk at the trough. At seven barrels, later boxes, stand on the quay. At noon the floor is sluiced and people step aside from the smell. When the dead walk they know how to keep food without power (salt, smoke). A full cold room is a larder until the power fails.

## 7. What the rules cannot do yet, most important first
1. **Buyers**: bad fish only reaches the fishery's own place. Wanted: `who: "buyers"`, a share of the people in places that buy from this business.
2. **Booked ahead**: long works (a day's catch, torn nets) book the crew weeks ahead, and a lot that must be packed within three days finds nobody. Wanted: urgent small work that goes before orders.
3. **Giving up, being sacked**: nothing ends a job after a death. Wanted: `{"quit": true}` and `{"sack": true}` on the worker.
4. **The real catch**: packing does not follow what the boats land. Wanted: a fact `firm.catch` for `more`.
5. **Wear of a business**: an ice machine cannot grow old. Wanted: `wear` and `firm.wear`.
6. **Night shifts**: no rule reads `hours`, so they cost neither sleep nor family.
7. **Shed and boat**: `mates` are all who work there. The card asks for the mark `boats` to leave out those at sea.
