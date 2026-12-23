# Plumber

## 1. The job
Early: lead pipe, solder, pumps and privies. Late: copper, plastic, bathrooms, water heaters, gas. Without one, a split pipe runs until the walls are black, drains back up, water is carried in by hand, and a leak of gas stays.

## 2. What turns up
Rates are guesses. A year, late in the history.
- **burst pipe**: 4 homes in 100, in winter; cold, old, worn homes more. For scale: [371,000 British water claims](https://www.postonline.co.uk/claims/2099993/household-water-leaks-cost-ps2bn) in a year, 1 home in 75.
- **blocked drain**: 5 in 100; full and worn homes more.
- **water laid on**: a bathroom or heater, 2 in 100; money and newer houses more.
- **frost in the pipes**: cold places. It bursts pipes in 8 homes of 100 if a plumber goes round, 30 if nobody comes.
- **smell of gas**: from year 160, most from 220 to 255. Urgent.

## 3. What it does to people
- **Helped:** a dry house. Somebody old or alone remembers who came in the night. Early on, the old stop carrying water.
- **Badly helped:** the pipe bursts again, the bathroom never stops leaking, the torch sets the house alight, next door gets the water. A badly set heater kills in the bath; "safe" gas blows up.
- **Not helped:** water down the walls, fever, rotten floors, bad wiring, gas that kills people in their sleep.
- **The plumber:** scalds, knees, lead colic (to 235), old lagging in the lungs (205 to 290), foul air down a drain, frost nights. Proud of a street kept dry. One whose work killed carries shame, is accused, and may give up out of fear.

## 4. Threads
It asks the mason, carpenter, electrician, fire fighter, doctor, lawyer and laboratory assistant. The master builder asks for water laid on, the street keeper for a drain where a gutter was left. Fitter, metalworker and mason stand in; labourer and street keeper clear drains. No other job in the roster has gas in homes.

## 5. Measured
`try_job.py`, years 251 to 300, only this card there: nothing that has to be changed. 171 plumbers, busy 16 %. A year: 772 burst pipes (8 % badly, 2 % not done), 897 drains, 426 bathrooms, 10 frosts, 81 smells of gas. Dead a year: 0.12 by heaters, 0.10 by gas. Scalds 1.9, knees 5.5, lagging 0.5. 51,034 alive at the end. The one "to look at" (`who.age` 14 to 5) picks out children, whom the report does not count.

One plumber to 105 homes; the US has [504,500 plumbers](https://www.bls.gov/ooh/construction-and-extraction/plumbers-pipefitters-and-steamfitters.htm), about one to 260. The game sets their number, not the card. US plumbers die at work [about 6 in 100,000](https://www.bls.gov/charts/census-of-fatal-occupational-injuries/rate-and-number-of-fatal-work-injuries-in-selected-occupations.htm) a year; here sewer gas alone is about 20, for fouler times (a guess). British plumbers born in the 1940s have a [1 in 50 risk](https://pmc.ncbi.nlm.nih.gov/articles/PMC2669989) of the asbestos cancer. All sources were read as search summaries only.

- **David Sawyer**, 21: a water heater he had put in killed somebody. At 26 he still fears what a badly set flue can do.
- **Donal Horvat**, 11: heard Finlay Horvat coughing through the night. Behind it: Finlay had breathed the dust of old boiler lagging for years.
- **Fergus Clancy**, 80: the pipe Malachy Orlov mended that burst again. Behind it: a pipe burst at home; and behind that: Valeria Clancy, the great frost got into the pipes.

## 6. In the game
Morning: a bag of tools and a length of pipe on the shoulder. By day: a trench in the street, hammering under a floor. A frost night: water down the steps, somebody running through the dark. Once the dead walk: the plumber knows where water and gas are shut off, draws the last clean water out of a house, and knows which drains a person fits through.

## 7. What the rules cannot do yet
1. **A home does not know what it has.** Pipes burst and gas smells in homes that never had either, and water is laid on again and again. Cards should set and ask `home.water`, `home.gas`.
2. **`need` ignores `says`.** The fire after a bad mend is "a pipe burst at home", never "the plumber's torch".
3. **No fact says whether somebody came.** `done` also runs when they managed alone; `{by}` is then "somebody". `worker.skill` as a stand-in also hides it for stand-ins.
4. **The title starts with the late builders, year 185**; the roster says 140.
5. **After a `kill`, `mates` reach nobody**, so the mates at the drain stand above it.
6. **No `tie` in `undone`:** a burst nobody mends makes no enemy next door.
7. **Nothing comes years later**, such as lead pipes poisoning a family.
8. **Guilt for a death fades like any shame**, gone in some 13 years.
