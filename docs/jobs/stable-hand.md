# Stable hand

## 1. The job
The ostler of the inn, years 1 to 189. Takes in strangers' horses at any hour and sleeps in the loft above them. Changes the teams of the mail (years 50 to 160). In year 190 the job is gone.
Without it horses stand in the rain or are led off from the rail, a kicker stays a kicker, the innkeeper carries buckets all night, and whoever has no bed walks till daylight.

## 2. What turns up
Rates are guesses unless a source is named.
- **Horses for the night** (a traveller): more with money and in bigger places, less from year 135.
- **Kicking horse** (its owner): rare.
- **Market week in the yard** (the inn): about 4 a year, 30 days' work for two. Fewer for some years where there was glanders or farcy.
- **Fresh team for the mail** (bigger inns).
- **A night in the straw** (winter): the poor, the lonely, whoever is in grief, shame or a temper; more after a hard frost.
- **Dangers:** kicked in the stall, a lantern in the straw, a horse gone in the night (more after a bad harvest), glanders, years in the loft.

Big coaching inns stabled 50 to 100 horses (George and Blue Boar 52, Angel at Catterick 100). Glanders killed 4 people in London in 1903 and 2 in 1904 (Hansard, 1905); here it is very rare, though commoner than that. Farm animal work hurt 6.4 of 100 full-time workers in the USA in 2011; here a kick takes 3 or 4 of 100 a year. All three come from search results, pages not opened. One ostler to 8 or 10 horses is my guess.

## 3. What it does to people
- **Helped:** a horse seen to in the wet, a kicker quietened, a bed in the hay and a friend for it. A child is let lead a stranger's horse to the trough.
- **Cheated or badly helped:** oats sold out of the manger (more by a poor, hard ostler), a horse down with colic or lamed beside a kicker, a slack girth, the mail in the ditch. Passengers of the mail who are hurt get the carter's wreck or the bonesetter and doctor, never both.
- **A stolen horse:** the constable comes for the owner and looks for a thief. The owner now holds a grudge against the ostler, so the ostler is often the one suspected, but not always.
- **The ostler:** kicked, burnt, dead of glanders, blamed for the stolen horse, coughing hay dust, drinking what travellers stand them. Drink makes the kick, the fire and the theft likelier.

## 4. Threads
It asks the groom (sick horse, horse to break in), bonesetter, doctor, healer, watchman, fire fighter, police officer (theft), carter (wreck on the road) and innkeeper (evening at the inn, brawl). Asked for by the carter (horses for the night) and the groom (a spoilt horse that kicks). It marks `drinks` on a person, and `glanders` on an inn: fewer horses come, and the groom finds the farcy there far more often.

## 5. Measured
`try_job.py`, this card with the plumber's: nothing that has to be changed, nothing to look at. Stable hands from year 1, 51, 101, 151 on: 10, 35, 95, 170 (50-year means; the last has the years after 189 in it). Busy 46 %. A year in 151 to 200: 314 horses for the night, 309 market weeks, 36 kicking horses, 21 nights in the straw, 11 teams, 6 kicks, 1 stolen horse. About 30 dead in 189 years. With the 40 finished cards and groom, carter and goods porter: 130 stable hands, busy 58 %, about 4 of 100 kicked a year.

- Sean Kerr, 48: "of a fall when a slack girth let the saddle go round. Behind it: put up a horse at the inn."
- Alberto Ricci, 31: "of a kick to the head in the inn stable. Behind it: was kicked by a strange horse in the stall."
- Murdo Ryan at 63 "was stood a tot by every traveller, and could not stop at the last one", and at 68 "was worn out by nights in the hayloft".

## 6. In the game
Before light: a lantern crosses the yard. Morning: buckets, forks, saddling. Market noon: the yard full. Dusk: a traveller throws the reins and a coin. Night: a bang on the door, the ostler comes down the ladder. Once the dead walk: the ostler knows the back ways and can calm and saddle a horse, hears it snort before anybody sees why, and the loft with its ladder pulled up is a place to sleep.

## 7. What the rules cannot do yet
1. **A horse is not a thing.** It cannot go lame for weeks, die, be sold or stolen, and a carter without one works on. Needed: a beast that belongs to somebody, with `lame` and `kill` on it, and work that needs it.
2. **No strangers.** Every traveller is a neighbour. Needed: `who: "stranger"`, a grown-up of another place, so that news, sickness and friends travel.
3. **The traveller cannot tie to the ostler.** In work for a business, `tie` and `{by}` of `other` go to the innkeeper. Needed: `tie` between `other` and `worker`.
4. **No tips.** `pay` never goes from the client to the worker's own purse.
5. **`so` goes one step only.** "Found out" cannot lead to the grudge and the bad name; each is thrown by itself.
6. **`need` takes no `says`.** A stolen horse reaches the police as "had things taken from the house"; a burning stable counts as the innkeeper's home. Nor can `need` say who is suspected: asked for `other`, the constable's card takes them for the thief, so the card asks without `who`.
7. **A dying trade puts nobody out.** In year 190 the stable hands get another job at the inn and remember nothing.
8. **Liking draws nobody to a job.** Only nature, skill and fear do, so the child at the trough is no likelier to become an ostler.
