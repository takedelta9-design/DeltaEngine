# Miner (miner, collier)

**1. The job.** Miners dig ore and coal below ground, early with picks and powder, late with machines, lamps and steel props. Without them the works wait for ore, homes go short of coal, and nobody digs a buried man out.

**2. What turns up.** All rates are guesses.

| work | how often | why |
|---|---|---|
| ore for the works | 1 a year each place, up to 3 in the few steep ones | 12 days for three |
| coal for the winter | from year 62, 1 home in 6, fewer late and where warm or wooded | the winter's coal that can go wrong |
| cave-in | only when something causes it, 3 days to get there | roof fall, water, gas, another job |
| ground giving way | after roof falls and floods, to neighbours | old workings under houses |

Dangers: roof fall, black dust, firedamp (from year 62, with the coal pits), a shot that hung fire, water from old workings. Skill protects. Tired and bold men are caught by falls, hot heads go back to a shot too soon. Dust grows with years at it and is worst when machine drills come (about year 200). From memory, not checked: British coal pits killed about 4 in 1,000 a year around 1850 and 1.3 around 1900, mostly by falls; flooded workings were a small share, fired gas a large one.

**3. What it does to people.** The buried man and the one who dug him out are friends for life. Families wait at the pithead. A rescuer is proud, or ashamed if it went wrong, or dies under a second fall. Whoever was buried, or coughs up black dust, may fear the mine from then on; a strong fear makes him give up the pit, and fear makes his own people less likely to go down. Dust lames. Stone in the tubs is docked from the pay. A home without coal gets ill.

**4. Threads.** Asks: doctor (bone, burn, wound, lungs, fever), bonesetter before year 90, mine captain (gallery, bad air, men who will not go down), colliery manager (gas, pumps, strike), ore washer, smith's mate, innkeeper, mason, carpenter, fire fighter. Others can ask for ore, coal and cave-in.

**5. Measured** (years 251 to 300): 82 miners, busy 17 % (the tool counts one of a crew of three, so it is far more). A year: ore 212 (19 % not done), coal 286 (10 % not), cave-ins 1.4 (9 % nobody came), sunken houses 2.3, roof falls 1.4, dust 0.5, late shots 0.2, floods 0.2. Over 300 years (my own build, which prints each decade): 3 miners until year 50, about 20 in year 90, 75 to 95 from year 200; 366 roof falls, 371 cave-ins, 54 where nobody came; 56 deaths in 13,900 miner-years, 4.0 in 1,000 (5.8 in years 101 to 200, 3.0 in 201 to 300). Late that is far above real mines, so a small trade still meets it. One run is one throw of the dice: other tries of nearly the same card gave 49 to 87 deaths. The try of this version says one thing is wrong, `buildings in water: 1`, which is the layout of the towns and not this card (see 7).

- `126 Jan Morozov, 57: dug Daniel Morozov out alive. Behind it: Daniel Morozov, lay buried below ground; and behind that: was caught by a fall of rock.`
- `217 Alma Ricci, 65: lay awake hearing Pedro Cordero fight for breath. Behind it: Pedro Cordero, coughed up black dust.`
- `198 Asger Bjork, 18: under a second fall, digging for a mate. Behind it: Britta Ryan, lay buried below ground; and behind that: was caught by a fall of rock.`

**6. In the game.** 5: lamps move to the pit in the dark. 6: the shift goes down. By day: the winding wheel, muffled shots, tubs weighed and argued over. 18: black faces come up, to wash or to the inn. After a fall: a silent crowd at the pithead, tapping on pipes. When the dead walk, miners know tunnels, props, powder and where coal is. A dark gallery is a shelter or a trap.

**7. What the rules cannot do yet.**
- **Two bugs first, both in `lives.rs`, both hit this card and others.** (a) A death from a card can be dated before a birth or a loss already written for later that year; then the world "does not fit together". Fix: in `Do::Kill`, date the death after the latest memory too. (b) The program stops (`index out of bounds` in `roles`) when somebody who had a card and now leads a business gives up the work out of fear or lameness: the heir's new time there has no place in `role` yet. Fix: resize `role` at the top of `roles`. With both fixed in a private copy, the runs that failed or stopped on these went through. Without them a try of this card passes only by luck.
- The town layout can put a building in water. That is not about lives, but the try reports it too.
- `p` is thrown once for all an effect reaches. "Mates drown, p 0.02" is a 2 % chance that six drown together, not one in fifty each. The guide should say so.
- Urgency. A rescue queues behind coal orders, and only miners and quarrymen dig, not the whole street. The man under the rock can be counted into his own rescue crew.
- Aiming at a mine. No fact says "a mine is here" or what a business makes. So ore goes to places, and ore miners bring coal.
- `near` is for the whole card. A quarryman should help dig, not sell coal.
- An effect cannot ask who is reached or who died. A small child can be the one whose house sinks.
- A disaster takes six mates at most, not a whole shift.
