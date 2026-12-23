# Master builder (master builder, building contractor)

## 1. The job
Takes the order and answers for the house, the crew and the money. Early a carpenter or mason who leads a few others, late a contractor who can be taken to court. Without the job nobody answers for a crack, and nobody pays the crew when the client does not.

## 2. What turns up
All rates are guesses, set for about three jobs a builder a year.
- **house to build**: starts when a new house does, 6 in 10 of them, more with money. A quarter of a year's pay, plus the trades, who bring their own materials.
- **house to extend**: 0.006 a year and home, more with many people, children or money. Not again for 20 years.
- **unpaid bill**: 0.0037 a year and home, more for the poor and after a lean harvest. Also after bad work and unpaid wages.
- **hall to raise**: 0.012 a year and place, more in big ones. The place pays. A new hall stands 80 years.
- **Dangers**, a year: money that never came 0.055 (more after a lean harvest), built it cheap 0.04, lay awake 0.05, wall over the line 0.018, scaffold gave way 0.0105 (more in a stormy year).

To compare: building is about 17 % of all insolvencies in England and Wales (2024, Insolvency Service). About 2 in 100,000 British building workers were killed in 2023/24 (HSE). How much worse it was early is a guess.

## 3. What it does to people
- **With a house**: joy, a tie to the builder. A bad one: wear, a quarrel over the bill, and damp, leaks or soft stairs months or years later. Rarely it falls: deaths, shame, an accusation (from 170), news, and then no bill or repair follows.
- **Cheap timber**: a neighbour's stairs, wall or roof give way years later, and the story leads back to the builder.
- **Without**: a winter in an unfinished house, sometimes illness, then the bank (from 82). Too little room: quarrels at home.
- **Who owes**: pays, is let off when poor, or shouts on the doorstep. A bill that is not paid is lost to the builder's till.
- **The builder**: pride in a true house or a hall. A house never paid for costs the business 150 days' pay, and a poor one can go under. The crew is paid from the builder's own purse, or goes without and remembers it. Nights over the sums, and from 90 the doctor hears the heart. A scaffold can kill mates or the builder.

## 4. Threads
Asks labourer, carpenter, mason, roofer, sawyer, plumber, electrician (the house), banker, accountant, storekeeper (money), police officer, lawyer, mayor (quarrels), bonesetter, doctor, healer, innkeeper (hurt, worry). The woodcutter is no longer asked for beams: that card starts them with the new house itself. Any card that needs a house, an extension or a bill collected can ask back.

## 5. Measured
`try_job.py` with all finished cards beside it: nothing that has to be changed. Years 251 to 300: 175 builders, busy 58 %.

| a year | cases | well | badly | by themselves | not |
|---|---|---|---|---|---|
| house to build | 357 | 85 % | 7 % | 5 % | 3 % |
| house to extend | 155 | 86 % | 10 % | 1 % | 3 % |
| unpaid bill | 76 | 79 % | 21 % | 0 % | 0 % |
| hall to raise | 1.5 | 89 % | 11 % | 0 % | 0 % |

Of 100 builders a year 5 are not paid, 5 build cheap, 14 lie awake. Up to 0.2 people a year die by a house or scaffold in the whole land.

- Clara Morales took over Turner & Sons Builders in 222. Twice the wages were due and the box was empty, once she paid them all out of her own.
- Olga Pavlov married Lewis Gale at 46. The same year he died when the new house came down, the one Molly Frost built.
- Dermot Clancy, 51, paid for a patch that let the rain in. Behind it: damp walls, and behind that Aidan Gilmour saving on the timber three years before.

## 6. In the game
6 h: stakes and lines on an empty plot. 9 h: a cart of stone, shouting from the scaffold. 16 h: a knock at a door with a bill. 18 h: a green branch on the roof-tree and beer under it; on Saturday, wages. At night a lamp over the sums. Once the dead walk the builder knows which walls hold, where the cellars are and how each house is put together.

## 7. What the rules cannot do yet
1. **No house is ordered.** It stands before anybody orders it. A card cannot give it size or walls, delay it or leave it half done.
2. **A house does not know who built it.** A fault that comes back (`after`) goes to whoever is near; the first builder is only in the chain behind it.
3. **No debts.** Nothing says who owes whom how much.
4. **A `need` cannot say who comes or who pays.** The trades are not the builder's own crew, the client pays each again, and another builder may collect the bill.
5. **Nothing says whether somebody came.** To name the builder I ask `worker.skill` above 0, which is also 0 in a first year.
6. **No building season.** Nobody is laid off in winter, and an order cannot wait out the frost.
