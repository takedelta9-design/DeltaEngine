# Storeroom hand

## 1. The job
Carries goods in, stows them, keeps the rats off and notices what is missing. In stores from year 170. Early: sacks, casks, rat poison, cellar steps. Late: pallets, a fork truck, a cold room, a
camera. Without it, shop people or a loader do it at half skill. When nobody comes, people still manage 65 % of deliveries, 30 % of rat troubles and 25 % of missing goods (the card's chances).
The rest costs money, spreads rats and feeds people bad food.

## 2. What turns up
All at stores. All rates are guesses.
- **delivery to stow**: 5 a year, twice that in a big store. A case is a run of loads: 22 days for two.
- **rats in the store**: 0.4 a year, in autumn. More by a river, in warmth, after a hard winter, in old stores, after other stores had them. Fewer with a cat, street keepers, after year 250.
- **goods gone missing** (added): 0.14 a year. More in big or poor stores, with idle people, after a failed harvest. Fewer with cameras. `try_job` says the harvest hardly ever matters. That is
  meant: it fails about one year in thirty.
- **stock on the turn** (added): 0.2 a year, in summer. More in warmth and short money. Fewer with cold rooms.
- **Dangers**: back, falling stack, fall on the steps, rat bite, taking from the store.

The storeroom is mine. The till is the cashier's. A break-in is the storekeeper's.

## 3. What it does to people
**Not helped:** neighbours get the rats, customers fall sick, rats gnaw a wire and the storeroom burns. Before year 240 rat poison can get into the sugar and kill.
**The hand:** hurt back, cuts, broken bones, rat fever, death under a stack or on the steps. Pride: a load counted short, every box known, the keys of the store. Tired of cold, nights, being
unseen. Some carry goods home. The caught lose the master's trust and get no keys. Sometimes a mate who took nothing is blamed. Whoever must name a thief carries that.

## 4. Threads
Asks: doctor (broken bone, deep wound, high fever, worn lungs), lawyer (somebody accused), police officer (quarrel at home), barkeeper, innkeeper, shop assistant (shelves to fill), storekeeper
(credit until payday). Asked by (rats): the street keeper, when filth in the street brings them to a store, the storekeeper after mouldy sacks and the shop assistant after bad shelving.

## 5. Measured (`try_job.py`, years 251 to 300)
With the 41 finished cards and the four other shop jobs: 1,409 people, busy 36 %. A year: 3,167 deliveries, 217 rat troubles, 87 lots on the turn, 96 cases of missing goods, 42 accidents. 91 to 95 % done well, 1 to 3 % not done. The card's own
dangers hurt 29 a year; with those sent to the doctor about 3 or 4 in 100 hands (worked out from the chances). Dead: 0.04 a year, 0.08 in years 201 to 250. 3 in 100 start taking things each year.

Real numbers, from search results only: US warehouses 4.8 injuries per 100 workers (BLS, 2024). Stock and freight movers about 4 or 5 deaths per 100,000 (BLS counts 2016 to 2020, my division).
Staff cause about 30 % of shop losses (NRF, 2016). One employee in 35 was caught stealing (Hayes, 2017).

Three lives it printed:
- Mary Slater, 20, died in 170 of a broken neck at the foot of the storeroom steps.
- Carlo Duarte, 55, died in 200 of rat poison that had got into the sugar.
- Ivana Tichy, 43, was blamed, on the word of Edgar Costa, for goods she never touched.

## 6. In the game
Early: a cart or lorry at the back door, casks rolled, somebody calling the count. Day: stacking, a fork truck in the yard. Dusk: the yard gate locked. Night: rats, and a cat on the sacks.
Once the dead walk, the hand knows where the food is, how much there is, which doors hold and what is heavy enough to bar one. A town that holes up in a store shares it with rats.

## 7. What the rules cannot do yet
1. **No card can let somebody go.** A caught thief stays on. Wanted: an effect that ends somebody's job.
2. **No way to reach the people of the business that has the trouble.** A store with no hand gets one from another store, and `mates` and `boss` are then of that store. Wanted: `who: "staff"`.
3. **Goods do not exist.** Theft and spoilage are only days' pay. Nothing stolen fills a larder.
4. **A business has no building.** `wear` and fires are for homes, so a storeroom fire is only money and fear.
5. **Nobody brings a delivery.** Wanted: whoever brought the load as `other`.
