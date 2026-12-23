# Colliery manager (pit captain)

## 1. The job
Leads one coal pit, from year 62, and weighs coal against lives. Early, a collier with a candle. Late, a trained manager with fans and meters. Without one, old colliers do it half as well. Where nobody comes, gas shuts the pit, water drowns it, a strike turns to fighting.

## 2. What turns up (a year, for each pit, seen to by its own captain first; all rates are guesses)
- **firedamp** 0.22, more in an old deep pit and a poor one, half in late years. About one case in ten is a blast, and the blast can bring the roof down (the miner's cave-in).
- **pumps failing** 0.16, more where wet and in old pits, half in late years.
- **strike at the pit** 0.045, double from year 125 to 160; twice after deaths in the last ten years, more in a poor pit and after a failed harvest. Bad bargains bring more.
- **year's coal to settle**, each autumn: how much, at what price. Done badly: strike, cave-in or gas.
- **workings to go over**, twice. Done badly: cave-in, gas or water.
- **inquest on the pit**, only after deaths.

Explosions killed 0.66 of 1,000 British coal miners a year in 1870 and 0.07 in 1900 (Murray and Silvestre, seen only in a search summary). All accidents killed 0.6 to 0.8 in 1945-49 ([Hansard](https://api.parliament.uk/historic-hansard/written-answers/1950/may/22/miners-fatal-accidents)). The card aims at 1 to 3 of 1,000 pit workers early and 0.2 late. A guess, and high late on purpose.

## 3. What it does to people
- **Pit workers**: death by blast or flood; a burn or a fall of roof, not both. Those who went down with the captain carry the dead up. Fear of the pit or of water, weeks without wages, a raise or a broken strike, bitterness against those who went back early. A fair settlement eases old anger. A cut price can start the strike.
- **The pit**: a blast, a flood and a lost strike cost it money, and a poor pit can go broke.
- **The village**: hears the blast, goes short, is angry after the inquest.
- **The manager**: a name. After a death shame, bad nights and the inquest. Stones at the window, dust, sometimes death below. Now and then pride. Afraid of the pit, they give it up.

## 4. Threads
Asks for: miner/cave-in; fitter/pump to mend; engineer/engine that fails; doctor/burn, worn lungs, weak heart; banker/loan; lawyer/accused; police/brawl; mayor/feud; storekeeper/credit; woodcutter/firewood; teacher/hungry child; station engineer/blackout; innkeeper, barkeeper. Asked by the miner (firedamp, pumps, strike) and the electrician (firedamp).
"Bad air below" (ore mines) stays the mine captain's, cave-ins and miners' dust the miner's. A miner's flash of gas burns one man and asks for firedamp here; the blast with its dead is this card's.

## 5. Measured (`try_job.py`, years 251 to 300, nothing to change, nothing to look at)
12 people, busy 34 %. A year: firedamp 2.7 (7 % badly), pumps 1.6 (13 %), strike 1.5 (27 %), year's coal 12 (20 %), workings 23 (11 %). About 30 dead in 300 years. With all finished cards 19 people, about 30 dead. Numbers move from try to try (12 to 19).

Three lives (all finished cards):
- Dragan Morozov passed the pit as safe the morning it blew up, at 55. Mirko Gorski, 56, carried the dead up the shaft. At 63 Dragan dug a buried man out alive.
- Nils Wahl of Moranza was blamed by the inquest at 48. At 50 he had passed the pit as safe again when it blew up, and went back in after the blast.
- Lena Lind of Bjorkby, 16, fell out with those who went back before the rest, after a strike that began with the year's price.

## 6. In the game (later)
Five o'clock: the captain tries the air while men wait at the shaft. Day: below, then the report book. Evening: men want to talk about the price. Night: the pump engine beats, and when it stops people wake. A bell at a wrong hour brings families to the pit head. When the dead walk, the manager knows the galleries, air doors and water: a shelter with one way in, or a place to seal and drown.

## 7. What the rules cannot do yet (most important first)
1. Reach the whole staff. `mates` and `crew` are six at most.
2. Stop a business for some days. `till` takes the money, but nobody loses wages and no pit shuts for a week; no dismissed manager.
3. Reach the families of the dead, to tell them or to earn a widow's hatred.
4. Pick `other` among the staff. Who went back early cannot be named.
5. A pit's dead can be marked, not counted, and no `years without one`.
6. Effects by season, such as a strike in winter.
7. `so` with `who` throws afresh: the same people cannot be followed past a death.
