# Smith's mate

## 1. The job
The mate blows the bellows, fetches charcoal, holds the hoof, turns to the grindstone and learns by watching.
The job lives from year 1 to 119. In year 120 the smithy becomes an ironworks. Then a metalworker or fitter may do the grinding, half as well.
Without it blades stay blunt, the harvest slows, the smith fetches his own coal and nobody minds the night fire.

## 2. What turns up
All rates are guesses. Around 1900 Canada had a smith for about 100 families (Canadian Encyclopedia). The game has about 10 to 20 forges.
- **tools to sharpen:** a home, 0.4 a year, more in big households and near woods.
- **coal for the forge:** a smithy, 4 a year, 10 days. The smithy pays; one that is nearly broke goes without.
- **scythes for the mowing:** a farm or herd, in summer, 0.8 a year. It cannot wait long.
- **fire in the forge at night:** a smithy in winter, 0.7 a year.

Dangers: a horse's kick, hot scale in the eye, iron that only looks cold, a grindstone that flies apart (very seldom: it is
turned by hand), smoke and grit.
Sheffield's dry grinders hardly lived past 35, wet grinders rarely past 45 (old doctors, read second-hand). A mate grinds wet and not all day, so the cough here is far milder. Guess.

## 3. What it does to people
- The helped get an edge that holds, and some make friends while the irons heat.
- A soft blade or turned scythes bring anger and a worse name. The farm takes on more hands, or else loses hay.
- Without help people hack with blunt tools and get cut. A cold forge earns nothing and the smithy's till shows it.
- A badly banked fire either creeps into the house, and the family fears fire, or the watchman sees it in time.
- The mate can be proud of a first billhook, ashamed of spoilt work, lamed or killed. After many years a hand who is no
  master may feel he is still only the mate. An eye lost to a spark stays lost: kicks and burns come easier after.

## 4. Threads
- Asks: charcoal burner (bad or no coal), farm hand (bad or no scythes), watchman (night fire), bonesetter, later doctor (kick), doctor (burn, wound, lungs), healer (wound fever before 90).
- Is asked: the miner and the mine captain for tools to sharpen.
- With no mate, the striker or the smith does it.

## 5. Measured
`try_job.py` with all 41 finished cards beside it: nothing that has to be changed.

| years 51 to 100 | a year |
|---|---|
| people (with smiths who do it on the side) | 42 |
| tools / coal / scythes / night fire | 345 / 110 / 118 / 16 |
| well, badly, by themselves, not (%) | 84/8/5/4, 86/9/3/2, 79/9/6/6, 87/4/6/3 |
| kick / eye / hot iron / cough / grindstone | 1.2 / 2.6 / 2.4 / 0.4 / under 0.1 |
| busy on its own works | 17 % (25 % by itself) |

About one mate died of it in years 1 to 119 in this try (a kick). Such counts swing; a few are to be expected.

Three lives it printed:
- Jan Dragov, 49: was still only the mate when younger ones had gone on. Behind it: blunt tools had to go to the grindstone (78).
- Hugh Fisher, 47: the night the forge fire crept into the house.
- Iris Cooper, 51: the weeks the forge stood cold and nothing was earned. Behind it: the forge ran low on coal (79).

## 6. In the game (for later)
At five the mate rakes out the ash and the bellows wheeze. All morning the anvil rings. Horses wait at noon. In the afternoon the grindstone throws sparks and neighbours stand talking. At dusk the fire is covered.
Once the dead walk, a mate can put an edge on anything and keep a fire all night. The ring of the anvil carries far and draws them.

## 7. What the rules cannot do yet
1. **Skill does not pass to the next job.** A mate who takes over starts as smith from nothing. Wanted: `"into": {"smith": 0.5}`.
2. **Only the same job teaches.** A good smith does not make a mate learn faster. Wanted: `"beside": ["smith"]`.
3. **Taking over and leaving cannot be caused**, except by fear or lameness. Wanted: an effect that makes somebody give up a job or open a business.
4. **`worker.boss` is always 0 in a danger's own `more`.** It works only in what comes of something.
5. **A case cannot reach the client's own people.** A blunt pick tires the whole gang, not only the master.
