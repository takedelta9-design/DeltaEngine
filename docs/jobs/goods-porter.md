# Goods porter

## 1. The job
Carries what others own, on their back. Early: trunks, casks, bales. Late: bigger factory crates, until wheels take over after year 184. Most of the day is waiting at the Haulage gate. Without porters people drag their own trunks, crates stand in the wet and businesses lose takings.

## 2. What turns up
| work | how often (all guesses) |
|---|---|
| trunk to carry | 3.5 homes in 100 a year; more with money, in towns, by water |
| crate that slips | 35 goods businesses in 100 a year; more if big, by water, in hard frost, in industry (years 90 to 170) |
| household to move | most who move in |
| bride's chest | half of weddings, fewer after year 140 |
| goods carried off | a business went broke |
| chest of the dead | one death in five |

London had about 5,000 full-time porters in the 1700s ([Cornell](https://zythophile.co.uk/2007/11/02/the-forgotten-story-of-londons-porters)). UK docks had 115 fatal accidents in 1899 ([Lloyd's Register Foundation](https://heritage.lrfoundation.org.uk/publications/hindsight-reports/reducing-the-dangers-of-dock-work-in-the-uk-1899-1939-how-past)). I aimed at about 1 death in 1,000 porters a year; that rate is my guess. I found no injury rate.

## 3. What it does to people
A client gets a tie, a chest the neighbours watch, eased grief, or a smashed crate, a loss, linen in the mud. A bankrupt stands in the door while porters carry the beds out. A porter gets a bent back, a rupture, broken bones, rarely death. They are blamed for what is missing. A few take something, are marked for twenty years and searched first. A porter who drinks goes down under a load more often. The gate eases grief and makes friends, and also drink, fights and loose talk about what stands in a house. Pride: a crate held on one shoulder, a family that asks for them by name.

## 4. Threads
Asks: police officer, bonesetter, doctor, apothecary, cooper, joiner, carpenter, innkeeper, lawyer. No finished card asks for a porter. The constable is pointed at a porter only if they have taken before. Else he comes for the owner and looks for a thief; the owner now holds a grudge against the porter, so an innocent porter is often the one suspected.

## 5. Measured
This card with the plumber's: 5, 14, 44, 56 porters (years 1, 51, 101, 151 on), busy 33 %. A year in the last block: trunk 276, crate 884, household 33, bride's chest 31, carried off 6, dead 37; bent 2.4, load came down 0.5, blamed 3.0, light fingers 1.2, gate 5.0. 0.1 to 0.2 die. The block is years 151 to 200 but the job ends in 184, so while it lasts counts are about half as high again. Nothing to change or look at. With the 40 finished cards and stable hand, groom and carter: 57 porters, busy 30 %.

Three lives from the run of this card alone:
- Pavel Orlov: at 34 was on the other end of a crate when it went. At 41 was called a thief on a doorstep, and the same year asked for by name to carry a family's silver. At 44 let go of a crate worth more than a year's wages. At 46 died under a load on a ramp.
- Grainne Campbell: at 53 went down on the ramp with the whole load on top. At 64 was kept to dance at a wedding. At 65 went bent from years of carrying.
- Edward Sawyer: at 39 was found out with another's goods under the coat. At 45 was asked for by name to carry a family's silver.

## 6. In the game
Five o'clock: men and women at the gate with shoulder pads. Morning: casks into the inn, "mind your end". Noon: they sit on empty boxes and talk of who has what. Afternoon: a bride's chest goes up the street. Evening: the inn. When the dead walk they know every stair and back door and which house has stores, can carry the hurt, and can get something heavy against a door.

## 7. What the rules cannot do yet
1. `risk` and a work's `more` cannot read the worker, so a drinking porter drops no more crates. Wanted: `worker.mark/`, `worker.weary` there.
2. A marked porter is sent for like anybody; only `name` counts. Wanted: a mark that makes a worker less sent for.
3. `need` cannot say who is suspected. A thing missing from a trunk cannot name the porter, and the police card takes `other` as the thief, proven or not. Wanted: `"with": "worker"`.
4. Nothing can be taken from a purse, and `pay` moves money only from the Haulage. A theft costs the owner nothing; a day without a load costs the porter nothing.
5. A crew is whoever is free. Wanted: the two who always carry together.
6. A trunk has no second place, so nothing can be lost on the road.
7. No `when` for "this job ends". I used the year for porters who see their work go.
