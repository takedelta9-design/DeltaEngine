# Haulier

## 1. The job
From year 185 the owner of a haulage business. They find the work, buy the lorries, send others out and lie awake. Without them a shop's goods simply do not arrive, nobody
goes looking for a lorry that is out too long, and a business that owns lorries never wins a year of work or loses one.

## 2. What turns up
- **season's contract**, 2.5 a year per haulage business: a year's hauling to bid for. Rivals in the place can lose by it. Rate is a guess.
- **lorry to buy**, 0.2 a year per business (once in five years), more for big and rich ones. Lorries are kept about five to seven years (a guess).
- **late delivery**, 0.05 a year for each shop, inn, brewery, farm and other business that waits for goods. Frost, storms, hills and early lorries make it likelier.
- **driver who does not come back**, 0.04 a year per business, more with many drivers and in hard winters. The carter's card also asks for it when a driver dies on the road.
  All its words fit both a dead driver and one who walked off.

## 3. What it does to people
To who is helped: the goods come, or a week's trade is lost and the customer stays angry. To who waits for a driver: fear, a coat on the nail, a driver who hands back the keys.
To the haulier: debt, a lorry with a cracked frame, fines for a load past the mark, money that never comes, a weak heart, and a small chance of dying under their own lorry.
Losing contracts and buying badly can end the business. That is what ruins hauliers: UK haulage had 494 insolvencies in 2023, a record. About 1 in 5 lorry crashes involves
a tired driver, so sending a worn driver out again is a danger of its own.

## 4. Threads
Asks: dispatcher (driver too long at the wheel), carter (wreck on the road, load to the next town), loader (load that shifts), mechanic (car, brakes), banker (loan),
accountant (books), clerk (paper), police (brawl, quarrel at home), lawyer (accused), doctor (bone, heart). Asked by: carter (driver who does not come back), and later
by dispatcher and loader (late delivery).

## 5. Measured
`try_job.py`, years 251 to 300: 96 hauliers, busy 21 %. A year: 242 contracts, 22 lorries, 214 late deliveries (6 % not done, mostly shops that cannot pay), 7 missing
drivers. Dangers a year: crushed in the yard 0.5 (0.08 dead), debts 7, fines 5, worn driver sent out 8, unpaid 6. Done badly: 11 to 16 %.
- 271 Jack Parker, 68: waited for daylight before anybody went to look for a driver.
- 286 Ruairi Madden, 64: carried somebody's goods all season and never saw the money.
- 298 Oliver Aguilar, 59: lost a week's trade waiting for Hakon Sundberg's lorry.

## 6. In the game
Early in the day the haulier stands in the yard with the keys, counting lorries out. By noon they are at a customer's door with an apology or a bill. At night one lamp burns in
the office while a driver is still out. After the dead walk, the haulier knows every road, every yard with fuel and every driver who can still be trusted at night.

## 7. What the rules cannot do yet
- A need cannot say "one driver of this business". Drivers are found with `who: staff` or `mates` and a filter on `who.is/carter`, thrown for each, so it is sometimes none
  and sometimes two.
- The carter's ask for a missing driver carries no `other`, so the haulier cannot name the dead or reach the family. A `"with": "worker"` on that ask would give the name.
- A lorry is not a thing: it has no age or wear. "New lorry" is a mark on the business and cannot make late deliveries of its customers rarer.
- A contract binds no particular customer. Rivals lose it in money and in feeling, but no business changes its haulier.
