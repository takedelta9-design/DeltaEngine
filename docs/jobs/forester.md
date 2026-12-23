# Forester (master woodcutter)

## 1. The job
The master woodcutter, later the forester, says which trees fall this winter and which stay. They also lead when a storm has thrown the wood, when it burns and when it is
stolen. Early they cut a notch with an axe, and the whole place cooks and warms itself with wood. Late there are engine saws, lorries, beetles in rows of one kind of
tree, and people who shout about every old trunk. Without the job the nearest trees go first, slopes lie bare, and fires and thieves have it easier.

## 2. What turns up
All rates are guesses.

| work | when and how often |
|---|---|
| stand to choose | each forestry business, once every autumn. A debt can force the old wood out. Great trees may be left, and felled 25 years later at the earliest |
| storm damage | 0.12 a year and business, up to 7 times that in a region's stormiest year. More on stripped ground, and later, in rows of one kind of tree |
| fire in the woods | 0.025 a year and place with woods, up to 4 times where dry, more from year 140 (sparks, later visitors), less where a forester works |
| wood taken by night | 0.5 a year and business, more in hard winters and big places, a fifth as often once there is coal and gas. With no forester it goes on |
| bare hillside | 0.35 a year, only where the wood was stripped, until somebody plants it |
| bark beetle | 0.045 a year, 3 times that from year 200, more where warm and dry |

Dangers, a year and forester, as measured: a fall alone in the far woods 1.3 %, a fever from a tick 1.6 %, a dead limb 0.5 %, hard words over the felling 6 %.
(A forester who leads a small business does a second job as well, and then each danger comes half as often.)

Two numbers shaped the deaths. The storm Lothar (Switzerland, 1999) killed 14, and clearing up after it killed 15 to 19 more (reports differ;
[swissinfo](https://www.swissinfo.ch/eng/archive-alpine-environment/25-years-ago-lothar-wreaked-havoc-in-swiss-forests/88608333)).
US logging had 100.7 deaths per 100,000 workers in 2022 ([NIOSH](https://www.cdc.gov/niosh/blogs/2024/forest-operations.html)).
Both were read only as search summaries, not on the pages themselves.

## 3. What it does to people
- **Good choice:** mostly nothing. Sometimes pride in a stand left for people not born yet, joy for those who fell it decades later, anger behind whose house the old trees go.
- **Bad choice:** a woodcutter under the wrong tree, and shame that stays. A stripped slope: short firewood years later, a thrown edge in a storm, mud in houses.
- **Nobody comes:** storm wood rots and draws beetles, people help themselves to it, woods burn to the houses.
- **Wood thieves:** mostly poor. A warm forester in a hard winter lets one go and has a friend. Else shame, anger, sometimes a fine of 4 days' pay. Sometimes the wrong one is accused.
- **The forester:** walks alone, gets lost, falls, catches fevers, leads into fire, is shouted at. Some walk, late in life, under trees they planted twenty years or more before.

## 4. Threads
- **Asks:** woodcutter (firewood, tree over the road), bonesetter and doctor (bone, burn, wound), healer and doctor (fever), fire fighter (house fire), carpenter (frame of
  a house), police officer (somebody missing, brawl), lawyer (accused), mayor (feud), miller (mill stream dry), farm hand (ditch), and itself (storm, beetle, thieves).
- **Asked by:** ploughman (clearing new land sets the woods alight), charcoal burner (a stand for the kiln, a kiln that sets the woods alight),
  woodcutter (a brush fire). The three works of the roster are there.

## 5. Measured
`try_job.py` with the 41 other finished cards and the woodcutter, sawyer and charcoal burner cards beside it, years 251 to 300: 97 foresters, busy 41 %. A year:
95 stands, 55 storms, 14 fires, 26 thefts, 10 bare hills, 32 beetle outbreaks. 0.3 deaths a year by this card (storm 0.16, fire 0.12), up to 0.45 from run to run.
The woodcutter's and the sawyer's cards add about 0.5 and 0.2, so forestry loses about 1 a year of some 430 who do these jobs: 200 to 250 per 100,000. That is about
twice US logging today; the game's late years reach back to 1950. 50,808 alive at the end. Nothing to be changed, nothing to look at.

Three lives it printed:
- "Declan Brogan, 42: the night Rory Farrell did not come back from the woods. Behind it: Rory Farrell, fell while walking the far woods alone."
- "Zora Bocharov, 33: marked the old wood for the axe to pay what was owed. Behind it: the trees for the winter's felling had to be chosen."
- "Viktor Kucera, 56: what happened to Jana Kucera." Behind it he lost her. She died under a fallen trunk that sprang back under the saw, after a storm threw the
  trees down across one another.

A chain with the other cards: "Aleksy Cerny, 58: what happened to Mila Cerny." She died when the wind turned in a burning wood. That fire had got into the woods
from new ground that was being cleared.

## 6. In the game
At dawn the forester leaves with axe or paint pot, and marked trunks show where the winter's work will be. By day they are out between the stands. In winter nights a
lantern waits by the track for a handcart, later for a lorry. In a dry summer: smoke over the trees, a bell, people with shovels. After a gale: trunks across one another.
Once the dead walk, the forester knows the paths, the huts and the places where nobody goes, reads who passed by fresh stumps, can cut a clear belt round a village and
says which wood makes a wall and which will not burn.

## 7. What the rules cannot do yet
1. Felling, fire and planting change nothing in the land: `place.woods` and the trees on the map stay. Needed: an effect that raises or lowers a place's woods.
2. A tree takes 60 to 200 years. `after` ends at 10 years, nothing happens when a mark runs out, and a mark has no age and does not know who set it. So the old wood is
   felled by chance, a second mark that runs out says it is old enough, and whoever left it cannot be named. Needed: `after` in decades, the age of a mark, and its
   maker as `{other}`.
3. Nothing changes the supply or price of wood. A storm that throws a region's wood should make timber cheap, then scarce. `till` reaches one business only.
4. `other` is any grown-up. A wood thief should be chosen among the poor; `who.purse` only changes `p`.
5. `so` and `else` go back to the last effect that stands by itself, so a fine and the shame of it cannot be tied together for those not let go.
6. A place's work has a crew from the helper's own business only. A woods fire is fought by the whole place.
7. Where the job leads the business, `client` and `worker` are one person: a tie between them does nothing. The guide does not say so.
