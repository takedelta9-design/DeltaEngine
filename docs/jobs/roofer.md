# Roofer (thatcher, roofer)

## 1. The job
Early: a thatcher with a ladder, straw and hazel pegs. Late: slate, tile, sheets and hot pitch. Without one, families sleep damp, a house stripped by a gale stays open all winter, and nobody falls. The work itself kills.

## 2. What turns up
Numbers are guesses unless a source is named.
- **leaking roof**: about 7 homes in 100 a year; worn, old and rainy more.
- **gale over the roofs**: each place about once in 40 years, the coast twice as often. It strips 1 roof in 10 and breaks 1 in 12 open. After the [Great Storm of 1703](https://www.british-history.ac.uk/node/39347) tiles cost six times as much (read in a search excerpt only).
- **storm took the roof**: mostly from the gale. Alone, in winter, about 1 home in 1000.
- **roof for a new house**: 1 new home in 5, for those built without a master builder. Set it to 0 if the master builder asks for every house.
- **roof worn through**: 1 home in 100. Thatch lasts 15 to 40 years ([Jensten](https://jensteninsurance.co.uk/how-long-does-a-thatched-roof-last/)).
- **roof of the hall**: the place pays.

A roof on fire is not the roofer's: a bad job asks the watchman (until 130) or the fire fighter.

## 3. What it does to people
- **Helped:** a dry house. A good job leaves thanks and a good name.
- **Badly helped:** anger, lost savings. Water off a new roof runs into the neighbour's wall; loose tiles land in their yard. That starts quarrels.
- **Not helped:** pots under the drips, damp beds, a winter under sailcloth, fever, fear of storms.
- **The roofer:** falls, likelier in rain and frost, with grief, a bold nature, little skill, age, and a master short of money for a scaffold. Blown off in a gale. Dust of old thatch, later of sawn roof sheets. Hot pitch. Shoulders that give out. The hurt go to the bonesetter or doctor, who decide how long they lie.

## 4. Threads
It asks the bonesetter, healer, doctor, apothecary (the roofer's hurts), mason, carpenter, joiner, electrician, metalworker (the house), brewer (beer when a new roof is on), mayor (a feud), lawyer (a master accused), watchman and fire fighter. Others ask for its three roster works.

## 5. Measured
`try_job.py`: nothing that has to be changed. Years 251 to 300: 188 roofers, busy 28 %. A year: 1211 leaks (10 % badly), 106 new roofs, 82 storm roofs (21 % never mended), 7 gales, 194 worn roofs, 15 halls. Falls 4.0, 0.16 dead with those blown off: 85 per 100,000, against 49 to 59 for US roofers today ([BLS figures](https://datahub.io/core/fatal-work-injury-rates-by-occupation), read in search excerpts). Before year 200 it is 200 to 400 (few deaths, so it swings). Sheet dust 1.5, pitch 1.7, shoulders 3.8. One roofer to 96 homes.

- **Liv Thorsen**, a mason, takes over the builders at 29. She falls, sees Tove Berg fall, roofs the hall, lays a new roof that lets the water in, rests worn shoulders, and dies in a fall at 50.
- **Santiago Clancy**'s son Gaspar, 23, is blown off a roof in the gale of 251, mending a roof it had stripped.
- **Hamish Pinto** loses his son Duncan, 21, to a fall. Two years later his own business goes under.

Tried once with the doctor's card too: a gale takes a roof, somebody breaks a bone, the doctor sets it crooked.

## 6. In the game
Morning: ladders against walls, straw or slates by the door, a mate feeding bundles up. Noon: tapping and shouting on the ridge; in late summers, tar smoke. After a gale: tiles in the street, covers held down with stones, roofers at work till dark. Once the dead walk: a tight roof keeps food dry; a roofer can watch from a ridge and cross a street by the roofs.

## 7. What the rules cannot do yet
1. **After a `kill`, `boss` and `mates` reach nobody.** `die` takes the worker's job away and `reached` looks for them through it. So the master's shame `case.dead` and the lawyer never happen. Fix: in `comes_of`, note the worker's business before the effects. Until then the mates stand above the `kill` in the card.
2. A case of a place has no home: `home.` is empty, so a gale takes new and worn roofs alike.
3. A gale is not one event that many cards answer (roofs, lines, trees). It is a work somebody is sent to, and is told under that roofer's name.
4. Nobody dies of a disease that comes years later. Sheet dust goes to the doctor as an ordinary cough, and cannot reach who has left the trade.
5. A danger reads `person.weary` at new year, so tired roofers after a gale do not fall more often.
6. A bad roof is not sent back to who laid it.
7. Homes have no thatch or slate; only the year tells. Straw from the harvest and frost cannot be said.
8. A home cannot be told it has its new roof already.
9. No work in the roster for rotten roof timbers.
