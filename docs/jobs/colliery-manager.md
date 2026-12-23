# Colliery manager (pit captain)

## 1. The job
Leads one coal pit, from year 62, and weighs coal against lives. Early, a collier with a candle. Late, a trained manager with fans and meters. Without one, old colliers do it half as well. Where nobody comes, gas shuts the pit, water drowns it, a strike turns to fighting.

## 2. What turns up (a year, for each pit, seen to by its own captain first; all rates are guesses)
- **firedamp** 0.22, more in an old deep pit and a poor one, half in late years. About one case in ten is a blast, and the blast can bring the roof down (the miner's cave-in).
- The pit's daily hewing is the miner's `coal to hew`.
- **pumps failing** 0.16, more where wet and in old pits, half in late years.
- **strike at the pit** 0.045, double from year 125 to 160; twice after deaths in the last ten years, more in a poor pit and after a failed harvest. Bad bargains bring more.
- **year's coal to settle**, each autumn: how much, at what price. Done badly: strike, cave-in or gas.
- **workings to go over**, twice. Done badly: cave-in, gas or water.
- **inquest on the pit**, only after deaths: asked by this card, and by the miner, the hauler and the winder.

Explosions killed 0.66 of 1,000 British coal miners a year in 1870 and 0.07 in 1900 (Murray and Silvestre, seen only in a search summary). All accidents killed 0.6 to 0.8 in 1945-49 ([Hansard](https://api.parliament.uk/historic-hansard/written-answers/1950/may/22/miners-fatal-accidents)). The card aims at 1 to 3 of 1,000 pit workers early and 0.2 late. A guess, and high late on purpose.

## 3. What it does to people
- **Pit workers**: death by blast or flood; a burn or a fall of roof, not both. Those who went down with the captain carry the dead up. Fear of the pit or of water, weeks without wages, a raise or a broken strike, bitterness against those who went back early. After a lost strike a few are not taken back for six years. A cut price can start the strike.
- **The families of the dead**, wherever they live: they do not forgive the manager.
- **The pit**: a blast, a flood and a lost strike stop it for days and cost it money.
- **The village**: hears the blast, is angry after the inquest.
- **The manager**: a name. After a death shame, bad nights and the inquest. Stones at the window, dust, sometimes death below. Now and then pride. Afraid of the pit, they give it up.

## 4. Threads
Asks for: miner/cave-in; fitter/pump to mend; engineer/engine that fails; doctor/burn, worn lungs, weak heart; banker/loan; lawyer/accused; police/brawl; mayor/feud; storekeeper/credit; woodcutter/firewood; teacher/hungry child; station engineer/blackout; innkeeper, barkeeper. Asked by the miner (firedamp, pumps, strike, inquest), the hauler (firedamp, strike, inquest), the winder (strike, inquest), the electrician (firedamp), the boilermaker (strike) and the founder (pumps).
"Bad air below" (ore mines) stays the mine captain's, cave-ins and miners' dust the miner's. A miner's flash of gas burns one man and asks for firedamp here; the blast with its dead is this card's.

## 5. Measured (`try_job.py` with the newest cards of all jobs, years 251 to 300, nothing to change, nothing to look at)
13 captains and managers, busy 32 %. A year: firedamp 2.8 (9 % badly), pumps 2.0 (15 %), strikes 1.8 (19 %), year's coal 13 (19 %), workings 26 (8 %). About 30 dead by this card in 300 years. At the end of one run the three large pits had 51, 25 and 11 miners to 8, 3 and 3 winders.
- Rolf Solberg's daughter Karin, 54, died in an explosion of firedamp in 198; he "never forgave Olaf Iversen for the morning the pit blew up".
- `134 Aideen Moran, 18: went hungry and was beaten back to work after the strike.`
- `296 Conall Ahern, 30: had the price for a tub of coal cut. Behind it: Eamon Moran, the year's coal and its price had to be settled.`

## 6. In the game (later)
Five o'clock: the captain tries the air while men wait at the shaft. Day: below, then the report book. Evening: men want to talk about the price. Night: the pump engine beats, and when it stops people wake. A bell at a wrong hour brings families to the pit head. When the dead walk, the manager knows the galleries, air doors and water: a shelter with one way in, or a place to seal and drown.

## 7. What the rules cannot do yet (most important first)
1. Follow the same people past a death: `so` with `who` throws afresh, so "those who went down" cannot be told from "those who stayed".
2. Count a pit's dead, or its years without one: a mark is only there or not.
3. Effects by season, such as a strike in winter leaving homes cold.
4. Pick `other` among the staff. Who went back early cannot be named.
