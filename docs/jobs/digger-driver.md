# Digger driver

## 1. The job
From year 210, at the quarries. One person and a machine do the work of fifty with spades, at the quarry and hired out. Nobody knows all that lies in the ground.
Without the job pipes still split and graves are still needed. A labourer or farm hand digs by hand, half as well, or nobody does.

## 2. What turns up
All rates are guesses. A year in the whole land, years 251 to 300:

| work | how often | a year |
|---|---|---|
| pit to dig | 7 homes in 1000 (cellar, tank, pond), more if new or well off; others ask | 256 |
| buried pipe | 35 homes in 10,000, more if old, worn or after a hard frost | 121 |
| ground to strip (new) | 3 at each quarry | 126 |
| trench through the town (new) | drains and mains, mostly big places; the place pays | 39 |
| grave to dig (new) | 35 deaths in 100 | 155 |

About 1 pit in 40 hits a pipe, cable or old drain. In Britain it is 1 in 65 (industry estimate of 60,000 strikes in 4 million holes, NUAR; a search summary, page not opened).
Dangers: the bucket swings into somebody, the machine goes over, a shaken back, deafness (until year 270), old poison in the ground.

## 3. What it does to people
- **Helped:** a month of evenings saved, clean water, a child lifted into the seat, now and then a crock of coins.
- **Harmed:** a broken water pipe, gas, a cracked wall, a trench over the line, a sunk street, one grave dug into the next.
- **The driver:** pride in a light hand (a hen's egg in the bucket). Skulls, the flash of a cable, a mate under a fallen side. Somebody who walked in under the bucket: shame, court, talk.
- **Early:** people watch one machine dig in a morning what a gang with spades dug in a week.
- Who pockets old coins depends on how poor and how hard they are. Whoever goes deaf beside the engine carries the same mark as at the mine, and does not go deaf twice.

## 4. Threads
- **Asks:** plumber, electrician, technician, fire fighter, mason, doctor, lawyer, mayor, street keeper, quarryman, quarry master, mechanic, laboratory assistant.
- **Asked by:** none of the 41 finished cards asks `pit to dig` or `buried pipe` yet. `miner` and `ploughman` call a digger driver when their own are missing. Foundations stay the labourer's.

## 5. Measured
`try_job.py`: "nothing that has to be changed", nothing to look at. 45 drivers, busy 58 %, about 700 cases a year, 0.06 dead a year. 20 % of split pipes are not dug up, as no job that could help has a card there.
Beside the finished cards and the other three of this group: 38 drivers, busy 69 %, about 640 cases, 0.04 dead a year late and 0.12 before year 250, none of the work left undone. In the tries that is 5 to 8 dead in a century. In life it would be about 1 (a US hazard alert: over 100 a year on building sites, all heavy machines; a search summary). Higher so that it happens at all.

Lives it printed, beside the other cards:
- Mary Cooper, digger driver at a brickworks from 214, 218: "laid somebody out by swinging without a look behind." Cecilia Reed: "Mary Cooper swung the bucket into them without looking."
- Simon Vlcek, 227: "went over the edge of a bank with the digger." 231: "lifted a skull out of the ground with the bucket."
- Anders Skov, 30, 211: "watched a machine dig in a morning what a gang with spades dug in a week. Behind it: Mats Engdahl, had a pit that needed digging."

## 6. In the game (nothing built)
7: the engine coughs at the quarry. Morning: the arm swings, a brown heap grows, somebody with a spade stands in the hole. Noon: the driver eats alone in the cab. Evening: the bucket rests on the ground; boards lie over the trench. A grave is dug at first light.
Once the dead walk: a ditch round a village in a day, a road cut, a pit for the bodies. The noise draws them and fuel runs out. The driver knows where the old pipes, wells and hollows are.

## 7. What the rules cannot do yet
1. Nothing lies in the ground. A street cannot hold a pipe, cable or grave that is struck later. Strikes are thrown blind, and gas can be smelt in a house that has none.
2. No effect takes work away: the fifty are only angry, not idle.
3. `done` cannot tell "did it themselves" from "somebody came". `worker.skill` above 0 does it, but leaves out a driver's first year.
4. Found money cannot go into a purse; `pay` takes it from the driver's business.
5. Nothing can be asked about `other`: a child's grave is dug like any other.
6. Only `need` can come `after` a while: no wall that cracks next winter.
