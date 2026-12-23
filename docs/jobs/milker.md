# Milker

## 1. The job
The milker milks the herd before light, every day, and sees that the milk is good. Early: a stool, a pail, cheese in summer. Late: a machine and a cold tank. Without a milker udders go hot, cows are lost, and nobody smells the bad can before the street drinks it.

## 2. What turns up
- **morning milk**: each herd, one case a season, 75 days of work. A sloppy one leaves a hot udder or bad milk.
- **sour milk**: a place with a herd, in summer, 0.2 a year, more where warm and large, a quarter of that after year 260. Also from a bad morning, a hot udder, a milker's fever, watered milk or a sick milking.
- **hot udder** (added): 0.5 a year each herd, more where wet and in big herds.
- **milking with sickness in the byre** (added): each time somebody who works at a herd falls ill with what is going round. Another does their milking, or they milk sick, and the can may turn.
- **cheese for the winter** (added): until year 200, when dairies take it. So it is 0 at the end, on purpose.
- **milking machine** (added): from year 205, once for each herd, sooner where it can pay or the house has power.

Old papers say a hand milker did 8 to 10 cows an hour. English raw milk outbreaks of the 1930s made 1,600 ill (Chelmsford) and over 700 (Bournemouth). All rates of works are guesses.

## 3. What it does to people
The helped get milk and a neighbour at the gate. The others get bellowing cows, a lost cow or a sick street, children most. A lost cow, a poured tank and a machine cost the herd's till. Who is ill from the milk goes to the healer or doctor, or lies it out, never both.
The milker is kicked (a broken bone or a few days), crushed (less once there is a machine), loses the strength of the hands (much less with a machine), catches a cow fever (brucellosis, almost gone by year 285) and carries it to the pail, is caught watering the milk, never sleeps past four, misses feasts, grieves for a cow, gets the cow pox once, and one who lives alone may make a friend of somebody who stops at the gate. The rates are guesses.

## 4. Threads
Asks: healer/fever to watch and doctor/high fever (bad milk, cow fever; they decide who dies), bonesetter/bone to set and doctor/broken bone, apothecary/ointment (hands, from year 48), mayor/feud in the town, laboratory assistant/sample to test (from year 165), fitter/pump to mend. The herdsman asks for sour milk. Cattle plague stays with the herder, calving with the herdsman.

## 5. Measured
`try_job.py`: nothing that has to be changed; 50,178 people at the end. Milkers by fifty years: 52, 134, 263, 450, 590, 527. Busy 68 %. Its "to look at" lines are meant: cheese ends in year 200, and each herd gets one machine, most before year 250.
Years 251 to 300, a year: morning milk 1276 (95 % well). Sour milk 30 (13 % badly, 26 hurt); 67 a year in years 151 to 200. Hot udder 237. Sick milkings 13 (63 in years 201 to 250). Kicked 14, hands 5, cow fever 2.5, crushed 1 (0.04 dead).
With all finished cards: 532 milkers, busy 66 %, sour milk 40. No herd worker fell ill in the last fifty years there, so there were no sick milkings (80 a year in years 201 to 250).
- Rory Maguire, 18, year 112: did two people's milking while Ciaran Clancy lay sick.
- Niamh Keegan, 80, year 208: had been paying Fergus Ahern for water. Behind it: Fergus Ahern was caught putting water in the milk.
- Inga Lind, 60, year 240: the morning the milk made the street sick. Behind it: Linnea Blackwood, the milk had turned; behind that: Arvid Moe, a cow had a hot udder.

## 6. In the game
4 h: a lantern in the byre, milk ringing in a pail. 6 h: cans at the gate, people with jugs. 8 h: pails scalded at the pump. Noon in summer: the churn, cheese in cloths. 16 h: cows called in. Once the dead walk, milk is food without a harvest, and unmilked cows bellow and draw the dead.

## 7. What the rules cannot do yet
1. A card cannot start a sickness. Bad milk should start typhoid or sore throat that spreads and takes babies: an effect `"ill": "<sickness>"`.
2. Nothing protects from a sickness, as cow pox did: the sickness rules read no mark.
3. No fact says the worker is ill today (`worker.ill`). A card can only start work when somebody falls ill, not know who is ill later.
4. `days` cannot change with a mark: a machine does not make milking quicker.
5. No cattle: a lost cow is money, and nothing on the map is gone.
