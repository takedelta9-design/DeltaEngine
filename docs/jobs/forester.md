# Forester (master woodcutter)

## 1. The job
The master woodcutter, later the forester, says which trees fall this winter and which stay. They also lead when a storm has thrown the wood, when it burns and when it is
stolen. Early they cut a notch with an axe, and the whole place cooks and warms itself with wood. Late there are engine saws, lorries, beetles in rows of one kind of
tree, and people who shout about every old trunk. Without the job the nearest trees go first, slopes lie bare, and fires and thieves have it easier.

## 2. What turns up
All rates are guesses.

| work | when and how often |
|---|---|
| stand to choose | each forestry business, once every autumn. A debt can force the old wood out. Great trees may be left, and felled long after |
| storm damage | 0.12 a year and business, up to 7 times that in a region's stormiest year. More on stripped ground, and later, in rows of one kind of tree |
| fire in the woods | 0.025 a year and place with woods, up to 4 times where dry, more from year 140 (sparks, later visitors), less where a forester works |
| wood taken by night | 0.5 a year and business, more in hard winters and big places, a fifth as often once there is coal and gas |
| bare hillside | 0.35 a year, only where the wood was stripped, until somebody plants it |
| bark beetle | 0.045 a year, 3 times that from year 200, more where warm and dry |

Dangers, a year and forester, as measured: a fall alone in the far woods 2.4 %, a fever from a tick 2.8 %, a dead limb 0.9 %, hard words over the felling 11 %.

Two numbers shaped the deaths. The storm Lothar (Switzerland, 1999) killed 14, and clearing up after it killed 15 to 19 more (reports differ;
[swissinfo](https://www.swissinfo.ch/eng/archive-alpine-environment/25-years-ago-lothar-wreaked-havoc-in-swiss-forests/88608333)).
US logging had 100.7 deaths per 100,000 workers in 2022 ([NIOSH](https://www.cdc.gov/niosh/blogs/2024/forest-operations.html)).
Both were read only as search summaries, not on the pages themselves.

## 3. What it does to people
- **Good choice:** mostly nothing. Sometimes pride in a stand left for people not born yet, joy for those who fell it decades later, anger behind whose house the old trees go.
- **Bad choice:** a woodcutter under the wrong tree, and shame that stays. A stripped slope: short firewood years later, a thrown edge in a storm, mud in houses.
- **Nobody comes:** storm wood rots and draws beetles, people help themselves to it, woods burn to the houses.
- **Wood thieves:** mostly poor. A warm forester in a hard winter lets one go and has a friend. Else shame, anger, sometimes a fine of 4 days' pay. Sometimes the wrong one is accused.
- **The forester:** walks alone, gets lost, falls, catches fevers, leads into fire, is shouted at. Some walk, late in life, under trees they planted.

## 4. Threads
- **Asks:** woodcutter (firewood, tree over the road), bonesetter and doctor (bone, burn, wound), healer and doctor (fever), fire fighter (house fire), carpenter (frame of
  a house), police officer (somebody missing, brawl), lawyer (accused), mayor (feud), miller (mill stream dry), farm hand (ditch), and itself (storm, beetle, thieves).
- **Asked by:** ploughman (clearing new land sets the woods alight). The three works of the roster are there.

## 5. Measured
`try_job.py`, this card alone, years 251 to 300: 94 foresters, busy 46 %. A year: 97 stands, 53 storms, 13 fires, 24 thefts, 10 bare hills, 31 beetle outbreaks.
0.36 deaths a year (storm 0.18, fire 0.12). About 300 people work in forestry then, so roughly 120 per 100,000; the woodcutter's card will add felling deaths, so look
at the sum. 50,518 alive at the end. Nothing to be changed, nothing to look at. With the 11 finished cards it is threaded to: 105 foresters, 47 %, 0.48 deaths.

Three lives it printed:
- "Goran Zorin, 26: stood in the road and told Ljuba Hruska what the felling had cost the place. Behind it: Ljuba Hruska, had it out with Goran Zorin over what was felled
  and what was left."
- "Helga Berg, 66: marked the old wood for the axe to pay what was owed. Behind it: Klaus Larsen, the trees for the winter's felling had to be chosen."
- "Murdo Donnelly, 47: the night Keiran Brannan did not come back from the woods. Behind it: Keiran Brannan, fell while walking the far woods alone."

A chain with the other cards: "Arne Iversen, 52: what happened to Elsa Iversen." Behind it he lost her. She died when the wind turned in a burning wood. That fire had
got into the woods from new ground that was being cleared.

## 6. In the game
At dawn the forester leaves with axe or paint pot, and marked trunks show where the winter's work will be. By day they are out between the stands. In winter nights a
lantern waits by the track for a handcart, later for a lorry. In a dry summer: smoke over the trees, a bell, people with shovels. After a gale: trunks across one another.
Once the dead walk, the forester knows the paths, the huts and the places where nobody goes, reads who passed by fresh stumps, can cut a clear belt round a village and
says which wood makes a wall and which will not burn.

## 7. What the rules cannot do yet
1. Felling, fire and planting change nothing in the land: `place.woods` and the trees on the map stay. Needed: an effect that raises or lowers a place's woods.
2. A tree takes 60 to 200 years. `after` ends at 10 years, nothing happens when a mark runs out, and a mark does not know who set it. So the old wood is felled by chance
   and whoever left it cannot be named. Needed: `after` in decades, and the maker of a mark as `{other}`.
3. Nothing changes the supply or price of wood. A storm that throws a region's wood should make timber cheap, then scarce. `till` reaches one business only.
4. `other` is any grown-up. A wood thief should be chosen among the poor; `who.purse` only changes `p`.
5. `so` and `else` go back to the last effect that stands by itself, so a fine and the shame of it cannot be tied together for those not let go.
6. A place's work has a crew from the helper's own business only. A woods fire is fought by the whole place.
7. Where the job leads the business, `client` and `worker` are one person: a tie between them does nothing. The guide does not say so.
