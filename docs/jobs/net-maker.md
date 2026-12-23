# Net maker

## 1. The job
Keeps the boats' nets whole, ashore. Often a widow or a lamed fisher. The game has the title until year 199. Later, fisher and deckhand mend half as well. Without the job, boats lie idle or fish with holes.

## 2. What turns up
Rates and days are guesses. A drifter could shoot 85 nets (a 1935 newspaper), so mending never stopped.
- **torn nets**: 5 a year for each fishing business, 12 days. More for poor boats and big crews, half as many with nylon (year 250 on).
- **new net**: about 0.4 a year, in winter, 35 days and 55 days' pay.
- **nets to bark**: each spring until year 262. Unbarked nets rot and tear.
- **nets cut at night**: rare, more in big places.

## 3. What it does to people
- **Skippers:** a bad mend loses a haul, and they remember who tied the knot. A poor one sails with rotten nets or asks the bank. Cut nets make them suspect somebody.
- **Menders:** pride in nets that hold; the lamed are glad to earn; mourners find quiet. A tired or mourning mender ties worse knots.
- **Dangers:** a fouled hook poisons a hand (3 in 100 a year), the barking copper scalds (1 in 100), tarred nets take fire (4 in 1,000). All three can kill. Fingers stiffen (6 in 100) and eyes give out.

## 4. Threads
- **Asks:** storekeeper (credit), banker (loan), police officer (theft, brawl), healer (before 90), doctor, apothecary (ointment), fire fighter, and itself.
- **Asked by:** expected from skipper, fisher and deckhand.

## 5. Measured
Nothing has to be changed. Net makers in years 1, 51, 101, 151: 16, 42, 78, 124. A year in 151 to 200: 814 torn nets, 54 new nets, 115 barkings, 7 cut. About 0.1 die of it a year.

To look at:
- *Nobody does it in years 251 to 300:* right, see part 1. With stand-in cards, fisher and deckhand did 3 in 4 of the torn nets.
- *who.lame hardly matters:* in this try almost nobody is lame.

Results are only shown for years 251 to 300. So a stand-in copy also held "fish packer": 108 people, busy 35 %. Torn nets 84 % done well, 5 % badly, 6 % by themselves, 5 % not. New nets 13 % not, mostly too dear.

Three lives:
- Hedda Hagen's nets rotted on the poles after a poor barking (year 5). Two years later a knot that Saga Grondal tied lost her a haul.
- Emma Tanner, 67, still sees what happened to Daisy Ward, who died in a fire among the tarred nets.
- Oliver Cooper watched a net of his winter's work go out to sea. At 66 he kept going by the needle with a body fit for little else.

## 6. In the game
Dawn: the mender looks at what came back torn. Day: brown nets on poles, old men and widows talking. Spring: stink from the copper. Night: one lamp in the loft. When the dead walk: nets across lanes, snares, slings, and fish when the fields are lost.

## 7. What the rules cannot do yet
1. **Lost money.** `pay` only moves money between a person and the mender's business, and is refused in `undone`. A lost haul can only be felt. Needed: `"cost": days`.
2. **No net maker from year 200.** The Fishery has `fisher|deckhand|fish packer` in `trades.rs`. It needs a fourth word.
3. **Widows and the lamed.** `draw` knows only traits, not `lame`, `alone`, `woman` or `grief`. And the lame may give up any job, also one done sitting.
4. **Paid twice.** The skipper's purse pays each mend, also when the mender works for that boat.
5. **The crew.** `mates` are the mender's. Nobody can name those who work for the client's business.
6. **`tie` in `undone`** is refused, also between client and `other`.
7. **`days`, `costs`, `alone` cannot change with the year** (netting made by machine).
8. **A business cannot burn**, so the loft fire asks for a house fire. Twine cannot be ordered: the spinner has only "yarn for the loom".
