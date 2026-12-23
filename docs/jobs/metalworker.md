# Metalworker

## 1. The job
From year 120, at the ironworks. Early: rails, gutters, stovepipes, lead solder. Late: machine guards, the press, less lead. Without it stairs have no rail, stoves leak fumes, walls get soaked, belts run bare and people walk into the water at night. Chimneys stay with the mason, the street gutter with the street keeper, gates with the smith.

## 2. What turns up
Rates are guesses. What is fitted stays fitted for years: a home keeps its rail 40, its gutter 20, its stovepipe 12, a
business its guard 25, a town its rail by the water 30. So the same trouble does not come again at once.

| work | a year, from 251 | likelier |
|---|---|---|
| railing to make | 350 | old house, old people, children |
| roof gutter | 520 | old or worn house, rain, woods, a stormy year or hard frost |
| rusted stovepipe (winter) | 110 | cold, worn house, hard frost; rarer after 220 |
| guard for a machine (from 150) | 18 | big, old business |
| rail along the water | 5 | river, coast, many people |

## 3. What it does to people
- **Helped:** the old manage the stairs again. Wrought iron makes some proud.
- **Failed:** a new rail comes out of the wall, or gives way weeks later. A gutter drains down their own wall, which runs damp
  months later, or down the neighbour's, and then they quarrel. An open pipe joint starts a fire or kills sleepers. A bad
  guard is taken off again.
- **Nobody comes:** falls, smoke, damp, a hand in a belt, somebody drowned. A death at a bare belt costs the business.
- **The metalworker:** cuts, iron in the eye, falls off ladders, lost fingers, lead colic. A guard at the ironworks saves
  fingers. Drink or one eye make a fall likelier. A death from their rail or pipe brings deep shame, a bad name, 60 days'
  pay, the family's hatred and, from 170, an accusation.

## 4. Threads
Asks: doctor (broken bone, deep wound), mason (damp wall), roofer (rot behind the gutter), fire fighter, lawyer, mayor (quarrel after a drowning). The mason and the roofer ask it for gutters. After 119 it takes on the smith's ploughs, gates and tools where no smith can come. It reads the marks `drinks` and `one eye` set by the forge cards.

## 5. Measured
`try_job.py` with all 41 finished cards beside it: nothing that has to be changed.
- 97 metalworkers (years 251 to 300), busy 16 % of their days on their own works.
- Done badly: 4 to 16 %. Not done: 0 to 4 %.
- Dead a year, clients and workers: 0.5.
- Mishaps at work: 7 a year, 7 in 100. A search gave [3 recordable injuries in 100](https://www.bls.gov/iag/tgs/iag332.htm) for US metal products today.
- A trial card where every case goes as if nobody came: about 6 dead a year (stairs 2.3, stoves 1.7, water 1.4, belts 0.3) and 50 ill from smoke.
- England: [over 700 deaths a year on stairs](https://www.rospa.com/safety-campaigns/safer-stairs), about 0.6 in 50,000.

Three lives:
- Iain Farrell, 68: "paid Pearl Walker for a rail that wobbled. Behind it: had steep stairs at home with nothing to hold on to (190)."
- Aidan Donnelly, 83: "could manage the stairs again with a rail to hold (299)."
- Johanna Ostberg, 21: "by drowning, off an unrailed bank in the dark. Behind it: nothing stood between the path and the water (122)."

## 6. In the game
Seven: shears and mallet in the yard. Ten: a handcart with gutter lengths and a ladder. Noon: the soldering iron in its brazier. Three: rivets ring on somebody's stairs. When the dead walk: sheet over windows, rain barrels filled from gutters, stoves for hideouts. A bad pipe kills a shut room, and hammering is heard far off.

## 7. What the rules cannot do yet
1. **Nothing happens while a trouble waits.** A rail put off for years cannot be told. Needed: a chance of putting it off although somebody is free (purse, `firm.money`, `hard`), and effects while it waits.
2. **Effects cannot reach the staff of a business that asked.** Needed: `who: "staff"`.
3. **Nobody is too poor.** 0 % of homes cannot pay.
4. **No `tie` in `undone`**, not even between `other` and `client`. A gutter nobody mends gives anger, no quarrel.
5. **No `firm.kind` in `more`**: an ironworks' owner alone cannot be made to answer for a belt.
6. **A danger has no client**, so `{by}` for the worker reads "somebody". The boss cannot be named. And `worker.boss` is
   always 0 in a danger's own `more`.
