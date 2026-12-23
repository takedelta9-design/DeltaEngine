# Street keeper

## 1. The job
Sand on the ice, stones in the holes, gutters raked out, filth carted off. From year 130 the town hall pays for it. Before that, people manage alone, or a labourer or farm hand helps. The works
begin in year 1, because no other job has these troubles. Done well, nobody notices. Not done, bones break, carts tip over and cellars fill.

## 2. What turns up
| work | to whom | likelier | a year, years 251 to 300 |
|---|---|---|---|
| icy street (a spell of ice) | a place colder than 14 degrees | more people, hills | 84 |
| hole in the road | a place | people, rain, frost, traffic after 180 | 322 |
| blocked gutter | a home | rain, woods, a worn house | 181 |
| filth in the street (summer) | a place | people, heat; less once the horses go | 156 |
| lying in the frost (new) | a person | old, alone, grieving; no small children | 7 |

The keeper is out before everybody else, so they find who fell in the night.
Rates and days are guesses, set so that a keeper is busy about half the time. One number is looked up: around Umeå in Sweden 3.5 of 1000 people a year were hurt slipping on ice or snow, the old
most often ([study](https://pubmed.ncbi.nlm.nih.gov/9088360/)). The card sends 28 broken bones a year to the doctor, about 3 per 1000 people where it freezes (holes included).

## 3. What it does to people
- **Helped:** little is remembered. People get to know the keeper. Who is found in the frost does not forget who found them.
- **Not helped:** the old fall, and some die or dare not go out. Water stands in the cellar. Filth brings fevers. The old are shut in.
- **The keeper:** a ruined back, carts and cars, the heart over the shovel, hot tar, dust. Shouted at on doorsteps. An old neighbour dies on a corner left bare.

## 4. Threads
- **Asks for:** bonesetter/bone to set, healer/fever to watch (before 90); doctor/broken bone, high fever, weak heart, burn, worn lungs; delivery driver/snowed-in customer; carter/wreck on the road;
  mechanic/wreck to repair (from 198); mason/damp wall; plumber/blocked drain (from 150); storeroom hand/rats in the store (from 170); mayor/feud in the town; itself, when a patch breaks.
- **Help:** labourer and farm hand; for the frost a watchman or delivery driver.

## 5. Measured
229 street keepers, busy 45 % of their days. About 750 cases a year, 94 to 97 % done well. The card's own `kill` takes 0.24 lives a year. Of 100 keepers a year, 4.8 wreck their back, 1.9 are run
down, 1.5 cough from dust, 0.5 are burnt, 0.2 feel their heart. 0.08 keepers a year die under a wheel.
`try_job.py` says "to look at" once: the age range 16 to 10 changes nothing. It only counts grown-ups; the range keeps small children out of the frost.

**With and without**, a year, years 251 to 300, with stand-in cards for the jobs asked for (not in the repository). "Without": nobody holds the title.

| | with | without |
|---|---|---|
| broken bones | 28 | 151 |
| carts wrecked / cars to repair | 4 / 4 | 98 / 133 |
| damp walls / high fevers / snowed in | 1 / 6 / 1 | 26 / 49 / 15 |
| dead on the ice / of cold in the street | 0.04 / 0.08 | 0.72 / 0.62 |

Three lives it printed:
- Year 98, Shona Lynch, 78: "dared not go out alone while the ice lay, after a fall. Behind it: the streets froze."
- Year 210, Dervla Grant, 50: "found Leo Nash half frozen before daylight and got help."
- Year 232, Olga Sadov, 83: "Dimitri Marek had been tipping ash and slops into the gutter."

## 6. In the game
At four a lantern and a barrow of sand. At five the scrape of a shovel on stone. At noon a broom and a handcart, in autumn a rake at the grating, in summer the smell of tar.
Once the dead walk: the keeper knows every drain, cellar grating and dark corner. They can sand the way out, or pour water at night to ice the way in. A hole can become a trap. The shovel is loud.
With nobody to cart it off, filth brings rats and fever behind the walls.

## 7. What the rules cannot do yet
1. **A street has no state.** Nobody can fall into last week's hole. Needed: wear of a place's streets, 0 to 1, that effects change and `more` reads, like `home.wear`.
2. **No weather of the year.** A hard winter cannot crowd the keeper, the doctor and the delivery driver at once. Needed: facts for this year's frost and rain.
3. **Each effect throws its own `p`.** A fall and the fear after it can hit one and miss the other. Needed: several effects under one throw.
4. **Days do not grow with the place.** A spell of ice takes as long in a village as in a town. Needed: `more` on `days`.
5. **Nobody can be picked by where they are.** "Who lives by that corner" cannot be said; `street` is six random people.
6. **Complaints cannot cost the job.** Needed: an effect that lets the worker go.
7. **`alone` is one number for all years,** so the old duty of each house to mend its road cannot be said.
