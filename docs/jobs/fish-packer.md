# Fish packer

## 1. The job
Guts, salts, ices and boxes the catch in a cold shed, in shifts that follow the boats. From year 200 (knife, salt, barrels) to cold rooms, filleting machines and lorries. Without them the catch rots and bad fish goes out unchecked.

## 2. What turns up (all rates are guesses)
- **fish to pack**: 4 a year for each fishery, 3 people, 8 days.
- **big run of fish** (added): every second autumn for each fishery, 5 people, 6 days.
- **spoiled fish**: 0.3 a year for each fishery. More where it is warm or there is no money for ice, under half once cold rooms come. Badly packed catches add to it.

## 3. What it does to people
- **Packed well**: the catch is saved, mates grow close. **Badly**: a lot turns. **Not at all**: it rots on the quay.
- **Bad fish gets out**: up to six in the place. A third are ill for days, some see the doctor, a few die, mostly the old.
- **After a death**: the packer is ashamed, some cannot go on, the skipper is accused. Short of money, a skipper has turned fish washed and sold.
- **The packer**: fish bones that fester, hands that stop closing, a cough from the reek, gas from the ice machine, the filleting machine, wet floors. The young are told they stink. A few are the fastest in the shed.

**Real numbers.** US seafood processing had about 6.7 injuries and illnesses for 100 workers a year, 2011 to 2017 ([NIOSH](https://www.cdc.gov/niosh/maritime/about/seafood-processing.html), read only as a search summary). The card gives about 10 (own estimate). Asthma is found in 2 to 8 of 100 who work with bony fish (search summary of a review); the cough here takes 1 of 100 a year. Deaths from fish are far more common here than today, so that they are met.

## 4. Threads
- **Asks**: cooper for barrels (until 250), loader for lorries (from 225), doctor (fever, broken bone, deep wound, worn lungs), lawyer after a death, fitter when the ice machine leaks.
- **Asked by**: the roster offers both works to others, most likely fisher and deckhand. Their cards were not there to try.

## 5. Measured (years 251 to 300)
122 packers, busy 34 % from this card alone. A year: fish to pack 419 (88 % well, 3 % badly, 4 % not), big run 55, spoiled fish 40 (11 % badly), 10.5 ill and 0.16 dead of it. Of 100 packers a year: cut 2.0, hands 2.6, cough 1.1, machine 0.6, gas 0.2. Nothing has to be changed. "To look at" says the age under 3 changes nothing: it samples grown-ups only. It keeps babies from dying of fish.
- Nordby 202: Ivar Moe, 6, keeps "what happened to Ylva Moe". She died of bad fish, from a lot found on the turn after the big run came in. Ulf Sundberg, who handled it, "could not nail down a lid after the death".
- Hallby 204: Bjorn Bjork, 19, "was told by Magnus Holmberg that they stank of fish".
- Tihoreka 201: Ljuba Dubov, 42, "had turned fish washed and sold all the same".

## 6. In the game
At four the shed lamps burn: shovelled ice, knives, talk at the trough. At seven barrels, later boxes, stand on the quay. At noon the floor is sluiced and people step aside from the smell. When the dead walk they know how to keep food without power (salt, smoke). A full cold room is a larder until the power fails.

## 7. What the rules cannot do yet, most important first
1. **Buyers**: bad fish only reaches the fishery's own place. Wanted: `who: "buyers"`, a share of the people in places that buy from this business.
2. **A loss for a business**: a condemned lot costs it nothing. Wanted: `{"loss": days}` taken from the firm.
3. **Giving up, being sacked**: nothing ends a job after a death. Wanted: `{"quit": true}` and `{"sack": true}` on the worker.
4. **The real catch**: packing does not follow what the boats land. Wanted: a fact `firm.catch` for `more`.
5. **Wear of a business**: an ice machine cannot grow old. Wanted: `wear` and `firm.wear`.
6. **Either, or**: `hurt` and `need` are thrown apart, so a few count twice. Wanted: one throw for both.
7. **Night shifts**: no rule reads `hours`, so they cost neither sleep nor family.
