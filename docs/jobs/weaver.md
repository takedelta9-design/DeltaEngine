# Weaver

## 1. The job
A weaver turns yarn into cloth. Early, at home or in a small family shop, on a wooden loom. From about year 115 in the cloth mill: one of sixty, minding power looms, paid by the piece, in a din that takes the hearing. Without weavers, homes go into winter in patches, looms stay broken and cloth on order is not woven.

## 2. What turns up
| work | to whom, how often (all guesses, tuned so weavers are busy) |
|---|---|
| cloth for the winter | a home, 0.12 each autumn; more in cold, big homes, hard winters; a twentieth from 190 (shop clothes) |
| broken loom | a cloth business, 0.35 a year, five times that in a big mill |
| piece to weave off | a cloth business, 3 to 15 a year; the daily work, one case is weeks |
| wedding linen | 0.3 of weddings, years 101 to 160, falling; up to 100 the spinner's card has wedding linen |

Dangers: flying shuttle (from 35), caught in the belts (from 115), deaf from the looms (from 115, once in a life), weaver's cough, undercut by the mill (106 to 150, small shops). Accident rates are guesses.

Britain had about 95,000 hand loom weavers in 1792 and 240,000 in 1820; power looms broke the trade in the 1830s and 1840s (R. Allen). Jute weavers in Dundee lost hearing fastest in their first 10 to 15 years (Taylor and others, 1965). A 1999 study found bronchitis in about 6 of 100 Lancashire weavers, so the cough here is on the high side. I read search summaries only.

## 3. What it does to people
- **Done well:** a warm winter, linen for a new bed, a good name.
- **Done badly:** a length comes apart. The client is sure yarn was kept back, and then the weaver may be called a thief. Fines and spoiled pieces in the mill.
- **Not done:** patches and sacking, sometimes a fever. The idle loom costs the till; the owner buys on credit.
- **The weaver:** a bent back, a lost eye, a fingertip in a loom nobody stops. The belts kill, and those who saw it fear the machines; after a death, from 170, the boss may be accused. The deaf lose the talk at their own table but read lips across the looms. The cough comes back years later. When the mill undercuts the hand loom, the home goes hungry.

## 4. Threads
It asks: tailor, spinner, seamstress, cutter, mill owner (orders, strike, fire), storekeeper (credit), healer and doctor, lawyer (the boss after the belts), police officer (a fight when the mill undercuts), mayor (a feud over it). No finished card asks for a weaver yet.

## 5. Measured
`try_job.py`, beside the other finished cards, the spinner and the mill owner: nothing that has to be changed. 50,751 alive at the end. Weavers are busy 49 % of their days in years 251 to 300.

| years from | 1 | 51 | 101 | 151 | 201 | 251 |
|---|---|---|---|---|---|---|
| weavers | 20 | 37 | 79 | 161 | 190 | 144 |
| winter cloth a year | 41 | 107 | 207 | 101 | 86 | 141 |
| broken looms a year | 5 | 9 | 32 | 85 | 92 | 40 |
| pieces a year | 39 | 68 | 158 | 382 | 452 | 326 |
| newly deaf a year | 0 | 0 | 2.9 | 6.5 | 6.6 | 1.7 |
| killed by belts or shuttle a year | 0 | 0 | 0.04 | 0.02 | 0.02 | 0 |

To look at: nobody meets wedding linen in years 251 to 300. Meant so.

Three lives it printed:
- Iris Parker, 43, saw Adam Miller dragged into the belts before anybody could stop the shaft (118).
- Viktor Novak, 64, could not follow the talk at his own table any more. Behind it: the din of the looms had taken his hearing (126).
- Vlad Dobrev, 9, went hungry when the loom at home no longer paid. Behind it: David Kral saw the mill sell cloth for less than the yarn cost at home (127).

## 6. In the game
Early: a lamp in one window, the slap of a hand loom, a bolt of cloth carried home. Late: the bell at six, the roar all day, lint in the air, people at the gate talking with their lips. Once the dead walk: cloth for blankets, bandages and sails. Lip readers can talk without a sound, but do not hear what comes behind them.

## 7. What the rules cannot do yet
1. A `need` cannot make the worker the `other`. A client who thinks the weaver kept yarn cannot send the constable after them; the police would take some neighbour. So I left the police out there.
2. A card cannot say who may be sent for. In year 250 a home asks a mill loom operator for winter cloth. Wanted: a condition on the worker while choosing.
3. `mates` are not reached in `undone`, so a loom that stays broken costs the hands nothing.
4. The mill takes the home trade in fixed years, not when a mill opens near. A card cannot read the price of cloth.
5. There is no deafness. It is a mark and a little `lame`, which also makes people sicklier.
6. The metalworker's `guard for a machine` is not in the roster, so the belts cannot ask for it. That card sets no mark either; a mark `guard` on the firm would make the belts rarer there.
7. A `need` can only ask for a work the roster lists, so the spinner cannot hand its wedding thread on to be woven. The two cards split the years instead.
