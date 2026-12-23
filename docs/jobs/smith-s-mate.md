# Smith's mate

## 1. The job
The mate blows the bellows, fetches charcoal, holds the hoof, turns to the grindstone and learns by watching.
The job lives from year 1 to 119. In year 120 the smithy becomes an ironworks. Then a metalworker or fitter may do the grinding, half as well.
Without it blades stay blunt, the harvest slows, the smith fetches his own coal and nobody minds the night fire.

## 2. What turns up
All rates are guesses. Around 1900 Canada had a smith for about 100 families (Canadian Encyclopedia). The game has about 10 to 20 forges.
- **tools to sharpen:** a home, 0.4 a year, more in big households and near woods.
- **coal for the forge:** a smithy, one a season, 10 days. It is the forge's own cost, so no purse pays it.
- **scythes for the mowing:** a farm or herd, in summer, 0.8 a year. It cannot wait long.
- **fire in the forge at night:** a smithy in winter, 0.7 a year.

Dangers: a horse's kick, hot scale in the eye, iron that only looks cold, a grindstone that flies apart (very seldom: it is
turned by hand), smoke and grit.
Sheffield's dry grinders hardly lived past 35, wet grinders rarely past 45 (old doctors, read second-hand). A mate grinds wet and not all day, so the cough here is far milder. Guess.

## 3. What it does to people
- The helped get an edge that holds, and some make friends while the irons heat.
- A soft blade or turned scythes bring anger and a worse name. The farm then needs more hands.
- Without help people hack with blunt tools and get cut. A cold forge wears the smith down.
- A badly banked fire can creep into the house and leave the family afraid of fire.
- The mate can be proud of a first billhook, ashamed of spoilt work, lamed or killed. Fear of fire or tools can make them give up.

## 4. Threads
- Asks: charcoal burner (bad or no coal), farm hand (bad or no scythes), watchman (night fire, at the smith's own house), bonesetter, later doctor (kick), doctor (burn, wound, lungs), healer (wound fever before 90).
- Is asked: the miner and the mine captain for tools to sharpen.
- With no mate, the striker or the smith does it.

## 5. Measured
`try_job.py` with the smith, striker, metalworker and plumber beside it: nothing has to be changed. To look at: nobody does
the job in years 251 to 300. That is right, it ends in 119. The numbers below come from a copy of the program that prints
every 50 years; it lives the same world.

| years 51 to 100 | a year |
|---|---|
| people (with smiths who do it on the side) | 42 |
| tools / coal / scythes / night fire | 364 / 111 / 116 / 15 |
| well, badly, by themselves or not (%) | 91/6/3, 86/7/6, 86/8/6, 87/3/10 |
| kick / eye / hot iron / cough / grindstone | 1.3 / 2.7 / 2.3 / 0.5 / under 0.1 |
| busy on its own works | 17 % |

One mate died of it in years 1 to 119 in this try (a kick). Such counts swing; a few are to be expected.
Of mates over fifty 33 in 100 are lame (0.3 or more), of all that age 1 (small sample).

Three lives it printed:
- Kamila Morozov, 20: forged a billhook from the first heat to the last and it held.
- Pavel Lisov, 46: the talk round the anvil with Goran Lisov while the irons heated.
- Kathleen Devlin, 29: was afraid of the fire after a burn at the forge.

## 6. In the game (for later)
At five the mate rakes out the ash and the bellows wheeze. All morning the anvil rings. Horses wait at noon. In the afternoon the grindstone throws sparks and neighbours stand talking. At dusk the fire is covered.
Once the dead walk, a mate can put an edge on anything and keep a fire all night. The ring of the anvil carries far and draws them.

## 7. What the rules cannot do yet
1. **Skill does not pass to the next job.** A mate who takes over starts as smith from nothing. Wanted: `"into": {"smith": 0.5}`.
2. **Only the same job teaches.** A good smith does not make a mate learn faster. Wanted: `"beside": ["smith"]`.
3. **Taking over and leaving cannot be caused**, except by fear or lameness. Wanted: an effect that makes somebody give up a job or open a business.
4. **No fact "is the leader".** A smith who does the mate's work on the side gets the mate's dangers, so "still only the mate after ten years" was dropped. Wanted: `worker.boss`.
5. **A job that ends early cannot be measured.** Done, badly, undone and busy are printed only for years 251 to 300.
6. **A case cannot reach the client's own people.** A blunt pick tires the whole gang, not only the master.
