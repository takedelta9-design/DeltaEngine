# Herdsman (herdsman, farm worker at Stock farm)

## 1. The job
The herder carries the year's risk. The herdsman has the beasts every day. Early he walks them on open commons with a stick; late he has electric fences and a
slurry pit. Without him cattle stand in the neighbour's crop, calves die in the night, the byre goes foul and a loose bull has the street.

## 2. What turns up (a year, for each stock business)
| work | how often | what bad work or no work brings |
|---|---|---|
| cattle to see to | 4, one case a season | sour milk, cattle plague, thin beasts, money lost |
| stray cattle | 3 early, 1.2 late; more in woods | quarrels, damages paid, or else a wreck on the road; a beast gone |
| calving at night | 2.3, in winter; more in hard frost | cow and calf lost, the calf that died in their hands, the evil eye |
| broken fence | 1.2, half late; more in rain and gales | the cattle get out, days or weeks later |
| bull loose | 0.08, a third late; 4 times where a bad bull was bought | people gored, fear, a court case |
| herd in the flood | 0.011, much more on wet river land and in stormy years | drowned beasts, a drowned herdsman |

A lost beast costs the herd's till. A bull that has killed is put down, one that ran somebody down sometimes; for some years that farm has no loose bull.
About 4 in 100 cows and 12 in 100 first calvers need help (US beef, NAHMS 2009, Mississippi State Extension). **All rates and days are guesses**, set so
that there is about one herdsman to a herd.

## 3. What it does to people
- **Helped:** ties grow; whoever is good is sent for first.
- **Not helped:** a neighbour finds cattle in the crop and thinks less of the herder; somebody is looked at hard over a missing cow; a bull kills a passer-by.
- **The herdsman:** pride in a calf pulled alive, a bull walked home, a herd out of the flood. Shame at the calf that died in their hands. Broken nights.
- **Dangers:** the bull, kicks (a broken bone or a few days in bed, never both), cattle fever (brucellosis, almost gone by year 280), worn hips, slurry gas (from 255; it can take the mate who goes in after).
- **The owner:** has the bull shot that killed somebody.

In Britain cattle killed 56 farm workers in 15 years (HSE, seen only in a press summary). US dairy farmers reported about 17 injuries per 100 a year (an older
study); the card gives about 15. Its deaths are far above today's British rate, as most of the 300 years are rougher than today.

## 4. Threads
- **Asks:** healer and bonesetter before 90, doctor from 90; healer (evil eye); milker; herder (cattle plague); smith (gate); police (theft, somebody
  missing); mayor (feud); lawyer (from 170); carter (to 200), then mechanic and fire fighter (a cow on the road); itself (a bad fence lets cattle out).
- **Asked:** herder, smith and watchman for stray cattle.
- **The herder's bull:** a badly chosen one makes the two bull troubles likelier.

## 5. Measured (years 251 to 300)
- `try_job.py`: 331 herdsmen, busy 35 % of their days, 50,702 people at the end, nothing to be changed. With all finished cards: 251, busy 43 %.
- A year: cattle to see to 1245 (95 % well, 5 % badly), calving 807, stray 489, fence 266, flood 29, bull loose 8.
- A year: kicked 13 (4 of 100), worn hips 7, bull 1.5, cattle fever 0.9 (about 4 in years 151 to 250), slurry 0.2.
- Deaths from this card: 0.1 to 0.2 a year.

Three printed lives:
- Sigurd Dahl, 63, year 115: had the bull shot that had killed a neighbour. Behind it: the bull got loose.
- Violet Wright, 66, year 158: drove the herd out of the flood by night. Behind it: the water came over the low pasture.
- Aidan Solberg, 85, year 258: found another's cattle standing in the crop. Behind it: Ylva Hayward, the cattle got out; behind that: a fence was down.

## 6. In the game (nothing of this is built)
Before five a lantern in the byre; at seven calls and hooves down the lane; all day posts being driven, late the tick of an electric fence; in winter one window
lit all night. When the dead walk he knows the fords, can drive a herd across a road and hears first that the beasts are uneasy. A bellowing byre draws them.

## 7. What the rules cannot do yet
1. **No beasts.** A herd is money in a till. Nothing on the map is lost, drowned or put down.
2. **No cow at home.** Every work needs a stock business, so families with one cow are not there.
3. **`other` is anybody of the place,** not the owner of the next field or the driver on the road.
4. **No named animal.** A bad bull is only a mark on the farm.
5. **`risk` takes no `more`,** `days` do not change with the year, and the roster has no vet for hard calvings.
