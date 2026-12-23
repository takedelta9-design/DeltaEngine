# Shepherd

## 1. The job
Lives with the flock: weeks on the hill, nights at lambing, everybody's business at shearing. The game has the word until year 190, when herds become stock farms. The sheep stay, fewer, and herd workers take over. Without the job, strays stay lost, lambs die, fleeces stay on and storms take flocks.

## 2. What turns up
Only at herd businesses. A case is a search, a night or a season. The rates are guesses.

| work | when | a year, per flock |
|---|---|---|
| lost sheep | any time; more in hills and woods | 0.6 to 1.5 |
| shearing | summer, four people | 1 |
| lambing in the night | spring, one case of 30 days | 1 |
| wolf at the flock | winter, woods; rare by year 190, back after 262 | up to 0.45 |
| flock caught by a storm | winter, hills; less where warm | 0.04 to 0.25 |
| scab in the flock | wet country; comes back if badly treated | 0.12 to 0.2 |

Between years 160 and 230 the herd work thins to a fifth or a third.

For scale: medieval downland flocks were about 450 to 500 head ([Milton Abbas](https://miltonabbashistorygroup.com/sheep-and-wool/)). A Victorian account says 17 shepherds died in one Border storm in 1794. Farming today kills about 8 in 100,000 a year (HSE). All three were seen only in search results. The card kills about 1 shepherd in 1,000 a year, a guess for the old days.

## 3. What it does to people
- **Owners:** anger, debt, credit, a loan. A suspected theft goes to the constable.
- **The shepherd:** pride (a wolf faced, no ewe lost), shame (the flock short, asleep when the wolf came), anger at being suspected. A friend made at the shearing supper.
- **Dangers:** a night in a storm (death, frostbite where cold, fear), rocks (death, broken bones; likelier in grief), weeks alone (weariness, a cooler family, sometimes a brawl), a dog that dies, wet in the bones. Fear of wolf or storm can end the work.
- **At home:** the family left with the work, the night somebody did not come down, the orphan lamb by the fire.
- **Others:** a neighbour with sheep in the corn or scab from another flock. Children frightened by a wolf at the houses.

## 4. Threads
Asks for: police officer (theft, somebody missing), spinner (yarn), innkeeper (brawl), storekeeper (credit), banker (loan, from year 82), mayor (feud over scab). Healer and bonesetter before year 90; doctor and apothecary from then. The three roster works are there for others to ask for.

## 5. Measured
`try_job.py` says "nothing that has to be changed". Its one "to look at" is right: nobody is a shepherd after year 190, so years 251 to 300 show 0 people and 0 % busy.

| years | shepherds (average) | cases a year | dead a year |
|---|---|---|---|
| 1 to 50 | 31 | 116 | 0.06 |
| 101 to 150 | 168 | 542, and 53 mishaps of their own | 0.16 |
| 251 to 300 | 0 | 316 still turn up | 0 |

Shepherds are busy about 20 % of their days (worked out by hand). A test copy under a late title, so that somebody does it in year 300, gave 87 to 95 % done well and 4 to 10 % badly. With stand-in herdsman and farm hand cards, they take all of it after year 190.

Three lives it printed:
- "111, Eimear Gallagher, 43: came down from the hill with the flock short." By 114 she had also faced a wolf and buried a dog.
- James Shepherd took over a dairy the year his wife died in childbirth. The same year he "dies of exposure on the hill in a storm at 32" and leaves two children.
- "172, Rory Finnegan, 34: Hamish Sweeney away with the sheep while everything at home was left to others."

## 6. In the game
The fold is opened and counted before light. All day one figure and a dog on the hill, a whistle, sheep bells. At dusk they are counted in. A lamp in the hut at night. In summer the street is at the shearing pens. When the dead walk, shepherds know paths, huts and springs and live far from crowds. Their dogs bark first. The flock is food and wool that walks. Bells warn, or draw the dead away.

## 7. What the rules cannot do yet
1. **A title that ends.** `done`, `bad` and busy are reported only for years 251 to 300. With no shepherds but others doing the work, busy prints nonsense (997684 %). Needed: figures for each fifty years.
2. **Lost stock.** `pay` only moves money between the worker's business and a person. A storm that takes half the flock costs nothing. Needed: a loss to a business.
3. **Being away.** Weeks on the hill change nothing about who is at home, meets people or marries. Needed: a share of the year away.
4. **Which other.** `other` is any grown-up. The corn should be a farmer's, the scab another flock's. A `need` for flock work would land on somebody without sheep.
5. **`tie` in `undone`** is refused, also between owner and neighbour. The guide does not say so.
6. **Dogs.** No animal with a name that learns, ages and is handed on.
7. **`days` by year.** Lambing takes 30 days in year 300 as in year 1.
