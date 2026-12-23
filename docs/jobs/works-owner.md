# Works owner

## 1. The job
From year 120 the smithy is an ironworks, and who leads it is the works owner. Early: an ironmaster on his own casting floor. Late: heavy industry that shrinks. Without the job nobody takes orders, nobody decides when the furnace is relined, and nobody answers for the dead.

## 2. What turns up (last 50 years, about 105 owners)
- **large order**: about 40 a year, one works in three.
- **furnace to rebuild**: about 5 a year; new lining holds 12 years.
- **iron breaks out**: only after a lining patched badly or left. About 1 a year.
- **accident to answer for**: after a death or a broken bone. About 3 a year, so most owners meet one.
- **slack trade** (added): no orders. About 11 a year. More after a failed harvest, a low till, and late decline.
- **strike at the works** (added): after a pay cut or a hard master. About 1.5 a year.
- All rates are guesses. I found no death rate for ironworks and took 1 to 2 in 1,000 a year, like coal mining about 1900 (Britain 1.3).

## 3. What it does to people
Hands die under a ladle or in the rolls when an order is hurried, or when the furnace breaks. Slumps cut pay. Strikes can starve them back. Families blame the master.
The accident decides the owner: some turn careful and put up guards, some turn hard and lose the hands, some cannot look the families in the eye, drink, or give up the works. About 0.5 die a year from the works.

## 4. Threads
Asks: founder, carter, miner, charcoal burner, doctor, lawyer, mayor, banker, storekeeper, engineer, metalworker, innkeeper, barkeeper, police officer. Asked by: founder and furnace hand, when somebody dies or is hurt.

## 5. Measured
`try_job.py` with the finished cards it asks for: nothing to be changed, nothing to look at. Busy 36 %. 50,732 alive at the end.
- Year 151, Lev Zeman, 53: could not meet the eyes of the families after the accident.
- Year 197, Ciaran Costa, 51: blamed the hurry at Ruairi Connolly's works for the death.
- Year 289, Arvid Ostberg, 62: was starved back to the furnace by May Thorne.

## 6. In the game
Six: the works bell. Noon: carts leave with a great order. In a slump the chimney smokes less. In a strike the gate is shut with a crowd before it. After an accident the master walks to one door. At night one window is lit.
When the dead walk: walls, a gate, iron and a fire. A careful master's hands stay; a hard one finds the gate left open.

## 7. What the rules cannot do yet
- `need` cannot hand over who was killed in this case (`"with": "dead"`), so a death in a great order has no name.
- No pay level: a cut is money and memory, not a lower wage that lasts.
- A strike is one throw. It cannot last until somebody gives in.
- The owner cannot close or sell the works, only let hands go.
- No company houses.
