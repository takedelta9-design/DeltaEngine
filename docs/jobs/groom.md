# Groom

## 1. The job
The groom sits up with a sick horse, breaks in the young ones, looks into a horse's mouth before it is bought, and knows which one kicks. Early (year 1) a yard or farm cannot work
without horses. Late (year 176 to 184) the lorries come, the horses go, and the job ends. Without grooms more horses die or go lame, young ones stay wild or are spoilt, buyers are
cheated, the farcy goes unseen, and farms and carters lose money.

## 2. What turns up
All end in year 184, but sick horses and breaking in go on to 189, because ploughman and smith ask until then.

- **horses of the yard**: carting yards only, twice a year, more in big yards and hard winters. The daily work, as one case for a season.
- **sick horse**: big or nearly broke firms, hard winter, failed harvest. Also sent by farmer, ploughman and smith. Real colic is 4 to 10 in 100 horses a year
  ([USDA](https://www.aphis.usda.gov/sites/default/files/equine98_is_colic.pdf)). The rate per firm is my guess from that.
- **horse to break in**: new and big firms. Guess.
- **horse to judge at the fair**: autumn, mostly new firms. The dealer is the "other". Guess.
- **farcy in the stable** (glanders, catches people): rare. England had about 4 human deaths a year around 1900 (Commons answers 1903 to 1905, seen in a search result only). Here it
  kills far more per head, so that anybody meets it.
- **runaway horse**: a place, more in towns, on hills and in stormy years. Guess.

## 3. What it does to people
- **Helped:** a horse that lives, a colt that goes quietly, a life saved in the street, a tie to the groom.
- **Not helped, or badly:** a dead horse costs the till and can lead to a loan or credit. A spoilt horse stays marked in the yard and kicks later. A cheated buyer and the dealer
  fall out. A runaway kills or breaks bones.
- **The groom:** kicked and bitten, thrown, afraid of horses, ashamed of a horse lost by a dose or a temper. May catch the farcy. Goes into a burning stable or cannot, and is
  ashamed. Quarrels with a master who flogs. Sleeps in the straw when grieving, which eases it and vexes the family. Proud of a gentled horse. At the end sees the horses led off.

## 4. Threads
Asks: smith, bonesetter, doctor, healer, watchman, fire fighter, carter, stable hand, innkeeper, police officer, lawyer, mayor, banker, storekeeper. Asked by: farmer, ploughman, smith.
Not mine: shoes (smith), the bolting plough team (ploughman), wrecks (carter), the inn's kicking horse (stable hand).

## 5. Measured
`try_job.py`: nothing has to be changed, nothing to look at. Grooms from year 1, 51, 101, 151 on: 6, 21, 55, 68 (50-year means; the last has the years after 184 in it). Busy 38 %.
A year in 151 to 200: yard 151, sick 109, break in 64, fair 25, runaway 6.5, farcy 2.2. Of 100 grooms 5.5 are kicked in a stall a year. About 0.2 die a year of all of it.

Three of the lives printed:
- Luisa Lobo led a small carting yard and did the groom's work herself. In year 48 a horse she dosed was dead by morning, a sore went bad under a collar, and she spoilt a colt and
  was thrown. In 49 she was sold a doctored horse. In 51 she caught a runaway by the bridle.
- Livia Salazar started as a groom at 15. A young horse threw her, and she lost her temper with it and spoilt it. Years later a horse she dosed was dead by morning.
- Anya Dobrev, 66, a herder: "Nada Belov pulled them out of the way of a runaway cart."

## 6. In the game
5: a lantern in the stable, buckets, forks. 7: horses led out and harnessed. Noon: nose bags at the roadside. 14: a colt going round on a long rope, children on the fence. 18: horses
come in steaming, are rubbed down, feet picked out. Night: somebody walks a sick horse round the yard. Autumn: the fair, a thumb in a horse's mouth. When the dead walk: horses smell
them first, and without fuel somebody has to know horses again.

## 7. What the rules cannot do yet
1. No horses. A firm cannot own one with an age and a temper that is sold, stolen, or dies. A death is only `till`, a spoilt horse only a mark on the firm.
2. `worker.boss` is always 0 in a danger's `more`: the business is set only after the danger is thrown. I gate each effect instead.
3. No `worker.client`. When the carter is client and worker, `{by}` prints as "somebody". I use `worker.boss`, which also shuts out a master of another yard.
4. A job that ends is not felt. In year 185 grooms turn into drivers by themselves. Wanted: an effect that lets somebody go.
5. No `firm.kind`: a farm and a carting yard get the same rate, so yards need a work of their own.
6. `tie` is refused in `undone`, even with `who: "other"` (dealer and buyer).
7. `other` and `need` stay in one place: no dealer from elsewhere, and the farcy cannot travel to the next town.
