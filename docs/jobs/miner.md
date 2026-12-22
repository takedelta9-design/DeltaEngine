# Miner (miner, collier)

**1. The job.** Miners dig ore and coal below ground. Early it is pick, candle, timber prop and powder, paid by what the pitch gives. Late it is drills, lamps and steel. Without them works wait for ore, homes miss their coal, and whoever lies buried waits for somebody who only half knows how. Not mine: the hurt (bonesetter, from year 90 the doctor), leading (captain, manager), tubs (hauler), the rope (hoist operator), drills (machine operator), rock above ground (quarry). Firewood is the woodcutter's, so coal is mostly for places short of wood.

**2. What turns up.** All rates are guesses.

| work | how often | why |
|---|---|---|
| ore for the works | from year 6, 6 a year in each place with a mine, up to 9 later | a big load: 20 days for four |
| coal for the winter | from year 62, 1 home in 6, up to 1 in 4; fewer late, warm or wooded | slate, short coal, a cold house |
| cave-in | only when asked for; urgent; quarrymen and digger drivers help | a man under the rock |
| ground giving way | homes in mining places, 1 in 400 a year at most; more after falls and floods | old workings |

Dangers, a year for each miner before the factors: roof fall 3 %, late shot 0.6 %, black dust 0.4 %, firedamp 0.2 % (from year 62), old water 0.15 %. Falls find the unskilled, the bold, the grieving and the poor, who leave a prop out for one more tub. Dust grows with years at it and is worst when the drills come. British pits lost 2.75 in 1,000 below ground a year in 1871 and 1.34 in 1900, almost half to falls (web search summary, page not opened). The card is set above that in the old days and below it at the end.

**3. What it does to people.** Families wait at the pithead. The man dug out and the one who dug him out are tied for life. A digger can die under a second fall, or is ashamed to be too late. Families blame the slow digger; mates say the roof was known to be bad. A rich pitch pays, a poor one sends a man to the shop for credit. Some hear knocking in the old workings. Fear of the pit keeps men and their children out. Before year 90 dust and burns lay a man up without a doctor, and the dust kills here; later the doctor's card does. Coalless homes get fevers.

**4. Threads.** It asks: bonesetter, healer, doctor, apothecary (the hurt and the ill), mine captain (bad air, new gallery, men who will not go down), colliery manager (gas, pumps, strike), ore washer, smith's mate, storekeeper, innkeeper, mason, carpenter, mayor, lawyer, fire fighter. The explosion's dead are counted here: the manager's `firedamp` should not kill them again. Captain and manager can ask `miner/cave-in`, with `who` set to the man buried.

**5. Measured** (`try_job.py`, years 251 to 300, nothing to change, nothing to look at): 126 miners, busy 47 %. A year: ore 203 (10 % not done), coal 216 (8 % not), cave-ins 1.4 (6 % nobody came), sunken houses 6.6, roof falls 1.3, dust 1.0, late shots 0.3, floods 0.2. Over 300 years: about 435 falls, 450 cave-ins and 42 deaths from this card in 20,700 miner-years; 7 in 1,000 a year before year 100, 4 up to 200, 0.6 after. Each run is one throw of the dice: tries of nearly this card gave 121 to 146 miners and 42 to 60 deaths. With the ten other cards written so far: 116 miners, busy 41 %, ore 17 % not done.

- `188 Emilia Aguilar, 41: dug Luca Pinto out alive. Behind it: Luca Pinto, lay buried below ground; and behind that: was caught by a fall of rock.`
- `132 Jana Thorsen, 13: the day the pit blew up. Behind it: Donal Rennie, gas took fire at the face.`
- With the other cards: `122 Niall Farrell, 45: what happened to Roisin Walsh. Behind it: lost her; of a leg taken off on the kitchen table; broke a bone; lay buried below ground; Declan Breen, gas took fire at the face.`

**6. In the game.** 5: lamps go to the pit in the dark. 6: the shift goes down. By day the winding wheel turns, shots thud, tubs are weighed and argued over. 18: black faces come up, to the tin bath or the inn. After a fall the street stands silent at the pithead and someone taps on a pipe. When the dead walk, miners know tunnels, props, powder and where coal lies. A gallery is a shelter or a trap.

**7. What the rules cannot do yet.**
- A killed worker loses the job at once, so `mates` and `boss` after his `kill` reach nobody. They stand before it here, against the guide's advice. So "the captain's shame, only if he died" cannot be said.
- No fact names the kind of business. Gas fires among ore miners too, and their strikes go to the colliery manager.
- Each effect is thrown by itself. The rich lode's money and the memory of it rarely meet.
- A home does not burn coal or wood. It can wait for both in one winter.
- A disaster takes six mates at most, not a shift.
- No money from mate to widow, so no whip-round.
- Only roster works can be asked. The mason's `leaning wall` would fit a sunk house better than `damp wall`.
