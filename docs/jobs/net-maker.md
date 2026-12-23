# Net maker

## 1. The job
Keeps the boats' nets whole, ashore. Often a widow or a lamed fisher. The game has the title until year 199. Later, fisher and deckhand mend half as well. Without the job, boats lie idle or fish with holes.

## 2. What turns up
Rates and days are guesses. A drifter could shoot 85 nets (a 1935 newspaper), so mending never stopped.
- **torn nets**: 5 a year for each fishing business, 12 days. More for poor boats and big crews, half as many with nylon (year 250 on).
- **new net**: about 0.4 a year, in winter, 35 days and 55 days' pay.
- **nets to bark**: each spring until year 262. Unbarked nets rot and tear.
- **nets cut at night**: rare, more in big places.

Mending and barking are the boats' own work (`dues`). A new net and cut nets the skipper pays for.

## 3. What it does to people
- **Skippers:** a bad mend loses a haul, and they remember who tied the knot. A poor one sails with rotten nets or asks the bank. Cut nets make them suspect somebody.
- **Menders:** pride in nets that hold; the lamed are glad to earn; mourners find quiet. A tired or mourning mender ties worse knots.
- **Dangers:** a fouled hook poisons a hand (3 in 100 a year), and the healer or doctor takes it from there. The barking copper scalds (1 in 100), tarred nets take fire (4 in 1,000); those two can kill on the spot. Fingers stiffen (4 to 6 in 100) and eyes give out.

## 4. Threads
- **Asks:** storekeeper (credit), banker (loan), police officer (theft, brawl), healer (before 90), doctor, apothecary (ointment), and itself.
- **Asked by:** skipper, fisher and deckhand, for torn nets and new ones.

## 5. Measured
Tried with the skipper, fisher, deckhand, fish packer and plumber cards: nothing has to be changed. Net makers in years 1, 51, 101, 151: 12, 26, 47, 89. A year in 151 to 200: 753 torn nets, 58 new nets, 91 barkings, 6 cut. One person dies of this card in the whole try, of a scald.

From year 200 nobody holds the title, and fisher and deckhand do the mending. In years 251 to 300: torn nets 52 % done well, 7 % badly, 22 % by themselves, 18 % not. New nets 73 % well, 14 % badly, 8 % not, mostly too dear.

For the job itself in late years, a stand-in copy (with plumber only) also held "fish packer": 106 people, busy 28 %, torn nets 91 % well, 6 % badly, 2 % not.

To look at: *nobody does it in years 251 to 300:* right, see part 1.

Three lives:
- Gudrun Solberg had her own boats. Widowed at 52, she is a net maker at 55. At 64 she sees the tarred nets take fire in the loft, at 66 she cannot see the mesh by lamplight.
- Ciaran Keegan, a fisher widowed at 27, found some quiet over the knots. He drowned at 31.
- Leif Lindqvist, a net maker at 16 and later owner of the boats, was at 68 still kept going by the needle with a body fit for little else.

## 6. In the game
Dawn: the mender looks at what came back torn. Day: brown nets on poles, old men and widows talking. Spring: stink from the copper. Night: one lamp in the loft. When the dead walk: nets across lanes, snares, slings, and fish when the fields are lost.

## 7. What the rules cannot do yet
1. **Lost money.** `pay` only moves money between a person and the mender's business, and is refused in `undone`. A lost haul can only be felt. Needed: `"cost": days`.
2. **No net maker from year 200.** The Fishery has `fisher|deckhand|fish packer` in `trades.rs`. It needs a fourth word.
3. **Widows and the lamed.** `draw` knows only traits, not `lame`, `alone`, `woman` or `grief`. And the lame may give up any job, also one done sitting.
4. **Who pays.** Work for a business comes out of its leader's own savings, not the business. Mending 5 times a year would empty them, so it is `dues` and no money moves at all.
5. **The crew.** `mates` are all who work for the mender's business. So a skipper's gale drowns net makers, who work ashore. Nobody can name those who work for the client's business.
6. **`tie` in `undone`** is refused, also between client and `other`.
7. **`days`, `costs`, `alone` cannot change with the year** (netting made by machine).
8. **A business cannot burn**, and the fire fighter only knows house fires, so the loft fire asks nobody. Twine cannot be ordered: the spinner has only "yarn for the loom".
