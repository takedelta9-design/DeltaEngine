# Deckhand

## 1. The job
The hard, cold work on the deck of a modern boat, from year 200 (before that it is the fisher's). Early: open decks and bare winches. Late: the gear is a little safer. Without it fish turns soft on deck, gear is lost in gales and boats get into distress.

## 2. What turns up
Per boat and year. All rates are guesses.
- **deck in heavy weather** (2, winter, more on cold coasts and poor boats): all hands out in a gale.
- **catch to stow** (6): gut and ice a catch before it spoils.
- **gear caught fast** (0.7): the gear snags and the wire is under strain.
- **ice on the rigging** (2, winter, only cold coasts): chop it off or she rolls over.

Per deckhand and year: over the side (0.012), caught in the winch (0.04), drink ashore (0.13), strange at home (0.25, with children at home), worn by salt and cold (0.012).

Real numbers: US commercial fishing lost 114 per 100,000 a year in 2000-2017 (NIOSH). UK fishing lost 102 in 1996-2005, about half with the boat and half by personal accident (Roberts). Trawlers were worse than inshore boats. The card kills about 300 per 100,000, deck and ashore, over years like 1900 to 2000. That is a choice on the high side, so that towns know it.

## 3. What it does to people
- **The skipper** gets the catch in and the gear back. A death on deck leaves shame.
- **The deckhand** drowns, is hurt, loses the feeling of fingers, drinks the pay, comes home a stranger.
- **The crew** see it. Sometimes one hauls a mate back and they stay close. Sometimes one goes in after and drowns.
- **Home and town:** families listen to the wind. A boat comes in a man short. A stone is ordered with nobody under it.

## 4. Threads
It asks the fisher (boat in distress), skipper (boat to fit out, men to sign on), net maker, fish packer, doctor, stonecutter (gravestone), barkeeper, innkeeper (brawl), storekeeper (credit), police officer (quarrel at home) and teacher (child that falls behind). Its two roster works are there for others to ask, likely skipper and fisher.

## 5. Measured (years 251-300)
108 deckhands, busy 25 %. A year: 280 gales, 643 catches, 78 snagged nets, 38 iced boats, about 90 % done well. Over the side 0.7, winch 2, drink ashore 14, strange at home 7, worn hands 6. About 0.3 die. About 5 in 100 are sent to a doctor (worked out from the card; the doctor is not there yet).

"To look at": the `who.age` ranges under strange at home. They pick children of 5 to 14 for the teacher. The tool knows only grown-up ages, so it says they change nothing.

Three lives:
- Magnus Wahl, a fisher, married at 25 and had a son. Four years later he drowned going in after a shipmate.
- Paloma Maguire saw Niamh Lennox go over the side into the black water, and hauled her back by the collar. She kept both, the fear and the pride.
- Caleb Popov, 79, still fears what happened to George Popov, who went over the side and drowned.

## 6. In the game
Before light: kit bags on the quay, somebody still drunk. By day the boat is gone. On board, day and night: watches, boxes, ice, the winch. A landing: oilskins hung out, a full inn. A lost man: people standing on the quay. When the dead walk: deckhands tie, haul, gut and live weeks on a boat. They can take people to an island.

## 7. What the rules cannot do yet
1. **Mates and boss after a death.** A death takes the job first, so `mates` and `boss` then reach nobody. Mates cannot mourn a lost man, and what was for them stands before the `kill`, where `case.dead` is still 0. Wanted: keep the business of the case.
2. **Being away.** Nobody is ever at sea. A birth or a funeral cannot be missed. Wanted: days away per job, and a fact "was away".
3. **A crew.** Nobody knows who is on which boat. A boat cannot go down with all of them.
4. **Money.** No share of the catch. Drink cannot empty a purse: `pay` only goes to or from the business.
5. **A marriage under strain.** Ties at home change nothing. Months away cannot end a marriage.
6. **A danger during a work.** Going over the side cannot be tied to a gale.
7. **News.** `who.` facts on `news` are all 0, as nobody is reached yet. `person.` works.
