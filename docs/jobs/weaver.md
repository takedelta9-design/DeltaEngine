# Weaver

## 1. The job
A weaver turns yarn into cloth. Early, at home or in a small family shop, on a wooden loom. From about year 115 in the cloth mill: one of sixty, minding power looms, paid by the piece, in a din that takes the hearing. Without weavers, homes go into winter in patches, looms stay broken and cloth on order is not woven.

## 2. What turns up
| work | to whom, how often (all guesses, tuned so weavers are busy) |
|---|---|
| cloth for the winter | a home, 0.12 each autumn; more in cold, big homes, hard winters; a twentieth from 190 (shop clothes) |
| broken loom | a cloth business, 0.35 a year, five times that in a big mill |
| piece to weave off | a cloth business, 3 to 15 a year; the daily work, one case is weeks |
| wedding linen | 0.3 of weddings, until 160, rare after 100 |

Dangers: flying shuttle (from 35), caught in the belts (from 115), deaf from the looms (from 115, once in a life), weaver's cough, undercut by the mill (106 to 150, small shops). Accident rates are guesses.

Britain had about 95,000 hand loom weavers in 1792 and 240,000 in 1820; power looms broke the trade in the 1830s and 1840s (R. Allen). Jute weavers in Dundee lost hearing fastest in their first 10 to 15 years (Taylor and others, 1965). A 1999 study found bronchitis in about 6 of 100 Lancashire weavers, so the cough here is on the high side. I read search summaries only.

## 3. What it does to people
- **Done well:** a warm winter, linen for a new bed, a good name.
- **Done badly:** a length comes apart. The client is sure yarn was kept back; the weaver is called a thief. Fines and spoiled pieces in the mill.
- **Not done:** patches and sacking, sometimes a fever. The idle loom costs the till; the owner buys on credit.
- **The weaver:** a bent back, a lost eye, a fingertip in a loom nobody stops. The belts kill, and those who saw it fear the machines. The deaf lose the talk at their own table but read lips across the looms. The cough comes back years later. When the mill undercuts the hand loom, the home goes hungry.

## 4. Threads
It asks: tailor, spinner, seamstress, cutter, mill owner (orders, strike, fire), storekeeper (credit), healer and doctor, lawyer (the boss after the belts), police officer (a fight when the mill undercuts), mayor (a feud over it). No finished card asks for a weaver yet.

## 5. Measured
`try_job.py`: nothing that has to be changed. 50,669 alive at the end. Weavers are busy 55 % of their days in years 251 to 300. A run beside the other finished cards, before the last two small changes, was clean too.

| years from | 1 | 51 | 101 | 151 | 201 | 251 |
|---|---|---|---|---|---|---|
| weavers | 20 | 46 | 92 | 193 | 249 | 202 |
| winter cloth a year | 48 | 133 | 261 | 119 | 82 | 133 |
| broken looms a year | 4 | 10 | 36 | 103 | 125 | 58 |
| pieces a year | 35 | 76 | 190 | 496 | 648 | 514 |
| newly deaf a year | 0 | 0 | 3.9 | 7.1 | 8.3 | 2.0 |
| killed by belts or shuttle a year | 0 | 0 | 0.06 | 0.04 | 0.10 | 0 |

To look at: nobody meets wedding linen in years 251 to 300. Meant so.

Three lives it printed:
- Finn Strand started as a loom operator at 16, was caught in the belts at 21, and was drawn into them and died at 25. He left one child.
- Daisy Malik had gone to burn charcoal. At 18 she went hungry: the loom at home no longer paid, because her mother saw the mill sell cloth for less than the yarn cost.
- Mila Vasiliev opened a cloth mill at 52. At 73 she could not follow the talk at her own table, and learned to read lips across the looms.

## 6. In the game
Early: a lamp in one window, the slap of a hand loom, a bolt of cloth carried home. Late: the bell at six, the roar all day, lint in the air, people at the gate talking with their lips. Once the dead walk: cloth for blankets, bandages and sails. Lip readers can talk without a sound, but do not hear what comes behind them.

## 7. What the rules cannot do yet
1. A `need` cannot make the worker the `other`. A client who thinks the weaver kept yarn cannot send the constable after them; the police would take some neighbour. So I left the police out there.
2. A card cannot say who may be sent for. In year 250 a home asks a mill loom operator for winter cloth. Wanted: a condition on the worker while choosing.
3. `mates` are not reached in `undone`, so a loom that stays broken costs the hands nothing.
4. The mill takes the home trade in fixed years, not when a mill opens near. A card cannot read the price of cloth.
5. There is no deafness. It is a mark and a little `lame`, which also makes people sicklier.
6. The metalworker's `guard for a machine` is not in the roster, so the belts cannot ask for it. That card sets no mark either; a mark `guard` on the firm would make the belts rarer there.
