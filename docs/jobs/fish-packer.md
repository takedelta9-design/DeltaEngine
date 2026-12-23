# Fish packer

## 1. The job
Guts, salts, ices and boxes the catch in a cold shed, in shifts that follow the boats. From year 200 (knife, salt, barrels) to cold rooms, filleting machines and lorries. Without them the catch rots and bad fish goes out unchecked.

## 2. What turns up (all rates are guesses)
- **fish to pack**: 4 a year for each fishery, 3 people, 8 days. The fisher and deckhand ask for it too.
- **big run of fish** (added): every second autumn for each fishery, 5 people, 6 days.
- **spoiled fish**: 0.3 a year for each fishery. More where it is warm or there is no money for ice, under half once cold rooms come. Badly packed or unstowed catches add to it.

All three are the boats' own work (`dues`): the catch pays, not the skipper's savings.

## 3. What it does to people
- **Packed well**: the catch is saved, mates grow close. **Badly**: a lot turns. **Not at all**: it rots on the quay.
- **Bad fish gets out**: up to six in the place. A third are ill for days (past 55 they are sent to the doctor instead), now and then one dies, mostly the old.
- **After a death**: the packer is ashamed, some cannot go on, the skipper is accused. Short of money, a skipper has turned fish washed and sold.
- **The packer**: fish bones that fester (the young sit it out, past 45 they see the doctor), hands that stop closing, a cough from the reek, gas from the ice machine, the filleting machine, wet floors. The young are told they stink. A few are the fastest in the shed.

**Real numbers.** US seafood processing had about 6.7 injuries and illnesses for 100 workers a year, 2011 to 2017 ([NIOSH](https://www.cdc.gov/niosh/maritime/about/seafood-processing.html), read only as a search summary). The card gives about 9 (own estimate). Asthma is found in 2 to 8 of 100 who work with bony fish (search summary of a review); the cough here takes 1 of 100 a year. Deaths from fish are more common here than today, so that they are met: about 1 in 200,000 people a year, before what the doctor's fevers add.

## 4. Threads
- **Asks**: cooper for barrels (until 250), loader for lorries (from 225), doctor (fever, broken bone, deep wound, worn lungs), lawyer after a death, fitter when the ice machine leaks.
- **Asked by**: the fisher (fish to pack) and the deckhand (fish to pack, spoiled fish).

## 5. Measured (years 251 to 300)
Tried with the skipper, fisher, deckhand, net maker and plumber cards: nothing has to be changed. 92 packers, busy 37 %. A year: fish to pack 530 (57 % done well, 2 % badly, 28 % by the crew themselves, 12 % not), big run 45 (23 % not), spoiled fish 54 (34 % not), 26 ill and 0.24 dead of it. Of 100 packers a year: cut 2.0, hands 2.6, cough 0.9, machine 0.6, gas 0.3.

"To look at" says the age under 3 changes nothing: it samples grown-ups only. It keeps babies from dying of fish.

Three lives:
- Andrei Garner, 14, died in year 200 of bad fish from a lot Martha Zima found on the turn.
- Maire Blanco, 17, was told by Javier Donnelly that they stank of fish.
- Karl Vinter, skipper and packer both, passed a box of fish that made people ill, and six years later had turned fish washed and sold all the same.

## 6. In the game
At four the shed lamps burn: shovelled ice, knives, talk at the trough. At seven barrels, later boxes, stand on the quay. At noon the floor is sluiced and people step aside from the smell. When the dead walk they know how to keep food without power (salt, smoke). A full cold room is a larder until the power fails.

## 7. What the rules cannot do yet, most important first
1. **Buyers**: bad fish only reaches the fishery's own place. Wanted: `who: "buyers"`, a share of the people in places that buy from this business.
2. **A loss for a business**: a condemned lot costs it nothing. Wanted: `{"loss": days}` taken from the firm.
3. **Booked ahead**: long works (a day's catch, torn nets) book the crew weeks ahead, and a lot that must be packed within three days finds nobody. Wanted: urgent small work that goes before orders.
4. **Giving up, being sacked**: nothing ends a job after a death. Wanted: `{"quit": true}` and `{"sack": true}` on the worker.
5. **The real catch**: packing does not follow what the boats land. Wanted: a fact `firm.catch` for `more`.
6. **Wear of a business**: an ice machine cannot grow old. Wanted: `wear` and `firm.wear`.
7. **Either, or**: `hurt` and `need` are thrown apart, so the card splits them by age. Wanted: one throw for both.
8. **Night shifts**: no rule reads `hours`, so they cost neither sleep nor family.
