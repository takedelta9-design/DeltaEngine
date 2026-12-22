# Roofer (thatcher, roofer)

## 1. The job
Early: a thatcher with a ladder, straw and hazel pegs. Late: slate, tile, sheets and hot pitch. Without one, beams rot, families sleep damp and a house stripped by a gale stays open all winter. The work itself kills.

## 2. What turns up
Numbers are guesses unless a source is named.
- **leaking roof**: about 6 homes in 100 a year; worn, old and rainy more.
- **roof for a new house**: half of the new homes. Lower it if the master builder's card asks too.
- **storm took the roof**: autumn, 4 homes in 1000; coast, hills and worn roofs more.
- **roof worn through**: 1 home in 100. Thatch lasts 15 to 40 years ([Jensten](https://jensteninsurance.co.uk/how-long-does-a-thatched-roof-last/)), slate far longer. Costs 60 days' pay besides the work.
- **thatch caught fire**: years 1 to 170, a spark from the chimney, 1 to 4 a year. A new roof badly thatched can lead to it.
- **roof of the hall**: the place pays; 15 a year in the land.

## 3. What it does to people
- **Helped:** a dry house. A bad roof is remembered: anger, lost savings, the roofer's good name.
- **Not helped:** pots under the drips, bad chests, sailcloth all winter, fear of storm or fire.
- **The roofer:** falls (4 in 100 a year early, 2 late), which mates, family and master carry too. Dust of old thatch, later of sawn roof sheets. Pitch burns. Shoulders that give out. Pride in a roof people stop to look at.

## 4. Threads
It asks the bonesetter, healer, doctor, mason, carpenter, joiner, electrician, metalworker and fire fighter. Others ask for its three roster works.

## 5. Measured
Years 251 to 300: 206 roofers, busy 21 %. A year: 1068 leaks, 341 new roofs, 80 storm roofs, 179 worn roofs, 15 halls; 6 to 11 % go badly. Falls 4.0, 0.14 dead: 70 per 100,000, against 49 to 58 for US roofers today (BLS figures [quoted here](https://datahub.io/core/fatal-work-injury-rates-by-occupation), not checked at the source). Sheet dust 1.7 ill, 0.12 dead. Pitch 1.7, shoulders 5.7. Roofers by half century: 12, 29, 72, 145, 177, 206 (printed by a changed copy of the program).

- **Paloma Rios** runs her own builders. She falls from a roof at 47. At 51 she is ashamed: she "kept a rotten ladder that should have gone on the fire". Later she roofs the hall.
- **Clara Parker** falls from a roof, is blown off another in a gale a year later, and roofs the hall the year after that.
- **Johanna Marek**, 84: "years of savings on a roof by Mary Conti that leaked".

`try_job.py`: **to be changed, 6 things remembered by the dead**. All follow deaths of this card (part 7). With that fixed in a scratch copy: "nothing that has to be changed". "thatch caught fire: 0 a year" late is right: thatch is gone.

## 6. In the game
Morning: ladders against walls, straw or slates by the door, a mate feeding bundles up. Noon: tapping and shouting on the ridge; in late summers, tar smoke. After a gale: covers held down with stones. Once the dead walk: a tight roof keeps food dry; a roofer can watch from a ridge and cross a street by the roofs.

## 7. What the rules cannot do yet
1. **Bug:** after a `kill`, the dead keep memories of later days. Fix at the end of `lives()`: drop every memory dated after `died`.
2. **Bug, crashes the program:** `lives.rs:496`, index out of bounds. A master who gives up from fear or lameness in `hearts()` gets an heir after `role` was sized. Fix: size `role` again before `roles()`. Some versions of this card hit it; this one does not, by chance.
3. One storm cannot strip many roofs at once.
4. Homes have no thatch or slate; only the year tells.
5. Straw from the harvest, and frost stopping work, cannot be said.
6. Effects are thrown one by one: no "he died, so the master is ashamed", no fall at the client's house.
7. A bad roof is mended by whoever is sent, not by who laid it.
8. A falling slate cannot hit one passer-by; `street` is six.
9. Dust cannot kill somebody who has left the trade. A lung death leaves kin fearing heights.
