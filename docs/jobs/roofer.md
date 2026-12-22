# Roofer (thatcher, roofer)

## 1. The job
Early: a thatcher with a ladder, straw and hazel pegs. Late: slate, tile, sheets and hot pitch. Without one, beams rot, families sleep damp and a house stripped by a gale stays open all winter. The work itself kills.

## 2. What turns up
Numbers are guesses unless a source is named.
- **leaking roof**: about 6 homes in 100 a year; worn, old and rainy more.
- **roof for a new house**: half of the new homes. Lower it if the master builder's card asks too.
- **storm took the roof**: autumn, about 4 homes in 1000; coast, hills and worn roofs more. The hills of this land are low, so the factor runs from 0.02 to 0.12.
- **roof worn through**: 1 home in 100. Thatch lasts 15 to 40 years ([Jensten](https://jensteninsurance.co.uk/how-long-does-a-thatched-roof-last/)), slate far longer. Costs 60 days' pay besides the work.
- **thatch caught fire**: years 1 to 170, a spark from the chimney, under 4 a year. A new roof badly thatched can lead to it. The fire, the fire fighter and the danger to life are the same whether a roofer mends it well, badly or never.
- **roof of the hall**: the place pays; 15 a year in the land.

## 3. What it does to people
- **Helped:** a dry house. A bad roof is remembered: anger, lost savings, the roofer's good name. A good one is mostly not: now and then the first dry night under a new roof.
- **Not helped:** pots under the drips, bad chests, sailcloth all winter, fear of storm or fire.
- **The roofer:** falls (4 in 100 a year early, 2 late), which mates, family and master carry too. Gales that blow them off. Dust of old thatch, later of sawn roof sheets (only after some years at it, from about year 235). Pitch burns. Shoulders that give out after some years. Now and then pride in a roof people stop to look at.

## 4. Threads
It asks the bonesetter, healer, doctor, mason, carpenter, joiner, electrician, metalworker and fire fighter. Others ask for its three roster works.

A leak left or badly patched reaches the wiring (electrician). A badly laid late roof now and then starts a house fire (hot work; a guess). After a fall the doctor's broken bone lays the roofer up as well, so the days add up.

## 5. Measured
Years 251 to 300: 212 roofers, busy 22 %. A year: 1155 leaks, 350 new roofs, 79 storm roofs, 190 worn roofs, 15 halls; 6 to 11 % go badly. Falls 4.1, 0.16 dead: 75 per 100,000, against 49 to 58 for US roofers today (BLS figures [quoted here](https://datahub.io/core/fatal-work-injury-rates-by-occupation), not checked at the source). Early, 150 to 250 per 100,000 (printed by a changed copy of the program; few deaths, so it swings). Sheet dust 1.8 ill, 0.04 dead (the rate would give about 0.14; too few to be even). Pitch 1.8, shoulders 4.2. Roofers by half century: 11, 32, 79, 139, 175, 212.

- **Ben Yates** comes over the sea, opens his own builders at 40 and roofs as well. He falls at 43. At 53 he has to answer for a fall on one of their jobs, at 56 he rests worn shoulders, at 59 he dies in a fall.
- **Elsa Borg**, a teacher of 56, in one year: "the new roof by Karin Pokorny that leaked the first winter", a patch by Andrei Skov "that let the rain straight back in", a storm, and the roof Karin Pokorny nailed down that "lifted again in the next wind".
- **Pablo Munro**, at 55, hears his mate Ailbe Innes cough and remembers sawing the same sheets. A year later he sees Ailbe come off a roof. Then: "nobody had told them what was in those sheets". At 60 he is blown off a roof in a gale.

`try_job.py`: **to be changed, 5 things remembered by the dead**. All follow deaths (part 7). With that fixed in a scratch copy: "everything fits together". "thatch caught fire: 0 a year" late is right: thatch is gone.

## 6. In the game
Morning: ladders against walls, straw or slates by the door, a mate feeding bundles up. Noon: tapping and shouting on the ridge; in late summers, tar smoke. After a gale: covers held down with stones. Once the dead walk: a tight roof keeps food dry; a roofer can watch from a ridge and cross a street by the roofs.

## 7. What the rules cannot do yet
1. **Bug:** after a `kill`, the dead keep memories of later days. Fix at the end of `lives()`: drop every memory dated after `died`.
2. **Bug, crashes the program:** `lives.rs:496`, index out of bounds. A master who gives up from fear or lameness in `hearts()` gets an heir after `role` was sized. Fix: size `role` again before `roles()`. This card hits it or not by chance (a storm rate of 0.0032 does, 0.0031 does not).
3. One storm cannot strip many roofs at once.
4. Homes have no thatch or slate; only the year tells.
5. Straw from the harvest, and frost stopping work, cannot be said.
6. Effects are thrown one by one: no "he died, so the master is ashamed", no fall at the client's house.
7. A bad roof is mended by whoever is sent, not by who laid it.
8. A falling slate cannot hit one passer-by; `street` is six.
9. Dust cannot kill somebody who has left the trade. A lung death leaves kin fearing heights: a danger has no `of` of its own.
10. A home cannot be told it has its new roof already: about one new home in seven is sent two.
11. The roster has no work for rotten roof timbers; the carpenter's "frame of a house" is asked for instead.
